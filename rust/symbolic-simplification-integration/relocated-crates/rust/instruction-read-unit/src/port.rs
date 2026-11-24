//! Differential observer for instruction-aware reads in the binding-free ARM cores.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{
    AstContext, EffectSet, EffectValue, Instruction, MemoryAccess, NodeHandle, OperandWrapper,
    VariableHandle, print_node,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

const INVALID: &str = "\"invalid request\"";
const SIZES: [u32; 8] = [1, 2, 4, 8, 10, 16, 32, 64];

impl Fixture {
    fn prepopulated(&mut self, action: usize, symbolic: bool, wrapped: bool) -> Result<(), String> {
        let ast = self.ctx.ast_context();
        let bits = self.base.get_bit_size();
        let seed_load = AstContext::bitvector(&ast, 0xaau32.into(), 8)?;
        let seed_read = AstContext::bitvector(&ast, 9u32.into(), bits)?;
        let seed_imm = AstContext::bitvector(&ast, 7u32.into(), 8)?;
        let seed_store = AstContext::bitvector(&ast, 0xbbu32.into(), 8)?;
        let seed_write = AstContext::bitvector(&ast, 4u32.into(), bits)?;
        let seed_expr = self.ctx.new_expression_without_callbacks(
            &AstContext::bitvector(&ast, 0x55u32.into(), 8)?,
            "seed".into(),
        )?;
        self.inst
            .loads_mut()
            .insert(&MemoryAccess::new(0x300, 1)?, Some(&seed_load));
        self.inst
            .reads_mut()
            .insert(&self.segment, Some(&seed_read));
        self.inst
            .immediates_mut()
            .insert(&Immediate::new(7, 1)?, Some(&seed_imm));
        self.inst
            .stores_mut()
            .insert(&MemoryAccess::new(0x400, 1)?, Some(&seed_store));
        self.inst
            .writes_mut()
            .insert(&self.index, Some(&seed_write));
        self.inst.set_undefined_register(&self.index);
        self.inst.add_symbolic_expression(Some(&seed_expr))?;
        self.inst
            .operands_mut()
            .push(OperandWrapper::from_immediate(&Immediate::new(9, 1)?));
        self.inst.set_address(0x3000);
        self.inst.set_thread_id(17);
        self.inst.set_branch(true);
        self.inst.set_taint(true);
        self.inst.set_thumb(true);
        if symbolic {
            self.ctx
                .symbolize_register_without_callbacks(&self.base, "base".into())?;
        }
        let mut m = MemoryAccess::new(0x100, 4)?;
        if action == 2 {
            *m.base_mut() = self.base.clone();
            *m.index_mut() = self.index.clone();
        }
        if action == 5 && symbolic {
            self.ctx.set_mode(Mode::AlignedMemory, true);
            self.ctx
                .symbolize_memory_without_callbacks(&m, "memory".into())?;
        }
        if action == 2 {
            let trace = self.trace.clone();
            let index = self.index.get_id();
            self.ctx.on_register_read(CallbackId(0), move |_, r| {
                trace.row(json!(["reg-hook", r.get_name()]));
                if r.get_id() == index {
                    Err("register hook failure".into())
                } else {
                    Ok(())
                }
            });
        }
        let result = match action {
            1 => self.imm(&Immediate::new(5, 4)?, true, wrapped),
            2 | 5 => self.mem(&mut m, true, wrapped),
            3 => {
                let mut r = self.base.clone();
                r.properties_mut().set_shift_type(10)?;
                self.reg(&r, true, wrapped)
            }
            6 => self.imm(&Immediate::new(3, 4)?, true, wrapped),
            _ => self.reg(&self.base.clone(), true, wrapped),
        };
        let first = self.record("first", result)?;
        let second = match action {
            4 => {
                self.ctx
                    .write_register(&self.base, &0x201u32.into(), false)?;
                let r = self.reg(&self.base.clone(), true, wrapped);
                self.record("second", r)?
            }
            5 => {
                let r = self.mem(&mut m, true, wrapped);
                self.record("second", r)?
            }
            6 => {
                let mut i = Immediate::new(3, 4)?;
                i.properties_mut().set_shift_type(2)?;
                i.properties_mut().set_shift_immediate(2);
                let r = self.imm(&i, true, wrapped);
                self.record("second", r)?
            }
            _ => None,
        };
        let member = |n: &NodeHandle| match action {
            1 | 6 => contains(self.inst.immediates(), n),
            2 | 5 => contains(self.inst.loads(), n),
            _ => contains(self.inst.reads(), n),
        };
        if let Some(n) = &first {
            self.trace.row(json!(["membership", "first", member(n)]));
        }
        if let Some(n) = &second {
            self.trace.row(json!(["membership", "second", member(n)]));
            self.trace.row(json!([
                "same-node",
                first.as_ref().is_some_and(|first| first.ptr_eq(n))
            ]));
        }
        if action == 2 {
            for e in self.inst.loads().groups().flat_map(|g| g.members()) {
                if e.value().address() == 0x100 {
                    self.trace.node(
                        &self.ctx,
                        "published-load",
                        e.node().ok_or("missing published node")?,
                    )?;
                }
            }
        }
        self.snapshot(false)?;
        self.trace.row(json!([
            "seed-handles",
            contains(self.inst.loads(), &seed_load),
            contains(self.inst.reads(), &seed_read),
            contains(self.inst.immediates(), &seed_imm),
            contains(self.inst.stores(), &seed_store),
            contains(self.inst.writes(), &seed_write),
            self.inst.expressions().len() == 1 && self.inst.expressions()[0].ptr_eq(&seed_expr)
        ]));
        self.trace.row(json!([
            "sentinels",
            self.inst.address(),
            self.inst.thread_id(),
            self.inst.is_branch(),
            self.inst.is_tainted(),
            self.inst.is_thumb(),
            self.inst.operands().len(),
            self.inst.undefined_registers().count()
        ]));
        Ok(())
    }
    fn foreign_implicit(&mut self, position: usize, wrapped: bool) -> Result<(), String> {
        let other = Fixture::new(if self.arch == Architecture::Arm32 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        })?;
        let mut m = MemoryAccess::new(0x100, 4)?;
        *m.base_mut() = self.base.clone();
        *m.index_mut() = self.index.clone();
        if position == 0 || position == 3 {
            *m.segment_mut() = other.base.clone();
        }
        if position == 1 || position == 3 {
            *m.base_mut() = other.base.clone();
        }
        if position == 2 || position == 3 {
            *m.index_mut() = other.base.clone();
        }
        let trace = self.trace.clone();
        self.ctx.on_register_read(CallbackId(0), move |_, r| {
            trace.row(json!(["reg-hook", r.get_name()]));
            Ok(())
        });
        let result = self.mem(&mut m, true, wrapped);
        self.record("result", result)?;
        self.snapshot(true)
    }
    fn refresh_failure(
        &mut self,
        failing_index: bool,
        symbolic: bool,
        wrapped: bool,
    ) -> Result<(), String> {
        self.ctx
            .write_register(&self.base, &0xfcu32.into(), false)?;
        let mut m = self.lea_memory()?;
        self.ctx.init_lea_ast(&mut m, true)?;
        if symbolic {
            self.ctx
                .symbolize_memory_without_callbacks(&m, "memory".into())?;
        }
        self.refresh_hooks(Some(if failing_index {
            self.index.clone()
        } else {
            self.base.clone()
        }));
        let result = self.mem(&mut m, true, wrapped);
        self.record("result", result)?;
        self.operand(&m);
        self.trace.row(json!([
            "lea",
            number(m.lea().ok_or("missing LEA")?.evaluate())?
        ]));
        self.snapshot(true)?;
        self.trace.row(json!([
            "probe-memory",
            number(self.ctx.read_memory(&MemoryAccess::new(0x100, 4)?, true)?)?
        ]));
        self.trace.row(json!([
            "probe-register",
            self.base.get_name(),
            number(self.ctx.read_register(&self.base, true)?)?
        ]));
        Ok(())
    }
    fn run(&mut self, request: Request) -> Result<(), String> {
        let Request {
            family, a, b, c, ..
        } = request;
        match family.as_str() {
            "scalar" => self.scalar(a, b != 0, c),
            "memory" => self.memory(a, b, c),
            "implicit" => self.implicit(a, b != 0, c != 0),
            "callbacks" => self.callbacks(a, b, c != 0),
            "failure" => self.failure(a, b != 0),
            "identity" => self.identity(a, b != 0, c != 0),
            "wrapping" => self.wrapping(a, b != 0, c != 0),
            "live-index" => self.live_index(a, b != 0, c != 0),
            "mixed-refresh" => self.mixed_refresh(a, b != 0, c != 0),
            "prepopulated" => self.prepopulated(a, b != 0, c != 0),
            "foreign-implicit" => self.foreign_implicit(a, c != 0),
            "refresh-failure" => self.refresh_failure(a != 0, b != 0, c != 0),
            _ => Err("invalid fixture family".into()),
        }
    }
}

