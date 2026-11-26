//! Native explicit callback characterization through binding-free public Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, NodeHandle, print_node};
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

#[derive(Clone, Copy)]
struct Request {
    arch: usize,
    operand: usize,
    kind: usize,
    hook: usize,
    state: usize,
    entry: usize,
}
fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(text).ok()?;
    if fields.len() != 6 {
        return None;
    }
    let number = |name: &str, bound| {
        let value = usize::try_from(fields.get(name)?.get().parse::<i64>().ok()?).ok()?;
        (value < bound).then_some(value)
    };
    Some(Request {
        arch: number("arch", 4)?,
        operand: number("operand", 5)?,
        kind: number("kind", 5)?,
        hook: number("hook", 7)?,
        state: number("state", 3)?,
        entry: number("entry", 2)?,
    })
}
macro_rules! owners {
    ($(fn $name:ident(&mut self $(, $arg:ident: $ty:ty)*) -> $ret:ty;)+) => {
        trait Owner { $(fn $name(&mut self $(,$arg:$ty)*) -> $ret;)+ }
        impl Owner for ArmContext { $(fn $name(&mut self $(,$arg:$ty)*) -> $ret { ArmContext::$name(self $(,$arg)*) })+ }
        impl Owner for CallbackContext<'_> { $(fn $name(&mut self $(,$arg:$ty)*) -> $ret { CallbackContext::$name(self $(,$arg)*) })+ }
    }
}
owners! {
    fn process_memory_callbacks(&mut self, kind:CallbackKind, memory:&mut MemoryAccess) -> Result<(),String>;
    fn process_register_callbacks(&mut self, kind:CallbackKind, register:&Register) -> Result<(),String>;
    fn read_register(&mut self, register:&Register, callbacks:bool) -> Result<BigUint,String>;
    fn read_memory(&mut self, memory:&MemoryAccess, callbacks:bool) -> Result<BigUint,String>;
    fn is_register_symbolized(&mut self, register:&Register) -> Result<bool,String>;
    fn is_memory_symbolized(&mut self, memory:&MemoryAccess) -> Result<bool,String>;
}
type Log = Rc<RefCell<Vec<Value>>>;
fn callback_error(error: String) -> String {
    format!("Python callback: {error}")
}
fn python_read_error(error: String) -> String {
    error
        .strip_prefix("Python callback: ")
        .unwrap_or(&error)
        .to_owned()
}
fn observer_error(error: String) -> String {
    // C++ catches PythonCallback before Python restores its stored exception.
    // Ordinary Python reads restore that message at their own boundary.
    if error.starts_with("Python callback: ") {
        "exception info is stored in python state".into()
    } else {
        error
    }
}
fn capture(out: &mut Vec<Value>, name: &str, action: impl FnOnce() -> Result<Value, String>) {
    out.push(json!([
        name,
        action().unwrap_or_else(|error| json!({"error":error}))
    ]));
}
fn node(root: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(root)?,
        root.evaluate().to_string(),
        root.bitvector_size(),
        root.is_symbolized()
    ]))
}
fn dispatch(
    owner: &mut impl Owner,
    arg: Request,
    regs: &[Register],
    memory: &mut MemoryAccess,
) -> Result<(), String> {
    let kinds = [
        CallbackKind::MemoryRead,
        CallbackKind::RegisterRead,
        CallbackKind::MemoryWrite,
        CallbackKind::RegisterWrite,
        CallbackKind::SymbolicSimplification,
    ];
    if arg.operand == 4 {
        owner
            .process_register_callbacks(CallbackKind::RegisterRead, &regs[0])
            .map_err(observer_error)?;
        return owner
            .process_memory_callbacks(CallbackKind::MemoryRead, memory)
            .map_err(observer_error);
    }
    if arg.operand < 2 {
        owner
            .process_memory_callbacks(kinds[arg.kind], memory)
            .map_err(observer_error)
    } else {
        let invalid = Register::default();
        owner
            .process_register_callbacks(
                kinds[arg.kind],
                if arg.operand == 2 { &regs[0] } else { &invalid },
            )
            .map_err(observer_error)
    }
}
fn work(
    owner: &mut impl Owner,
    arg: Request,
    regs: &[Register],
    memory: &mut MemoryAccess,
    out: &mut Vec<Value>,
) {
    capture(out, "first", || {
        dispatch(owner, arg, regs, memory)?;
        Ok(Value::Null)
    });
    capture(out, "second", || {
        dispatch(owner, arg, regs, memory)?;
        Ok(Value::Null)
    });
    capture(out, "memory", || {
        Ok(json!([
            memory.address().to_string(),
            memory.lea().as_ref().map(node).transpose()?
        ]))
    });
    let physical = MemoryAccess::new(0x1000, if arg.arch == 1 { 8 } else { 4 });
    capture(out, "physical", || {
        Ok(json!([
            owner.read_register(&regs[0], false)?.to_string(),
            owner.read_register(&regs[3], false)?.to_string(),
            owner
                .read_memory(physical.as_ref().map_err(Clone::clone)?, false)?
                .to_string()
        ]))
    });
    capture(out, "symbolic", || {
        Ok(json!([
            owner.is_register_symbolized(&regs[0])?,
            owner.is_memory_symbolized(physical.as_ref().map_err(Clone::clone)?)?
        ]))
    });
    if arg.arch != 0 {
        capture(out, "read-register", || {
            Ok(json!(
                owner
                    .read_register(&regs[0], true)
                    .map_err(python_read_error)?
                    .to_string()
            ))
        });
        capture(out, "read-memory", || {
            Ok(json!(
                owner
                    .read_memory(physical.as_ref().map_err(Clone::clone)?, true)
                    .map_err(python_read_error)?
                    .to_string()
            ))
        });
    }
}
enum Input<'a> {
    Memory(&'a MemoryAccess),
    Register(&'a Register),
}
struct Hooks {
    arg: Request,
    regs: Vec<Register>,
    nested: MemoryAccess,
    events: Log,
    appended: Cell<u8>,
}
impl Hooks {
    fn run(&self, owner: &mut CallbackContext<'_>, input: Input<'_>) -> Result<(), String> {
        let is_memory = matches!(input, Input::Memory(_));
        self.events.borrow_mut().push(match input {
            Input::Memory(m) => json!(["memory", m.address().to_string()]),
            Input::Register(r) => json!(["register", r.get_id().0]),
        });
        if self.arg.hook == 3 {
            match input {
                Input::Memory(m) => {
                    owner.write_memory(m, &5u32.into(), false)?;
                    if self.arg.operand == 1 {
                        owner.write_register(&self.regs[3], &0x2000u32.into(), false)?;
                    }
                }
                Input::Register(r) if r.get_id() == self.regs[0].get_id() => {
                    owner.write_register(r, &37u32.into(), false)?
                }
                _ => {}
            }
        }
        if self.arg.hook == 4 {
            return Err("explicit callback stopped".into());
        }
        if self.arg.hook == 5 {
            for memory in [is_memory, !is_memory] {
                if memory {
                    owner.process_memory_callbacks(
                        CallbackKind::MemoryRead,
                        &mut self.nested.clone(),
                    )?;
                } else {
                    owner.process_register_callbacks(CallbackKind::RegisterRead, &self.regs[0])?;
                }
            }
        }
        let bit = if is_memory { 1 } else { 2 };
        if self.arg.hook == 6 && self.appended.get() & bit == 0 {
            self.appended.set(self.appended.get() | bit);
            let seen = self.events.clone();
            if is_memory {
                owner.on_memory_read(CallbackId(3), move |_, m| {
                    seen.borrow_mut()
                        .push(json!(["late-memory", m.address().to_string()]));
                    Ok(())
                });
            } else {
                owner.on_register_read(CallbackId(5), move |_, r| {
                    seen.borrow_mut()
                        .push(json!(["late-register", r.get_id().0]));
                    Ok(())
                });
            }
        }
        Ok(())
    }
}
fn install(
    ctx: &mut ArmContext,
    arg: Request,
    regs: &[Register],
    memory: &MemoryAccess,
    events: &Log,
) {
    if arg.hook == 1 {
        ctx.on_memory_write(CallbackId(1), |_, _, _| Ok(()));
    }
    if arg.hook < 2 {
        return;
    }
    let hooks = Rc::new(Hooks {
        arg,
        regs: regs.to_vec(),
        nested: memory.clone(),
        events: events.clone(),
        appended: Cell::new(0),
    });
    let memory = hooks.clone();
    ctx.on_memory_read(CallbackId(2), move |owner, memory_arg| {
        memory
            .run(owner, Input::Memory(memory_arg))
            .map_err(callback_error)
    });
    ctx.on_register_read(CallbackId(4), move |owner, register| {
        hooks
            .run(owner, Input::Register(register))
            .map_err(callback_error)
    });
}

/// Observe a bounded external-event scenario, returning exact JSON or a native error.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let architecture = if arg.arch == 1 {
        Architecture::Aarch64
    } else {
        Architecture::Arm32
    };
    let mut ctx = ArmContext::new();
    if arg.arch != 0 {
        ctx.set_architecture(architecture);
    }
    let mut metadata = ArmContext::new();
    metadata.set_architecture(architecture);
    let regs = (0..8)
        .map(|i| metadata.register(&format!("{}{i}", if arg.arch == 1 { "x" } else { "r" })))
        .collect::<Result<Vec<_>, _>>()?;
    let size = if arg.arch == 1 { 8 } else { 4 };
    let mut memory = MemoryAccess::new(0x1000, size)?;
    let (events, outputs) = (
        Rc::new(RefCell::new(Vec::new())),
        Rc::new(RefCell::new(Vec::new())),
    );
    let mut kept_variables = Vec::new();
    let mut kept_expressions = Vec::new();
    ctx.set_thumb(arg.arch == 3);
    if arg.arch != 0 {
        ctx.write_register(&regs[3], &0x1000u32.into(), false)?;
        kept_variables.push(ctx.symbolize_register(&regs[0], "external".into())?);
        kept_variables.push(ctx.symbolize_memory(&mut memory, "external_memory".into())?);
        kept_expressions.extend(ctx.symbolic_expressions()?.into_values());
    }
    if arg.operand == 1 {
        metadata.write_register(&regs[3], &0x1000u32.into(), false)?;
        *memory.base_mut() = regs[3].clone();
        memory.displacement_mut().set_value(8, size)?;
        metadata.init_lea_ast(&mut memory, true)?;
    }
    if arg.state == 1 {
        ctx.remove_engines();
    }
    if arg.state == 2 && arg.arch != 0 {
        let mut donor = ArmContext::new();
        donor.set_architecture(architecture);
        donor.write_register(&regs[0], &11u32.into(), false)?;
        donor.write_register(&regs[3], &0x1000u32.into(), false)?;
        donor.write_memory(&MemoryAccess::new(0x1000, size)?, &13u32.into(), false)?;
        let seen = events.clone();
        donor.on_memory_read(CallbackId(6), move |_, m| {
            seen.borrow_mut()
                .push(json!(["donor-memory", m.address().to_string()]));
            Ok(())
        });
        let seen = events.clone();
        donor.on_register_read(CallbackId(7), move |_, r| {
            seen.borrow_mut()
                .push(json!(["donor-register", r.get_id().0]));
            Ok(())
        });
        ctx.set_concrete_state(&Rc::new(RefCell::new(donor)))?;
    }
    install(&mut ctx, arg, &regs, &memory, &events);
    if arg.entry != 0 {
        let (seen, out, registers, nested) = (
            events.clone(),
            outputs.clone(),
            regs.clone(),
            memory.clone(),
        );
        let live = Rc::new(RefCell::new(nested));
        let shared = live.clone();
        ctx.on_symbolic_simplification(CallbackId(8), move |owner, node| {
            seen.borrow_mut().push(json!(["enter"]));
            work(
                owner,
                arg,
                &registers,
                &mut shared.borrow_mut(),
                &mut out.borrow_mut(),
            );
            seen.borrow_mut().push(json!(["leave"]));
            Ok(node.cloned())
        });
        let root = AstContext::bitvector(&ctx.ast_context(), BigUint::from(1u32), 8)?;
        let result = ctx.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root));
        capture(&mut outputs.borrow_mut(), "trigger", || {
            result?;
            Ok(Value::Null)
        });
        memory = live.borrow().clone();
    } else {
        work(&mut ctx, arg, &regs, &mut memory, &mut outputs.borrow_mut());
    }
    ctx.clear_callbacks();
    capture(&mut outputs.borrow_mut(), "after-clear", || {
        dispatch(&mut ctx, arg, &regs, &mut memory)?;
        Ok(Value::Null)
    });
    if arg.operand == 4 && arg.arch != 0 && arg.state != 1 {
        let codes: [u32; 3] = match arg.arch {
            1 => [0xf9400061, 0x8b010002, 0xf9000462],
            2 => [0xe5931000, 0xe0802001, 0xe5832004],
            _ => [0x6819, 0x1842, 0x605a],
        };
        let mut faults = Vec::new();
        for (index, code) in codes.into_iter().enumerate() {
            let bytes = code.to_le_bytes();
            let mut instruction = Instruction::new(&bytes[..if arg.arch == 3 { 2 } else { 4 }])?;
            instruction.set_address(0x4000 + index as u64 * if arg.arch == 3 { 2 } else { 4 });
            let instruction = Rc::new(RefCell::new(instruction));
            faults.push(ctx.processing(&instruction)? as u32);
            kept_expressions.extend(instruction.borrow().expressions().iter().cloned());
        }
        capture(&mut outputs.borrow_mut(), "program", || {
            Ok(json!([
                faults,
                ctx.read_register(&regs[2], false)?.to_string(),
                ctx.read_memory(&MemoryAccess::new(0x1000 + u64::from(size), size)?, false)?
                    .to_string()
            ]))
        });
    }
    Ok(format!(
        "{{\"outputs\":{},\"events\":{}}}",
        json!(*outputs.borrow()),
        json!(*events.borrow())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_input_validation_preserves_python_integer_domain() {
        for request in [
            "null",
            "{}",
            r#"{"arch":true,"operand":0,"kind":0,"hook":0,"state":0,"entry":0}"#,
        ] {
            assert_eq!(scenario(request.into()).unwrap(), "\"invalid request\"");
        }
    }

    #[test]
    fn lazy_programs_execute_in_all_arm_modes() {
        for arch in 1..4 {
            let text = scenario(
                json!({"arch":arch,"operand":4,"kind":0,"hook":3,"state":0,"entry":0}).to_string(),
            )
            .unwrap();
            let value: Value = serde_json::from_str(&text).unwrap();
            let rows = value["outputs"].as_array().unwrap();
            assert!(rows.contains(&json!(["program", [[0, 0, 0], "42", "42"]])));
        }
    }
}
