//! Observe exceptional callback exits and mixed-width engine assignment.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{MemoryState, RegisterState};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_ast_foundation_observer::{
    AstContext as ObservedContext, MemoryAccess as ObservedMemory, SymbolicRegistry,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

type Events = Rc<RefCell<Vec<Value>>>;

fn install(
    owner: &mut ArmContext,
    events: &Events,
    kind: usize,
    primary: bool,
    mutation: usize,
    exit: usize,
) -> Weak<()> {
    let events = events.clone();
    let life = Rc::new(());
    let weak = Rc::downgrade(&life);
    let action = move |scoped: &mut ferriton_arm_context_core::CallbackContext<'_>| {
        let _capture = &life;
        events
            .borrow_mut()
            .push(json!(if primary { "enter" } else { "tail" }));
        if !primary {
            return Ok(false);
        }
        if mutation == 0 {
            scoped.clear_callbacks();
        } else {
            scoped.remove_callback(
                [
                    CallbackKind::MemoryRead,
                    CallbackKind::RegisterRead,
                    CallbackKind::MemoryWrite,
                    CallbackKind::RegisterWrite,
                    CallbackKind::SymbolicSimplification,
                ][kind],
                CallbackId(0),
            )?;
        }
        if exit == 0 {
            Err("audit callback failure".into())
        } else {
            Ok(true)
        }
    };
    let id = CallbackId(u64::from(!primary));
    match kind {
        0 => owner.on_memory_read(id, move |scoped, _| action(scoped).map(|_| ())),
        1 => owner.on_register_read(id, move |scoped, _| action(scoped).map(|_| ())),
        2 => owner.on_memory_write(id, move |scoped, _, _| action(scoped).map(|_| ())),
        3 => owner.on_register_write(id, move |scoped, _, _| action(scoped).map(|_| ())),
        _ => owner.on_symbolic_simplification(id, move |scoped, node| {
            Ok(if action(scoped)? { None } else { node.cloned() })
        }),
    }
    weak
}

fn invoke(owner: &mut ArmContext, kind: usize) -> Result<(), String> {
    let register = owner.register(if owner.architecture() == Some(Architecture::Arm32) {
        "r0"
    } else {
        "x0"
    })?;
    let memory = MemoryAccess::new(0x1000, 1)?;
    match kind {
        0 => owner.read_memory(&memory, true).map(|_| ()),
        1 => owner.read_register(&register, true).map(|_| ()),
        2 => owner.write_memory(&memory, &71u32.into(), true),
        3 => owner.write_register(&register, &71u32.into(), true),
        _ => {
            let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
            owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root))
                .map(|_| ())
        }
    }
}

fn attempt(owner: &mut ArmContext, events: &Events, kind: usize) {
    let result = invoke(owner, kind);
    events
        .borrow_mut()
        .push(json!(result.err().unwrap_or_else(|| "ok".into())));
}

fn physical(owner: &mut ArmContext) -> Result<Value, String> {
    let register = owner.register(if owner.architecture() == Some(Architecture::Arm32) {
        "r0"
    } else {
        "x0"
    })?;
    Ok(json!([
        owner
            .read_register(&register, false)?
            .to_u64()
            .ok_or("Register exceeds scalar width")?,
        owner
            .read_memory(&MemoryAccess::new(0x1000, 1)?, false)?
            .to_u64()
            .ok_or("Memory exceeds scalar width")?
    ]))
}

fn active(arch: usize, kind: usize, mutation: usize, exit: usize) -> Result<String, String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(if arch == 0 {
        Architecture::Arm32
    } else {
        Architecture::Aarch64
    });
    let reg = owner.register(if arch == 0 { "r0" } else { "x0" })?;
    owner.write_register(&reg, &37u32.into(), false)?;
    owner.write_memory(&MemoryAccess::new(0x1000, 1)?, &19u32.into(), false)?;
    let events = Rc::new(RefCell::new(Vec::new()));
    let current = install(&mut owner, &events, kind, true, mutation, exit);
    install(&mut owner, &events, kind, false, mutation, exit);
    attempt(&mut owner, &events, kind);
    let Value::Array(mut state) = physical(&mut owner)? else {
        return Err("Expected physical observation".into());
    };
    state.push(json!(usize::from(current.strong_count() == 0)));
    events.borrow_mut().push(Value::Array(state));
    owner.clear_callbacks();
    install(&mut owner, &events, kind, false, mutation, exit);
    attempt(&mut owner, &events, kind);
    attempt(&mut owner, &events, kind);
    events.borrow_mut().push(physical(&mut owner)?);
    serde_json::to_string(&*events.borrow()).map_err(|error| error.to_string())
}

