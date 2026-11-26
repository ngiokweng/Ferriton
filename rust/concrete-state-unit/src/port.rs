//! Verification transport for native physical state transplant and complete ARM callers.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Register, RegisterId};
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, Instruction, MemoryAccess, VariableHandle,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

struct Request {
    arch: usize,
    mode: usize,
    seed: usize,
    hook: usize,
    action: usize,
    entry: usize,
}

fn parse(request: &str) -> Option<Request> {
    let fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(request).ok()?;
    if fields.len() != 6 {
        return None;
    }
    let number = |key: &str, bound| {
        let value = usize::try_from(fields.get(key)?.get().parse::<i64>().ok()?).ok()?;
        (value < bound).then_some(value)
    };
    Some(Request {
        arch: number("arch", 6)?,
        mode: number("mode", 3)?,
        seed: number("seed", 3)?,
        hook: number("hook", 5)?,
        action: number("action", 4)?,
        entry: number("entry", 2)?,
    })
}

macro_rules! owners {
    ($(fn $name:ident(&mut self $(, $arg:ident: $ty:ty)*) -> $ret:ty;)+) => {
        trait Owner { $(fn $name(&mut self $(, $arg:$ty)*) -> $ret;)+ }
        impl Owner for ArmContext { $(fn $name(&mut self $(, $arg:$ty)*) -> $ret { ArmContext::$name(self $(,$arg)*) })+ }
        impl Owner for CallbackContext<'_> { $(fn $name(&mut self $(, $arg:$ty)*) -> $ret { CallbackContext::$name(self $(,$arg)*) })+ }
    }
}
owners! {
    fn set_concrete_state(&mut self, source: &Rc<RefCell<ArmContext>>) -> Result<(), String>;
    fn concrete_memory(&mut self) -> Result<&BTreeMap<u64,u8>, String>;
    fn read_register(&mut self, reg: &Register, callbacks: bool) -> Result<BigUint,String>;
    fn read_memory(&mut self, mem: &MemoryAccess, callbacks: bool) -> Result<BigUint,String>;
    fn is_thumb(&mut self) -> bool;
    fn set_thumb(&mut self, thumb: bool) -> ();
    fn is_memory_exclusive(&mut self, mem: &MemoryAccess) -> Result<bool,String>;
    fn symbolic_registers(&mut self) -> Result<BTreeMap<RegisterId,ExpressionHandle>,String>;
    fn symbolic_memory(&mut self) -> Result<BTreeMap<u64,ExpressionHandle>,String>;
    fn is_mode_enabled(&mut self, mode: Mode) -> bool;
    fn is_register_tainted(&mut self, reg: &Register) -> Result<bool,String>;
    fn is_memory_tainted(&mut self, mem: &MemoryAccess) -> Result<bool,String>;
    fn path_constraint_count(&mut self) -> Result<usize,String>;
    fn concrete_variable_value(&mut self, var: &VariableHandle) -> Result<BigUint,String>;
    fn processing(&mut self, instruction: &InstructionHandle) -> Result<ExecutionFault,String>;
    fn set_architecture(&mut self, architecture: Architecture) -> ();
}

type Events = Rc<RefCell<Vec<Value>>>;

fn install(
    owner: &mut ArmContext,
    label: &'static str,
    hook: usize,
    reg: &Register,
    events: &Events,
) {
    let e = events.clone();
    owner.on_register_read(CallbackId(0), move |_, _| {
        e.borrow_mut().push(json!([label, "rr"]));
        if label == "source" && hook == 2 {
            return Err("transplant read failure".into());
        }
        Ok(())
    });
    let e = events.clone();
    owner.on_memory_read(CallbackId(0), move |_, _| {
        e.borrow_mut().push(json!([label, "mr"]));
        Ok(())
    });
    let e = events.clone();
    let reg = reg.clone();
    owner.on_register_write(CallbackId(0), move |ctx, _, _| {
        e.borrow_mut().push(json!([label, "rw"]));
        if label == "source" && hook == 3 {
            ctx.write_register(&reg, &123u32.into(), true)?;
        }
        Ok(())
    });
    let e = events.clone();
    owner.on_memory_write(CallbackId(0), move |_, _, _| {
        e.borrow_mut().push(json!([label, "mw"]));
        Ok(())
    });
}

struct Program {
    arg: Request,
    full: bool,
    regs: Vec<Register>,
    mem: MemoryAccess,
    out: MemoryAccess,
    var: VariableHandle,
    memvar: VariableHandle,
    retained: Vec<ExpressionHandle>,
    source: Rc<RefCell<ArmContext>>,
    events: Events,
}

fn capture(out: &mut Vec<Value>, name: &str, operation: impl FnOnce() -> Result<Value, String>) {
    out.push(json!([
        name,
        operation().unwrap_or_else(|error| json!({"error":error}))
    ]));
}

