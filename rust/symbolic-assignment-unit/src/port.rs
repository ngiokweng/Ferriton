//! Verification transport for manual symbolic state injection and ARM consumers.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, Instruction, MemoryAccess, NodeHandle, print_node,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::BinaryOp;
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
    action: usize,
    hook: usize,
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
        arch: number("arch", 4)?,
        mode: number("mode", 4)?,
        seed: number("seed", 3)?,
        action: number("action", 6)?,
        hook: number("hook", 8)?,
        entry: number("entry", 2)?,
    })
}

trait Owner {
    fn assign_register(
        &mut self,
        expression: &ExpressionHandle,
        reg: &Register,
    ) -> Result<(), String>;
    fn assign_memory(
        &mut self,
        expression: &ExpressionHandle,
        mem: &MemoryAccess,
    ) -> Result<(), String>;
    fn read_register(&mut self, reg: &Register) -> Result<BigUint, String>;
    fn read_memory(&mut self, mem: &MemoryAccess) -> Result<BigUint, String>;
    fn symbolic_register(&mut self, reg: &Register) -> Result<Option<ExpressionHandle>, String>;
    fn symbolic_memory(&self) -> Result<BTreeMap<u64, ExpressionHandle>, String>;
    fn membership(&self, mem: &MemoryAccess) -> Result<bool, String>;
    fn range(&self, address: u64, size: u32) -> Result<bool, String>;
    fn expressions(&mut self) -> Result<Vec<ExpressionHandle>, String>;
    fn process(&mut self, inst: &InstructionHandle) -> Result<u32, String>;
    fn concretize(&mut self, mem: &MemoryAccess) -> Result<(), String>;
}