/// Return ordered core observations for a bounded request, or stable invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let result = (|| {
        let mut f = Fixture::new(request.arch)?;
        f.run(request)?;
        serde_json::to_string(&*f.trace.0.borrow()).map_err(|e| e.to_string())
    })();
    Ok(match result {
        Ok(value) => value,
        Err(error) => json!([["fixture-error", error]]).to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_tokens_preserve_integer_and_duplicate_key_rules() {
        let valid = r#"{"arch":"arm32","family":"scalar","a":99,"\u0061":-0,"b":0,"c":0}"#;
        assert!(parse(valid).is_some());
        for token in ["false", "0.0", "0e0", "null", "-1", "18446744073709551616"] {
            assert!(
                parse(&format!(
                    r#"{{"arch":"arm32","family":"scalar","a":{token},"b":0,"c":0}}"#
                ))
                .is_none()
            );
        }
    }
    #[test]
    fn refresh_failure_is_observable_without_a_load() -> Result<(), String> {
        for arch in ["arm32", "aarch64"] {
            let output = scenario(format!(
                r#"{{"arch":"{arch}","family":"refresh-failure","a":1,"b":1,"c":1}}"#
            ))?;
            let rows: Vec<Value> = serde_json::from_str(&output).map_err(|e| e.to_string())?;
            assert!(rows.contains(&json!(["state", 0, 0, 0, 0, 0, 0])));
            assert!(rows.contains(&json!(["result", "refresh hook failure"])));
        }
        Ok(())
    }
}

impl Fixture {
    fn callbacks(&mut self, action: usize, mode: usize, wrapped: bool) -> Result<(), String> {
        self.ctx.set_mode(Mode::AlignedMemory, mode == 2);
        self.ctx.set_mode(Mode::MemoryArray, mode == 3);
        self.ctx.set_mode(Mode::SymbolizeLoad, mode == 3);
        let mut m = self.lea_memory()?;
        if action == 6 {
            *m.segment_mut() = self.segment.clone();
        }
        if action == 0 {
            self.ctx
                .write_register(&self.base, &0xfcu32.into(), false)?;
            self.ctx.init_lea_ast(&mut m, true)?;
        }
        if mode != 0 {
            self.ctx.symbolize_memory_without_callbacks(
                &MemoryAccess::new(0x100, 4)?,
                "old-memory".into(),
            )?;
        }
        if mode == 3 {
            self.ctx
                .write_memory(&MemoryAccess::new(0x200, 4)?, &0x88776655u32.into(), false)?;
        }
        let trace = self.trace.clone();
        let base = self.base.clone();
        self.ctx
            .on_memory_read(CallbackId(0), move |owner, access| {
                trace.row(json!(["mem-hook", access.address(), access.size()]));
                if action == 1 {
                    return Err("memory hook failure".into());
                }
                if action == 0 || action == 4 {
                    owner.write_register(
                        &base,
                        &BigUint::from(if action == 0 { 0x1fcu32 } else { 0x200 }),
                        false,
                    )?;
                }
                Ok(())
            });
        let trace = self.trace.clone();
        let (base, index, segment) = (
            self.base.get_id(),
            self.index.get_id(),
            self.segment.get_id(),
        );
        self.ctx.on_register_read(CallbackId(0), move |owner, r| {
            trace.row(json!(["reg-hook", r.get_name()]));
            if (action == 2 && r.get_id() == base)
                || (action == 3 && r.get_id() == index)
                || (action == 6 && r.get_id() == segment)
            {
                return Err("register hook failure".into());
            }
            if action == 5 && r.get_id() == base {
                owner.write_memory(&MemoryAccess::new(0x100, 4)?, &0x55667788u32.into(), false)?;
            }
            Ok(())
        });
        let result = self.mem(&mut m, true, wrapped);
        self.record("result", result)?;
        self.operand(&m);
        self.snapshot(true)?;
        match self.ctx.read_memory(&MemoryAccess::new(0x100, 4)?, true) {
            Ok(value) => self.trace.row(json!(["probe-memory", number(value)?])),
            Err(error) => self.trace.row(json!(["probe-memory", error])),
        }
        for r in [&self.base, &self.index] {
            match self.ctx.read_register(r, true) {
                Ok(value) => {
                    self.trace
                        .row(json!(["probe-register", r.get_name(), number(value)?]))
                }
                Err(error) => self
                    .trace
                    .row(json!(["probe-register", r.get_name(), error])),
            }
        }
        Ok(())
    }
    fn failure(&mut self, kind: usize, aware: bool) -> Result<(), String> {
        let result = match kind {
            0 => self.imm(&Immediate::default(), aware, false),
            1 => self.reg(&Register::default(), aware, false),
            2 => self.mem(&mut MemoryAccess::default(), aware, false),
            3 | 4 => {
                let mut r = self.base.clone();
                r.properties_mut()
                    .set_shift_type(if kind == 3 { 5 } else { 10 })?;
                self.reg(&r, aware, kind == 3)
            }
            5 => {
                let mut empty = ArmContext::new();
                let i = Immediate::new(3, 4)?;
                if aware {
                    empty.immediate_ast_for_instruction(&mut self.inst, &i)
                } else {
                    empty.immediate_ast(&i)
                }
            }
            _ => {
                let other = Fixture::new(if self.arch == Architecture::Arm32 {
                    Architecture::Aarch64
                } else {
                    Architecture::Arm32
                })?;
                self.reg(&other.base, aware, false)
            }
        };
        self.record("result", result)?;
        self.snapshot(true)
    }
    fn identity(&mut self, kind: usize, symbolic: bool, wrapped: bool) -> Result<(), String> {
        let mut m = MemoryAccess::new(0x100, 4)?;
        if symbolic && kind == 0 {
            self.ctx
                .symbolize_register_without_callbacks(&self.base, "base".into())?;
        }
        if symbolic && kind == 2 {
            self.ctx.set_mode(Mode::AlignedMemory, true);
            self.ctx
                .symbolize_memory_without_callbacks(&m, "memory".into())?;
        }
        let mut call = |this: &mut Self| match kind {
            0 => this.reg(&this.base.clone(), true, wrapped),
            1 => this.imm(&Immediate::new(3, 4)?, true, wrapped),
            _ => this.mem(&mut m, true, wrapped),
        };
        let result = call(self);
        let first = self.record("first", result)?;
        let result = call(self);
        let second = self.record("second", result)?;
        self.trace.row(json!([
            "same-node",
            match (&first, &second) {
                (Some(a), Some(b)) => a.ptr_eq(b),
                (None, None) => true,
                _ => false,
            }
        ]));
        self.snapshot(false)?;
        if symbolic && kind != 1 {
            let variable = self.ctx.symbolic_registry()?.variable(0)?;
            if kind == 0 {
                self.ctx
                    .set_concrete_register_variable(&variable, 0x12345678u32.into())?;
            } else {
                self.ctx
                    .set_concrete_memory_variable(&variable, 0x12345678u32.into())?;
            }
        } else if kind == 0 {
            self.ctx
                .write_register(&self.base, &0x201u32.into(), false)?;
        } else if kind == 2 {
            self.ctx.write_memory(&m, &0x12345678u32.into(), false)?;
        }
        if let Some(n) = first {
            self.trace.node(&self.ctx, "retained-first", &n)?;
        }
        if let Some(n) = second {
            self.trace.node(&self.ctx, "retained-second", &n)?;
        }
        Ok(())
    }
    fn wrapping(&mut self, origin: usize, array: bool, symbolic: bool) -> Result<(), String> {
        self.ctx.set_mode(Mode::MemoryArray, array);
        self.ctx.set_mode(Mode::SymbolizeLoad, true);
        let mut m = MemoryAccess::new([u64::MAX, u64::MAX - 1, 0][origin], 4)?;
        self.ctx.write_memory(&m, &0x44332211u32.into(), false)?;
        if symbolic {
            self.ctx
                .symbolize_memory_without_callbacks(&m, "wrapped".into())?;
        }
        let result = self.mem(&mut m, true, true);
        self.record("result", result)?;
        self.snapshot(true)
    }
    fn live_index(&mut self, mode: usize, failing: bool, wrapped: bool) -> Result<(), String> {
        self.ctx.set_mode(Mode::MemoryArray, mode != 0);
        self.ctx.set_mode(Mode::SymbolizeLoad, mode == 2);
        let variable = self
            .ctx
            .symbolize_register_without_callbacks(&self.base, "address".into())?;
        let mut m = MemoryAccess::new(0x100, 4)?;
        *m.base_mut() = self.base.clone();
        self.ctx.init_lea_ast(&mut m, true)?;
        self.ctx
            .symbolize_memory_without_callbacks(&m, "old-memory".into())?;
        self.ctx
            .write_memory(&MemoryAccess::new(0x200, 4)?, &0x88776655u32.into(), false)?;
        let trace = self.trace.clone();
        self.ctx.on_register_read(CallbackId(0), move |owner, r| {
            trace.row(json!(["reg-hook", r.get_name()]));
            owner.set_concrete_register_variable(&variable, 0x200u32.into())?;
            if failing {
                Err("register hook failure".into())
            } else {
                Ok(())
            }
        });
        let result = self.mem(&mut m, true, wrapped);
        self.record("result", result)?;
        self.trace.row(json!([
            "lea",
            number(m.lea().ok_or("missing LEA")?.evaluate())?
        ]));
        self.snapshot(true)?;
        self.trace.row(json!([
            "registry",
            self.ctx.symbolic_expressions()?.len(),
            self.ctx.symbolic_variables()?.len()
        ]));
        Ok(())
    }
    fn lea_memory(&self) -> Result<MemoryAccess, String> {
        let mut m = MemoryAccess::new(0x100, 4)?;
        *m.base_mut() = self.base.clone();
        *m.index_mut() = self.index.clone();
        *m.scale_mut() = Immediate::new(1, self.base.get_size())?;
        Ok(m)
    }
    fn mixed_refresh(&mut self, mask: usize, aligned: bool, wrapped: bool) -> Result<(), String> {
        self.ctx.set_mode(Mode::AlignedMemory, aligned);
        self.ctx
            .write_register(&self.base, &0xfcu32.into(), false)?;
        let mut m = self.lea_memory()?;
        self.ctx.init_lea_ast(&mut m, true)?;
        let mut old: Vec<VariableHandle> = Vec::new();
        for offset in 0..4 {
            if [2, 5, 15][mask] & (1 << offset) != 0 {
                old.push(self.ctx.symbolize_memory_without_callbacks(
                    &MemoryAccess::new(0x100 + offset, 1)?,
                    "old-byte".into(),
                )?);
            }
        }
        let conflicting = self.ctx.symbolize_memory_without_callbacks(
            &MemoryAccess::new(0x200, 4)?,
            "new-owner".into(),
        )?;
        self.ctx
            .set_concrete_memory_variable(&conflicting, 0xaabbccddu32.into())?;
        self.refresh_hooks(None);
        let result = self.mem(&mut m, true, wrapped);
        let n = self.record("result", result)?;
        self.operand(&m);
        self.snapshot(true)?;
        for variable in old {
            self.ctx
                .set_concrete_memory_variable(&variable, 0x99u32.into())?;
        }
        self.ctx
            .set_concrete_memory_variable(&conflicting, 0x01020304u32.into())?;
        if let Some(n) = n {
            self.trace.node(&self.ctx, "retained-first", &n)?;
        }
        Ok(())
    }
    fn refresh_hooks(&mut self, failing: Option<Register>) {
        let trace = self.trace.clone();
        let base = self.base.clone();
        self.ctx.on_memory_read(CallbackId(0), move |owner, m| {
            trace.row(json!(["mem-hook", m.address(), m.size()]));
            owner.write_register(&base, &0x1fcu32.into(), false)
        });
        let trace = self.trace.clone();
        self.ctx.on_register_read(CallbackId(0), move |_, r| {
            trace.row(json!(["reg-hook", r.get_name()]));
            if failing.as_ref().is_some_and(|f| f.get_id() == r.get_id()) {
                Err("refresh hook failure".into())
            } else {
                Ok(())
            }
        });
    }
}

struct Request {
    arch: Architecture,
    family: String,
    a: usize,
    b: usize,
    c: usize,
}

fn parse(text: &str) -> Option<Request> {
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text).ok()?;
    if fields.len() != 5 {
        return None;
    }
    let string = |key: &str| serde_json::from_str::<String>(fields.get(key)?.get()).ok();
    let integer = |key: &str| match fields.get(key)?.get() {
        "-0" => Some(0),
        token => serde_json::from_str::<usize>(token).ok(),
    };
    let arch = match string("arch")?.as_str() {
        "arm32" => Architecture::Arm32,
        "aarch64" => Architecture::Aarch64,
        _ => return None,
    };
    let (family, a, b, c) = (
        string("family")?,
        integer("a")?,
        integer("b")?,
        integer("c")?,
    );
    let shape = match family.as_str() {
        "scalar" => (6, 2, 4),
        "memory" => (8, 5, 8),
        "implicit" => (8, 2, 2),
        "callbacks" => (7, 4, 2),
        "failure" => (7, 2, 1),
        "identity" | "wrapping" | "live-index" | "mixed-refresh" => (3, 2, 2),
        "prepopulated" => (7, 2, 2),
        "foreign-implicit" => (4, 1, 2),
        "refresh-failure" => (2, 2, 2),
        _ => return None,
    };
    (a < shape.0 && b < shape.1 && c < shape.2).then_some(Request {
        arch,
        family,
        a,
        b,
        c,
    })
}