fn cross_array<C: RegisterState + MemoryState, D: RegisterState + MemoryState>(
    mut cpu: C,
    mut old_cpu: D,
    seed: usize,
) -> Result<String, String> {
    let modes = ObservedContext::default_modes();
    modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let ast = ObservedContext::shared(modes.clone());
    let old_modes = ObservedContext::default_modes();
    old_modes.borrow_mut().set_mode(Mode::MemoryArray, true);
    let old_ast = ObservedContext::shared(old_modes.clone());
    let mut source = SymbolicRegistry::new(modes, ast.clone());
    let mut target = SymbolicRegistry::new(old_modes, old_ast);
    let memory = ObservedMemory::new(0x1000, 2)?;
    cpu.write_concrete_memory_value(0x1000, 2, &BigUint::from(0x2211 + seed))?;
    old_cpu.write_concrete_memory_value(0x1000, 2, &BigUint::from(0x8877 + seed))?;
    let _variable = source.symbolize_memory(&mut cpu, &memory, "source".into())?;
    target.symbolize_memory(&mut old_cpu, &memory, "destination".into())?;
    let old = target.observe_copy().array.ok_or("Expected target array")?;
    let source_root = source.observe_copy().array.ok_or("Expected source array")?;
    target.assign_from(&source);
    let current = target
        .observe_copy()
        .array
        .ok_or("Expected retained array")?;
    let mut rows = vec![
        json!(usize::from(old.ptr_eq(&current))),
        json!(usize::from(source_root.ptr_eq(&current))),
    ];
    let source_byte = source
        .observe_copy()
        .bytes
        .remove(&0x1000)
        .ok_or("Expected source byte")?;
    let target_byte = target
        .observe_copy()
        .bytes
        .remove(&0x1000)
        .ok_or("Expected target byte")?;
    rows.push(json!(usize::from(source_byte.ptr_eq(&target_byte))));
    rows.push(match target.memory_ast(&cpu, &memory) {
        Ok(node) => json!(
            node.evaluate()
                .to_u64()
                .ok_or("Array result exceeds scalar width")?
        ),
        Err(error) => json!(error),
    });
    rows.push(json!(usize::from(old.ptr_eq(
        &target.observe_copy().array.ok_or("Missing retained root")?
    ))));
    let root = ObservedContext::bitvector(&ast, 0xaau32.into(), 8)?;
    let expression = target.new_expression(Some(&root), 2, String::new())?;
    rows.push(
        match target.assign_memory_expression(
            &mut cpu,
            &expression,
            &ObservedMemory::new(0x1000, 1)?,
        ) {
            Ok(()) => json!(0),
            Err(error) => json!(error),
        },
    );
    rows.push(json!(
        cpu.read_concrete_memory_value(0x1000, 2)?
            .to_u64()
            .ok_or("Source memory exceeds scalar width")?
    ));
    rows.push(json!(
        old_cpu
            .read_concrete_memory_value(0x1000, 2)?
            .to_u64()
            .ok_or("Destination memory exceeds scalar width")?
    ));
    rows.push(json!(usize::from(old.ptr_eq(
        &target.observe_copy().array.ok_or("Missing written root")?
    ))));
    drop(source);
    rows.push(json!(usize::from(source_root.strong_count() == 0)));
    serde_json::to_string(&rows).map_err(|error| error.to_string())
}

/// Return exact public-core observations for a five-integer request, or an invalid value.
pub fn scenario(request: String) -> Result<String, String> {
    let values = serde_json::from_str::<Vec<usize>>(&request).ok();
    let Some(values) = values.filter(|values| values.len() == 5) else {
        return Ok("\"invalid request\"".into());
    };
    let (domain, arch, kind, mutation, exit) =
        (values[0], values[1], values[2], values[3], values[4]);
    if domain > 1
        || arch > 1
        || mutation > 1
        || exit > 1
        || kind > if domain == 0 { 4 } else { 7 }
        || (domain == 0 && exit == 1 && kind != 4)
    {
        return Ok("\"invalid request\"".into());
    }
    if domain == 0 {
        active(arch, kind, mutation, exit)
    } else if arch == 0 {
        cross_array(Arm32Cpu::new(), Aarch64Cpu::new(), kind)
    } else {
        cross_array(Aarch64Cpu::new(), Arm32Cpu::new(), kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exceptional_clear_and_erase_retain_errors_and_concrete_suppression() {
        for arch in 0..2 {
            for mutation in 0..2 {
                for kind in 0..5 {
                    let result: Vec<Value> = serde_json::from_str(
                        &scenario(format!("[0,{arch},{kind},{mutation},0]")).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(result[1], "audit callback failure");
                    assert_eq!(result[2], json!([37, 19, 1]));
                    assert_eq!(
                        result
                            .iter()
                            .filter(|value| **value == json!("tail"))
                            .count(),
                        if kind == 4 { 2 } else { 0 }
                    );
                }
            }
        }
    }

    #[test]
    fn mixed_width_array_assignment_retains_native_error_and_writes_source_cpu() {
        for arch in 0..2 {
            for seed in 0..8 {
                let result: Vec<Value> =
                    serde_json::from_str(&scenario(format!("[1,{arch},{seed},0,0]")).unwrap())
                        .unwrap();
                assert_eq!(&result[..3], [json!(1), json!(0), json!(1)]);
                assert_eq!(
                    result[3],
                    "SelectNode::init(): Size of indexing must be equal."
                );
                assert_eq!(result[4], 1);
                assert_eq!(result[5], 0);
                assert_eq!(result[6], 0x22aa);
                assert_eq!(result[7], 0x8877 + seed);
                assert_eq!(result[8], 0);
                assert_eq!(result[9], 1);
            }
        }
    }
}