macro_rules! owner {
    ($ty:ty) => {
        impl Owner for $ty {
            fn assign_register(
                &mut self,
                expression: &ExpressionHandle,
                reg: &Register,
            ) -> Result<(), String> {
                self.assign_register_expression(expression, reg)
            }
            fn assign_memory(
                &mut self,
                expression: &ExpressionHandle,
                mem: &MemoryAccess,
            ) -> Result<(), String> {
                self.assign_memory_expression(expression, mem)
            }
            fn read_register(&mut self, reg: &Register) -> Result<BigUint, String> {
                self.read_register(reg, false)
            }
            fn read_memory(&mut self, mem: &MemoryAccess) -> Result<BigUint, String> {
                self.read_memory(mem, false)
            }
            fn symbolic_register(
                &mut self,
                reg: &Register,
            ) -> Result<Option<ExpressionHandle>, String> {
                self.symbolic_register(reg)
            }
            fn symbolic_memory(&self) -> Result<BTreeMap<u64, ExpressionHandle>, String> {
                self.symbolic_memory()
            }
            fn membership(&self, mem: &MemoryAccess) -> Result<bool, String> {
                self.is_memory_symbolized(mem)
            }
            fn range(&self, address: u64, size: u32) -> Result<bool, String> {
                self.is_memory_range_symbolized(address, size)
            }
            fn expressions(&mut self) -> Result<Vec<ExpressionHandle>, String> {
                Ok(self
                    .symbolic_registry_mut()?
                    .expressions()
                    .into_values()
                    .collect())
            }
            fn process(&mut self, inst: &InstructionHandle) -> Result<u32, String> {
                Ok(self.processing(inst)? as u32)
            }
            fn concretize(&mut self, mem: &MemoryAccess) -> Result<(), String> {
                self.concretize_memory(mem)
            }
        }
    };
}
owner!(ArmContext);
owner!(CallbackContext<'_>);

fn node(root: &NodeHandle) -> Result<Value, String> {
    Ok(json!([
        print_node(root)?,
        root.evaluate().to_string(),
        root.bitvector_size(),
        root.is_symbolized()
    ]))
}

struct Program {
    regs: Vec<Register>,
    target: Register,
    memory: MemoryAccess,
    output: MemoryAccess,
    expression: ExpressionHandle,
    small: ExpressionHandle,
    arch: usize,
    action: usize,
    full: bool,
}

impl Program {
    fn snapshot(&self, owner: &mut impl Owner) -> Result<Value, String> {
        if !self.full {
            return Err("'SymbolicExpression' object has no attribute 'getOriginRegister'".into());
        }
        let physical = [
            owner.read_register(&self.regs[0])?.to_string(),
            owner.read_register(&self.regs[2])?.to_string(),
            owner.read_memory(&self.memory)?.to_string(),
            owner.read_memory(&self.output)?.to_string(),
        ];
        let registers = [
            owner.symbolic_register(&self.regs[0])?.map(|e| e.id()),
            owner.symbolic_register(&self.regs[2])?.map(|e| e.id()),
        ];
        let bytes: Vec<_> = owner
            .symbolic_memory()?
            .into_iter()
            .map(|(a, e)| json!([a.to_string(), e.id(), e.is_symbolized()]))
            .collect();
        let membership = [
            owner.membership(&self.memory)?,
            owner.range(self.memory.address(), self.memory.size())?,
            owner.range(self.memory.address(), 0)?,
            owner.membership(&self.output)?,
        ];
        let expression = json!([
            self.expression.kind(),
            if self.expression.kind() == 1 {
                Some(self.expression.origin_register().get_id().0)
            } else {
                None
            },
            node(&self.expression.root()?)?
        ]);
        let mut expressions = owner.expressions()?;
        expressions.sort_by_key(|e| e.id());
        let expressions: Vec<_> = expressions
            .into_iter()
            .map(|e| json!([e.id(), e.kind(), e.comment()]))
            .collect();
        Ok(json!([
            physical[0],
            physical[1],
            physical[2],
            physical[3],
            registers,
            bytes,
            membership,
            expression,
            expressions
        ]))
    }

    fn work(&self, owner: &mut impl Owner, outputs: &mut Vec<Value>, active: &Cell<bool>) {
        capture(outputs, "before", self.snapshot(owner));
        capture(
            outputs,
            "assign-register",
            owner
                .assign_register(
                    if self.action == 2 {
                        &self.small
                    } else {
                        &self.expression
                    },
                    &self.target,
                )
                .map(|_| Value::Null),
        );
        capture(outputs, "register-state", self.snapshot(owner));
        capture(
            outputs,
            "assign-memory",
            owner
                .assign_memory(
                    if self.action == 3 {
                        &self.small
                    } else {
                        &self.expression
                    },
                    &self.memory,
                )
                .map(|_| Value::Null),
        );
        capture(outputs, "memory-state", self.snapshot(owner));
        active.set(false);
        let mut kept = Vec::new();
        if self.action != 5 {
            let codes: [u32; 3] = match self.arch {
                0 => [0xf9400061, 0x8b010002, 0xf9000462],
                1 => [0xe5931000, 0xe0802001, 0xe5832004],
                _ => [0x6819, 0x1842, 0x605a],
            };
            let size = if self.arch == 2 { 2 } else { 4 };
            for (index, code) in codes.into_iter().enumerate() {
                let mut inst = Instruction::default();
                if let Err(error) = inst.set_opcode(&code.to_le_bytes()[..size]) {
                    capture(outputs, "instruction", Err(error));
                    continue;
                }
                inst.set_address(0x4000 + (index * size) as u64);
                let inst = Rc::new(RefCell::new(inst));
                capture(
                    outputs,
                    "instruction",
                    owner.process(&inst).map(|fault| json!(fault)),
                );
                kept.extend(inst.borrow().expressions().iter().cloned());
            }
        }
        capture(outputs, "executed", self.snapshot(owner));
        capture(
            outputs,
            "concretize",
            owner.concretize(&self.memory).map(|_| Value::Null),
        );
        capture(outputs, "after", self.snapshot(owner));
    }
}

fn capture(outputs: &mut Vec<Value>, name: &str, value: Result<Value, String>) {
    outputs.push(json!([
        name,
        value.unwrap_or_else(|error| json!({"error":error}))
    ]));
}

fn serialize(outputs: &[Value], events: &[Value]) -> String {
    let text = format!(
        "{{\"outputs\":{},\"events\":{}}}",
        json!(outputs),
        json!(events)
    );
    let mut result = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii() {
            result.push(ch);
        } else {
            for unit in ch.encode_utf16(&mut [0; 2]) {
                result.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    result
}

fn run(request: String, full: bool) -> Result<String, String> {
    let Some(arg) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let architecture = if matches!(arg.arch, 1 | 2) {
        Architecture::Arm32
    } else {
        Architecture::Aarch64
    };
    let width = if architecture == Architecture::Arm32 {
        32
    } else {
        64
    };
    let size = width / 8;
    let mut donor = ArmContext::new();
    donor.set_architecture(architecture);
    let regs = (0..8)
        .map(|i| donor.register(&format!("{}{i}", if width == 32 { "r" } else { "x" })))
        .collect::<Result<Vec<_>, _>>()?;
    let address = if arg.action == 5 {
        0u64.wrapping_sub(u64::from(size / 2))
    } else {
        0x1000
    };
    let memory = MemoryAccess::new(address, size)?;
    let output = MemoryAccess::new(address.wrapping_add(u64::from(size)), size)?;
    let mut ctx = ArmContext::new();
    let mut outputs = Vec::new();
    if arg.arch == 3 {
        let root = AstContext::bitvector(&donor.ast_context(), 5u32.into(), width)?;
        let expr = donor.new_expression(Some(&root), String::new())?;
        capture(
            &mut outputs,
            "register",
            ctx.assign_register_expression(&expr, &regs[0])
                .map(|_| Value::Null),
        );
        capture(
            &mut outputs,
            "memory",
            ctx.assign_memory_expression(&expr, &memory)
                .map(|_| Value::Null),
        );
        capture(
            &mut outputs,
            "query",
            ctx.is_memory_symbolized(&memory).map(|v| json!(v)),
        );
        capture(
            &mut outputs,
            "range",
            ctx.is_memory_range_symbolized(0, 0).map(|v| json!(v)),
        );
        return Ok(serialize(&outputs, &[]));
    }
    ctx.set_architecture(architecture);
    ctx.set_thumb(arg.arch == 2);
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    if matches!(arg.mode, 1 | 3) {
        ctx.set_mode(Mode::AlignedMemory, true);
    }
    if arg.mode == 2 {
        ctx.set_mode(Mode::MemoryArray, true);
    }
    if arg.mode == 3 {
        ctx.set_mode(Mode::OnlyOnSymbolized, true);
    }
    ctx.write_register(&regs[0], &37u32.into(), true)?;
    let mask = (BigUint::from(1u32) << width as usize) - 1u32;
    ctx.write_register(&regs[3], &(BigUint::from(address) & &mask), true)?;
    ctx.write_memory(&memory, &5u32.into(), true)?;
    let ast = ctx.ast_context();
    let variable = ctx.new_symbolic_variable(width, "in_輸入".into())?;
    let input = AstContext::variable(&ast, variable.clone())?;
    let value = match arg.seed {
        0 => 0u32.into(),
        1 => 37u32.into(),
        _ => mask.clone(),
    };
    ctx.set_concrete_variable_value(&variable, value.clone())?;
    let root = if arg.action == 4 {
        AstContext::bitvector(&ast, (value + 5u32) & mask, width)?
    } else {
        AstContext::binary(
            &ast,
            BinaryOp::Add,
            &input,
            &AstContext::bitvector(&ast, 5u32.into(), width)?,
        )?
    };
    let expression = ctx.new_expression(Some(&root), "injected".into())?;
    let small = ctx.new_expression(
        Some(&AstContext::bitvector(&ast, 7u32.into(), 8)?),
        "small".into(),
    )?;
    let replacement = AstContext::bitvector(&ast, 0x12345678u32.into(), width)?;
    let active = Rc::new(Cell::new(true));
    let events = Rc::new(RefCell::new(Vec::<Value>::new()));
    // The pinned Python callback binding keeps returned PyAstNode owners alive.
    // Retain those nodes in verification transport, without changing production ownership.
    let callback_nodes = Rc::new(RefCell::new(Vec::<NodeHandle>::new()));
    if arg.hook != 0 {
        for memory_write in [false, true] {
            let active = active.clone();
            let events = events.clone();
            let expression = expression.clone();
            let hook = arg.hook;
            let observe = move |owner: &CallbackContext<'_>, key: u64, value: &BigUint| {
                if !active.get() {
                    return Ok(());
                }
                let kind = if memory_write { "mw" } else { "rw" };
                events.borrow_mut().push(json!([
                    kind,
                    key.to_string(),
                    value.to_string(),
                    owner.symbolic_memory()?.len(),
                    expression.kind()
                ]));
                if (hook == 2 && !memory_write) || (hook == 3 && memory_write) {
                    return Err("assignment write blocked".into());
                }
                Ok(())
            };
            if memory_write {
                ctx.on_memory_write(CallbackId(0), move |owner, mem, value| {
                    observe(owner, mem.address(), value)
                });
            } else {
                ctx.on_register_write(CallbackId(0), move |owner, reg, value| {
                    observe(owner, u64::from(reg.get_id().0), value)
                });
            }
        }
        let events = events.clone();
        let active = active.clone();
        let expression = expression.clone();
        let count = Cell::new(0);
        let hook = arg.hook;
        let callback_nodes = callback_nodes.clone();
        ctx.on_symbolic_simplification(CallbackId(0), move |owner, node| {
            if !active.get() {
                if let Some(node) = node { callback_nodes.borrow_mut().push(node.clone()); }
                return Ok(node.cloned());
            }
            let root = node.ok_or("Missing callback node")?;
            count.set(count.get() + 1);
            events.borrow_mut().push(json!(["s", root.bitvector_size(), owner.symbolic_memory()?.len(), expression.kind()]));
            if count.get() == 2 {
                if hook == 4 { return Err("Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You must return a AstNode object.".into()); }
                if hook == 5 { expression.set_root(&replacement)?; }
                if matches!(hook, 6 | 7) { owner.set_mode(Mode::MemoryArray, hook == 7); }
            }
            callback_nodes.borrow_mut().push(root.clone());
            Ok(Some(root.clone()))
        });
    }
    let target = if arg.action == 1 {
        donor.register(if width == 32 { "n" } else { "w0" })?
    } else {
        regs[0].clone()
    };
    let p = Program {
        regs,
        target,
        memory,
        output,
        expression,
        small,
        arch: arg.arch,
        action: arg.action,
        full,
    };
    if arg.entry != 0 {
        let outputs = Rc::new(RefCell::new(outputs));
        let inner = outputs.clone();
        let events_inner = events.clone();
        let trigger = p.regs[7].clone();
        ctx.on_register_read(CallbackId(1), move |owner, reg| {
            events_inner
                .borrow_mut()
                .push(json!(["entry", reg.get_id().0]));
            p.work(owner, &mut inner.borrow_mut(), &active);
            Ok(())
        });
        let result = ctx
            .read_register(&trigger, true)
            .map(|v| json!(v.to_string()));
        capture(&mut outputs.borrow_mut(), "callback", result);
        return Ok(serialize(&outputs.borrow(), &events.borrow()));
    }
    p.work(&mut ctx, &mut outputs, &active);
    Ok(serialize(&outputs, &events.borrow()))
}

/// Replay the initial native binding observation, including its missing-method failure.
pub fn scenario(request: String) -> Result<String, String> {
    run(request, false)
}

/// Replay the complete native state observer, returning exact observations or a fixture error.
pub fn complete(request: String) -> Result<String, String> {
    run(request, true)
}

/// Observe SSA dependency expiry while a SET callback replaces the sole source reference.
pub fn lifetime(request: String) -> Result<String, String> {
    let fields: BTreeMap<String, Box<RawValue>> = match serde_json::from_str(&request) {
        Ok(fields) => fields,
        Err(_) => return Ok("\"invalid request\"".into()),
    };
    let field = |name: &str| {
        fields
            .get(name)?
            .get()
            .parse::<i64>()
            .ok()
            .filter(|&v| (0..2).contains(&v))
    };
    let (Some(arch), Some(memory), Some(fold)) = (field("arch"), field("memory"), field("fold"))
    else {
        return Ok("\"invalid request\"".into());
    };
    if fields.len() != 3 {
        return Ok("\"invalid request\"".into());
    }
    let mut ctx = ArmContext::new();
    ctx.set_architecture(if arch == 0 {
        Architecture::Aarch64
    } else {
        Architecture::Arm32
    });
    let width = if arch == 0 { 64 } else { 32 };
    let ast = ctx.ast_context();
    let old = ctx.new_expression(
        Some(&AstContext::bitvector(&ast, 42u32.into(), width)?),
        "old".into(),
    )?;
    let old_id = old.id();
    let reference = AstContext::reference(&ast, old)?;
    let source = ctx.new_expression(Some(&reference), "source".into())?;
    drop(reference);
    ctx.set_mode(Mode::ConstantFolding, fold == 1);
    let events = Rc::new(RefCell::new(Vec::<Value>::new()));
    let observed = events.clone();
    let shared = source.clone();
    let callback = move |owner: &mut CallbackContext<'_>, value: &BigUint| {
        observed.borrow_mut().push(json!([
            value.to_string(),
            owner.symbolic_expression_exists(old_id)?
        ]));
        shared.set_root(&AstContext::bitvector(
            &owner.ast_context(),
            99u32.into(),
            width,
        )?)?;
        observed
            .borrow_mut()
            .push(json!(owner.symbolic_expression_exists(old_id)?));
        Ok(())
    };
    let physical = if memory == 1 {
        ctx.on_memory_write(CallbackId(0), move |owner, _, value| callback(owner, value));
        let memory = MemoryAccess::new(0x1000, width / 8)?;
        ctx.assign_memory_expression(&source, &memory)?;
        ctx.read_memory(&memory, false)?
    } else {
        ctx.on_register_write(CallbackId(0), move |owner, _, value| callback(owner, value));
        let register = ctx.register(if arch == 0 { "x0" } else { "r0" })?;
        ctx.assign_register_expression(&source, &register)?;
        ctx.read_register(&register, false)?
    };
    Ok(json!([
        *events.borrow(),
        ctx.symbolic_expression_exists(old_id)?,
        physical.to_string(),
        source.root()?.evaluate().to_string()
    ])
    .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_integer_tokens_keep_python_duplicate_and_negative_zero_rules() {
        assert!(parse(r#"{"arch":-0,"mode":0,"seed":0,"action":0,"hook":0,"entry":0}"#).is_some());
        assert_eq!(
            parse(r#"{"arch":2,"arch":0,"mode":0,"seed":0,"action":0,"hook":0,"entry":0}"#)
                .map(|arg| arg.arch),
            Some(0)
        );
        assert!(parse(r#"{"arch":0.0,"mode":0,"seed":0,"action":0,"hook":0,"entry":0}"#).is_none());
    }
}