fn number(value: BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_str_radix(10)).map_err(|e| e.to_string())
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);
impl Trace {
    fn row(&self, row: Value) {
        self.0.borrow_mut().push(row);
    }
    fn node(&self, ctx: &ArmContext, label: &str, node: &NodeHandle) -> Result<(), String> {
        self.row(json!([
            label,
            number(node.evaluate())?,
            node.bitvector_size(),
            node.is_symbolized()
        ]));
        let context = ctx.ast_context();
        for representation in 0..3 {
            context.borrow_mut().set_representation(representation)?;
            self.row(json!(["print", label, representation, print_node(node)?]));
        }
        context.borrow_mut().set_representation(0)?;
        Ok(())
    }
    fn attempt(
        &self,
        ctx: &ArmContext,
        label: &str,
        result: Result<NodeHandle, String>,
    ) -> Result<Option<NodeHandle>, String> {
        match result {
            Ok(node) => {
                self.node(ctx, label, &node)?;
                Ok(Some(node))
            }
            Err(error) => {
                self.row(json!([label, error]));
                Ok(None)
            }
        }
    }
}

fn contains<T: EffectValue>(effects: &EffectSet<T>, node: &NodeHandle) -> bool {
    effects
        .groups()
        .flat_map(|group| group.members())
        .any(|entry| entry.node().is_some_and(|member| member.ptr_eq(node)))
}