impl Program {
    fn snapshot(&self, owner: &mut impl Owner) -> Result<Value, String> {
        if !self.full {
            return Err(
                "'TritonContext' object has no attribute 'getSizeOfPathConstraints'".into(),
            );
        }
        let values = [
            owner.read_register(&self.regs[0], false)?.to_string(),
            owner.read_register(&self.regs[2], false)?.to_string(),
            owner.read_register(&self.regs[4], false)?.to_string(),
        ];
        let memory: Vec<_> = owner
            .concrete_memory()?
            .iter()
            .map(|(a, b)| json!([a.to_string(), b]))
            .collect();
        let registers: Vec<_> = owner.symbolic_registers()?.keys().map(|id| id.0).collect();
        let mut symbolic: Vec<_> = owner
            .symbolic_memory()?
            .keys()
            .map(u64::to_string)
            .collect();
        symbolic.sort();
        let retained: Result<Vec<_>, String> = self
            .retained
            .iter()
            .map(|expr| Ok(expr.root()?.evaluate().to_string()))
            .collect();
        Ok(json!([
            values[0],
            values[1],
            values[2],
            memory,
            owner.is_thumb(),
            owner.is_memory_exclusive(&self.mem)?,
            registers,
            symbolic,
            [
                owner.is_mode_enabled(Mode::AlignedMemory),
                owner.is_mode_enabled(Mode::MemoryArray)
            ],
            [
                owner.is_register_tainted(&self.regs[0])?,
                owner.is_memory_tainted(&self.mem)?
            ],
            owner.path_constraint_count()?,
            owner.concrete_variable_value(&self.var)?.to_string(),
            owner.concrete_variable_value(&self.memvar)?.to_string(),
            retained?
        ]))
    }

    fn work(&self, owner: &mut impl Owner, outputs: &mut Vec<Value>) -> Result<(), String> {
        capture(outputs, "before", || self.snapshot(owner));
        capture(outputs, "assign", || {
            owner.set_concrete_state(&self.source)?;
            Ok(Value::Null)
        });
        capture(outputs, "copied", || self.snapshot(owner));
        if self.arg.hook == 4 {
            install(
                &mut self.source.borrow_mut(),
                "source",
                self.arg.hook,
                &self.regs[4],
                &self.events,
            );
        }
        let arch = if self.arg.arch == 0 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        };
        let mut keep = Vec::new();
        if self.arg.action == 1 {
            let mut third = ArmContext::new();
            third.set_architecture(arch);
            third.write_register(&self.regs[0], &71u32.into(), true)?;
            install(
                &mut third,
                "third",
                self.arg.hook,
                &self.regs[4],
                &self.events,
            );
            self.source
                .borrow_mut()
                .set_concrete_state(&Rc::new(RefCell::new(third)))?;
        } else if self.arg.action == 2 {
            owner.set_concrete_state(&self.source)?;
        } else if self.arg.action == 3 {
            owner.set_architecture(arch);
            owner.set_thumb(self.arg.arch == 2);
        }
        capture(outputs, "read", || {
            Ok(json!(owner.read_register(&self.regs[0], true)?.to_string()))
        });
        capture(outputs, "read-again", || {
            Ok(json!(owner.read_register(&self.regs[0], true)?.to_string()))
        });
        let codes: [u32; 3] = match self.arg.arch {
            0 => [0xf9400061, 0x8b010002, 0xf9000462],
            1 => [0xe5931000, 0xe0802001, 0xe5832004],
            _ => [0x6819, 0x1842, 0x605a],
        };
        let size = if self.arg.arch == 2 { 2 } else { 4 };
        for (index, code) in codes.iter().enumerate() {
            let inst = Rc::new(RefCell::new(Instruction::at(
                0x4000 + (index * size) as u64,
                &code.to_le_bytes()[..size],
            )?));
            capture(outputs, "instruction", || {
                Ok(json!(owner.processing(&inst)? as u32))
            });
            keep.extend(inst.borrow().expressions().iter().cloned());
        }
        capture(outputs, "executed", || self.snapshot(owner));
        capture(outputs, "independent", || {
            let mut source = self.source.borrow_mut();
            let register = source.read_register(&self.regs[2], false)?.to_string();
            let memory = source.read_memory(&self.out, false)?.to_string();
            drop(source);
            Ok(json!([
                register,
                memory,
                owner.read_memory(&self.out, false)?.to_string()
            ]))
        });
        Ok(())
    }
}

fn serialize(outputs: &[Value], events: &[Value]) -> String {
    format!(
        "{{\"outputs\":{},\"events\":{}}}",
        json!(outputs),
        json!(events)
    )
}

fn run(request: &str, full: bool) -> Result<String, String> {
    let Some(arg) = parse(request) else {
        return Ok("\"invalid request\"".into());
    };
    let arch = if matches!(arg.arch, 1 | 2) {
        Architecture::Arm32
    } else {
        Architecture::Aarch64
    };
    let mut source = ArmContext::new();
    if !matches!(arg.arch, 4 | 5) {
        source.set_architecture(arch);
    }
    let mut target = ArmContext::new();
    if !matches!(arg.arch, 3 | 5) {
        target.set_architecture(if arg.arch == 4 {
            Architecture::Arm32
        } else {
            arch
        });
    }
    let events = Rc::new(RefCell::new(Vec::new()));
    if arg.arch >= 3 {
        let mut outputs = Vec::new();
        capture(&mut outputs, "assign", || {
            target.set_concrete_state(&Rc::new(RefCell::new(source)))?;
            Ok(Value::Null)
        });
        return Ok(serialize(&outputs, &events.borrow()));
    }
    let width = if arg.arch == 0 { 64 } else { 32 };
    let size = width / 8;
    let regs: Result<Vec<_>, _> = (0..5)
        .map(|i| target.register(&format!("{}{i}", if arg.arch == 0 { "x" } else { "r" })))
        .collect();
    let regs = regs?;
    let mem = MemoryAccess::new(0x1000, size)?;
    let out = MemoryAccess::new(0x1000 + u64::from(size), size)?;
    let value = match arg.seed {
        0 => BigUint::from(0u32),
        1 => 37u32.into(),
        _ => (BigUint::from(1u32) << width) - 1u32,
    };
    source.write_register(&regs[0], &value, true)?;
    source.write_register(&regs[3], &0x1000u32.into(), true)?;
    source.write_memory(&mem, &5u32.into(), true)?;
    source.write_memory_area(u64::MAX - 1, &[0, 129, 0], true)?;
    source.set_memory_exclusive_tag(&mem, true)?;
    source.set_thumb(arg.arch != 2);
    target.set_thumb(arg.arch == 2);
    target.set_mode(Mode::PcTrackingSymbolic, false);
    if arg.mode != 0 {
        target.set_mode(
            if arg.mode == 1 {
                Mode::AlignedMemory
            } else {
                Mode::MemoryArray
            },
            true,
        );
    }
    target.write_register(&regs[0], &99u32.into(), true)?;
    target.write_memory(&mem, &17u32.into(), true)?;
    target.write_memory_area(0x2000, b"old", true)?;
    let var = target.symbolize_register(&regs[0], "target".into())?;
    let memvar = target.symbolize_memory(&mut mem.clone(), "memory".into())?;
    let mut retained = vec![
        target
            .symbolic_register(&regs[0])?
            .ok_or("Missing test register owner")?,
    ];
    // The pinned MSVC unordered map preserves this fixture's descending publication order.
    retained.extend(target.symbolic_memory()?.into_values().rev());
    target.set_register_taint(&regs[0], true)?;
    target.set_memory_taint(&mem, true)?;
    let ast = target.ast_context();
    let variable = AstContext::variable(&ast, var.clone())?;
    let constant = AstContext::bitvector(&ast, 99u32.into(), width)?;
    let equal = AstContext::equal(&ast, &variable, &constant)?;
    target.push_path_constraint(&equal, String::new())?;
    if arg.hook != 4 {
        install(&mut source, "source", arg.hook, &regs[4], &events);
    }
    install(&mut target, "target", arg.hook, &regs[4], &events);
    let program = Rc::new(Program {
        arg,
        full,
        regs,
        mem,
        out,
        var,
        memvar,
        retained,
        source: Rc::new(RefCell::new(source)),
        events: events.clone(),
    });
    let outputs = Rc::new(RefCell::new(Vec::new()));
    if program.arg.entry == 0 {
        program.work(&mut target, &mut outputs.borrow_mut())?;
    } else {
        let p = program.clone();
        let out = outputs.clone();
        let fired = Cell::new(false);
        target.on_register_read(CallbackId(1), move |owner, _| {
            if !fired.replace(true) {
                p.work(owner, &mut out.borrow_mut())?;
            }
            Ok(())
        });
        let mut entry = Vec::new();
        capture(&mut entry, "entry", || {
            Ok(json!(
                target.read_register(&program.regs[0], true)?.to_string()
            ))
        });
        outputs.borrow_mut().extend(entry);
    }
    let result = serialize(&outputs.borrow(), &events.borrow());
    Ok(result)
}

/// Reproduce the initial observer, including its pinned Python missing-method error.
pub fn scenario(request: String) -> Result<String, String> {
    run(&request, false)
}

/// Observe complete native transplant state, errors, callbacks and ARM execution.
pub fn complete(request: String) -> Result<String, String> {
    run(&request, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_transport_retains_duplicate_keys_and_negative_zero() {
        assert_eq!(
            parse(r#"{"arch":2,"arch":-0,"mode":0,"seed":0,"hook":0,"action":0,"entry":0}"#)
                .map(|a| a.arch),
            Some(0)
        );
        assert!(parse(r#"{"arch":0.0,"mode":0,"seed":0,"hook":0,"action":0,"entry":0}"#).is_none());
    }

    #[test]
    fn mismatched_architectures_report_the_native_error() {
        let result =
            complete(r#"{"arch":3,"mode":0,"seed":0,"hook":0,"action":0,"entry":0}"#.into())
                .unwrap();
        assert!(result.contains("Context::setConcreteState(): Not the same architecture."));
    }
}