struct Fixture {
    ctx: ArmContext,
    inst: Instruction,
    base: Register,
    index: Register,
    segment: Register,
    trace: Trace,
    arch: Architecture,
}
impl Fixture {
    fn new(arch: Architecture) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let arm = arch == Architecture::Arm32;
        let base = ctx.register(if arm { "r0" } else { "x0" })?;
        let index = ctx.register(if arm { "r1" } else { "x1" })?;
        let segment = ctx.register(if arm { "r2" } else { "x2" })?;
        for (register, value) in [(&base, 0x100u32), (&index, 4), (&segment, 9)] {
            ctx.write_register(register, &value.into(), false)?;
        }
        ctx.write_memory(&MemoryAccess::new(0x100, 8)?, &0x44332211u32.into(), false)?;
        ctx.write_memory(&MemoryAccess::new(0x200, 8)?, &0x88776655u32.into(), false)?;
        Ok(Self {
            ctx,
            inst: Instruction::default(),
            base,
            index,
            segment,
            trace: Trace::default(),
            arch,
        })
    }
    fn reg(&mut self, value: &Register, aware: bool, wrapped: bool) -> Result<NodeHandle, String> {
        if wrapped {
            let mut operand = OperandWrapper::from_register(value);
            if aware {
                self.ctx
                    .operand_ast_for_instruction(&mut self.inst, &mut operand)
            } else {
                self.ctx.operand_ast(&mut operand)
            }
        } else if aware {
            self.ctx.register_ast_for_instruction(&mut self.inst, value)
        } else {
            self.ctx.register_ast(value)
        }
    }
    fn imm(&mut self, value: &Immediate, aware: bool, wrapped: bool) -> Result<NodeHandle, String> {
        if wrapped {
            let mut operand = OperandWrapper::from_immediate(value);
            if aware {
                self.ctx
                    .operand_ast_for_instruction(&mut self.inst, &mut operand)
            } else {
                self.ctx.operand_ast(&mut operand)
            }
        } else if aware {
            self.ctx
                .immediate_ast_for_instruction(&mut self.inst, value)
        } else {
            self.ctx.immediate_ast(value)
        }
    }
    fn mem(
        &mut self,
        value: &mut MemoryAccess,
        aware: bool,
        wrapped: bool,
    ) -> Result<NodeHandle, String> {
        if !wrapped {
            return if aware {
                self.ctx.memory_ast_for_instruction(&mut self.inst, value)
            } else {
                self.ctx.memory_ast(value)
            };
        }
        let mut operand = OperandWrapper::from_memory(value);
        let result = if aware {
            self.ctx
                .operand_ast_for_instruction(&mut self.inst, &mut operand)
        } else {
            self.ctx.operand_ast(&mut operand)
        };
        *value = operand.memory().clone();
        result
    }
    fn record(
        &self,
        label: &str,
        result: Result<NodeHandle, String>,
    ) -> Result<Option<NodeHandle>, String> {
        self.trace.attempt(&self.ctx, label, result)
    }
    fn snapshot(&self, details: bool) -> Result<(), String> {
        let i = &self.inst;
        self.trace.row(json!([
            "state",
            i.loads().len(),
            i.reads().len(),
            i.immediates().len(),
            i.stores().len(),
            i.writes().len(),
            i.expressions().len()
        ]));
        if !details {
            return Ok(());
        }
        for entry in i.loads().groups().flat_map(|group| group.members()) {
            let m = entry.value();
            let n = entry.node().ok_or("missing load node")?;
            self.trace.row(json!([
                "load",
                m.address(),
                m.size(),
                m.lea().is_some(),
                number(n.evaluate())?,
                n.bitvector_size(),
                n.is_symbolized()
            ]));
        }
        for entry in i.reads().groups().flat_map(|group| group.members()) {
            let r = entry.value();
            let n = entry.node().ok_or("missing register node")?;
            self.trace.row(json!([
                "read",
                r.get_name(),
                r.properties().get_shift_type(),
                r.properties().get_extend_type(),
                number(n.evaluate())?,
                n.bitvector_size(),
                n.is_symbolized()
            ]));
        }
        for entry in i.immediates().groups().flat_map(|group| group.members()) {
            let v = entry.value();
            let n = entry.node().ok_or("missing immediate node")?;
            self.trace.row(json!([
                "immediate",
                v.get_value(),
                v.get_size(),
                v.properties().get_shift_type(),
                number(n.evaluate())?,
                n.bitvector_size(),
                n.is_symbolized()
            ]));
        }
        Ok(())
    }
    fn operand(&self, m: &MemoryAccess) {
        self.trace
            .row(json!(["operand", m.address(), m.size(), m.lea().is_some()]));
    }
    fn seed_registers(&mut self, segment: bool) -> Result<(), String> {
        self.ctx
            .symbolize_register_without_callbacks(&self.base, "base".into())?;
        self.ctx
            .symbolize_register_without_callbacks(&self.index, "index".into())?;
        if segment {
            self.ctx
                .symbolize_register_without_callbacks(&self.segment, "segment".into())?;
        }
        Ok(())
    }
    fn scalar(&mut self, kind: usize, aware: bool, flags: usize) -> Result<(), String> {
        if flags & 1 != 0 {
            self.seed_registers(false)?;
        }
        let mut r = self.base.clone();
        let mut i = Immediate::new(3, r.get_size())?;
        if kind == 2 || kind == 4 {
            for p in [r.properties_mut(), i.properties_mut()] {
                p.set_shift_type(7)?;
                p.set_shift_register(self.index.get_id().0);
            }
        }
        if kind == 3 {
            r.properties_mut().set_extend_type(5)?;
            let bits = r.get_bit_size();
            r.properties_mut().set_extended_size(bits)?;
        }
        let result = if kind == 5 {
            let alias = self.ctx.register(if self.arch == Architecture::Arm32 {
                "r1"
            } else {
                "w0"
            })?;
            self.reg(&alias, aware, flags & 2 != 0)
        } else if kind == 0 || kind == 4 {
            self.imm(&i, aware, flags & 2 != 0)
        } else {
            self.reg(&r, aware, flags & 2 != 0)
        };
        self.record("result", result)?;
        self.snapshot(true)
    }
    fn memory(&mut self, size: usize, mode: usize, flags: usize) -> Result<(), String> {
        self.ctx.set_mode(Mode::AlignedMemory, mode == 1);
        self.ctx.set_mode(Mode::MemoryArray, mode == 2 || mode == 3);
        self.ctx.set_mode(Mode::SymbolizeLoad, mode == 3);
        self.ctx.set_mode(Mode::AstOptimizations, mode == 4);
        let mut m = MemoryAccess::new(0x100, SIZES[size])?;
        *m.base_mut() = self.base.clone();
        *m.index_mut() = self.index.clone();
        *m.scale_mut() = Immediate::new(2, self.base.get_size())?;
        *m.displacement_mut() = Immediate::new(8, self.base.get_size())?;
        if flags & 1 != 0 {
            self.seed_registers(false)?;
            self.ctx
                .symbolize_memory_without_callbacks(&m, "memory".into())?;
        }
        let result = self.mem(&mut m, flags & 4 != 0, flags & 2 != 0);
        self.record("result", result)?;
        self.operand(&m);
        self.snapshot(true)
    }
    fn implicit(&mut self, topology: usize, symbolic: bool, wrapped: bool) -> Result<(), String> {
        if symbolic {
            self.seed_registers(true)?;
        }
        let mut m = MemoryAccess::new(0x100, 4)?;
        if topology != 1 && topology != 5 {
            *m.base_mut() = self.base.clone();
        }
        if topology != 0 && topology != 5 {
            *m.index_mut() = self.index.clone();
        }
        if topology == 3 {
            *m.segment_mut() = self.segment.clone();
        }
        if topology == 4 {
            *m.index_mut() = self.base.clone();
        }
        if topology == 6 {
            let mut r = self.index.clone();
            r.properties_mut().set_shift_type(7)?;
            r.properties_mut()
                .set_shift_register(self.segment.get_id().0);
            *m.index_mut() = r;
        }
        if topology == 7 {
            let pc = self.ctx.register("pc")?;
            self.ctx.write_register(&pc, &0x300u32.into(), false)?;
            *m.base_mut() = pc;
            m.set_pc_relative(0x1234);
        }
        let trace = self.trace.clone();
        self.ctx.on_register_read(CallbackId(0), move |_, r| {
            trace.row(json!(["reg-hook", r.get_name()]));
            Ok(())
        });
        let result = self.mem(&mut m, true, wrapped);
        self.record("result", result)?;
        self.snapshot(true)
    }
}
