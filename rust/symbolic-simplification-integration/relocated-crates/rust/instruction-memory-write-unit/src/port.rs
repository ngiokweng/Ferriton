//! Differential memory-creation observations from the binding-free ARM cores.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{
    AstContext, ContextHandle, ExpressionHandle, Instruction, MemoryAccess, NodeHandle, NodeType,
    OperandWrapper, VariableHandle, print_node,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

const INVALID: &str = "\"invalid request\"";
const SIZES: [u32; 8] = [1, 2, 4, 8, 10, 16, 32, 64];

struct NativeJson;
impl serde_json::ser::Formatter for NativeJson {
    fn write_char_escape<W: std::io::Write + ?Sized>(
        &mut self,
        writer: &mut W,
        escape: serde_json::ser::CharEscape,
    ) -> std::io::Result<()> {
        use serde_json::ser::CharEscape;
        // The frozen C++ transport spells every control byte with a Unicode escape.
        match escape {
            CharEscape::LineFeed => writer.write_all(b"\\u000a"),
            CharEscape::CarriageReturn => writer.write_all(b"\\u000d"),
            CharEscape::Tab => writer.write_all(b"\\u0009"),
            CharEscape::Backspace => writer.write_all(b"\\u0008"),
            CharEscape::FormFeed => writer.write_all(b"\\u000c"),
            other => serde_json::ser::CompactFormatter.write_char_escape(writer, other),
        }
    }
}

fn native_json(value: &Value) -> Result<String, String> {
    let mut bytes = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, NativeJson);
    serde::Serialize::serialize(value, &mut serializer).map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

fn number(value: BigUint) -> Result<Value, String> {
    serde_json::from_str(&value.to_string()).map_err(|error| error.to_string())
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<Value>>>);
impl Trace {
    fn row(&self, value: Value) {
        self.0.borrow_mut().push(value);
    }
    fn expression(
        &self,
        ast: &ContextHandle,
        label: &str,
        expression: &ExpressionHandle,
    ) -> Result<(), String> {
        let node = expression.root()?;
        self.row(json!([
            label,
            expression.id(),
            expression.kind(),
            expression.origin_memory().address(),
            expression.origin_memory().size(),
            expression.comment(),
            expression.address(),
            expression.disassembly(),
            number(node.evaluate())?,
            node.bitvector_size(),
            node.is_symbolized(),
            expression.is_tainted()
        ]));
        for representation in 0..3 {
            ast.borrow_mut().set_representation(representation)?;
            self.row(json!([
                "print",
                label,
                expression.id(),
                representation,
                print_node(&node)?
            ]));
        }
        ast.borrow_mut().set_representation(0)?;
        Ok(())
    }
}

struct Fixture {
    ctx: ArmContext,
    arch: Architecture,
    inst: InstructionHandle,
    trace: Trace,
    mem: MemoryAccess,
    input: Option<NodeHandle>,
    variable: Option<VariableHandle>,
    address_variable: Option<VariableHandle>,
    retained: Rc<RefCell<Vec<ExpressionHandle>>>,
    result: Option<ExpressionHandle>,
}

impl Fixture {
    fn new(arch: Architecture) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let mut inst = Instruction::default();
        inst.set_address(0x400);
        inst.set_disassembly("fixture memory write".into());
        Ok(Self {
            ctx,
            arch,
            inst: Rc::new(RefCell::new(inst)),
            trace: Trace::default(),
            mem: MemoryAccess::new(0x1000, 4)?,
            input: None,
            variable: None,
            address_variable: None,
            retained: Rc::default(),
            result: None,
        })
    }
    fn register(&self, arm: &str, a64: &str) -> Result<Register, String> {
        self.ctx.register(if self.arch == Architecture::Arm32 {
            arm
        } else {
            a64
        })
    }
    fn modes(&mut self, config: usize) {
        for (mode, enabled) in [
            (Mode::AlignedMemory, matches!(config, 1 | 5 | 8 | 9)),
            (Mode::MemoryArray, matches!(config, 2 | 3 | 6 | 9)),
            (Mode::SymbolizeStore, matches!(config, 3 | 6 | 9)),
            (Mode::AstOptimizations, config >= 4),
            (Mode::OnlyOnSymbolized, matches!(config, 7 | 8)),
        ] {
            self.ctx.set_mode(mode, enabled);
        }
    }
    fn variable(
        &mut self,
        width: u32,
        alias: &str,
        value: BigUint,
    ) -> Result<(VariableHandle, NodeHandle), String> {
        let variable = self.ctx.symbolic_registry_mut()?.new_variable(
            VariableKind::Undefined,
            0,
            width,
            alias.into(),
        )?;
        let ast = self.ctx.ast_context();
        let node = AstContext::variable(&ast, variable.clone())?;
        AstContext::update_variable(&ast, variable.borrow().get_name(), value)?;
        Ok((variable, node))
    }
    fn setup(&mut self, size: u32, source: usize, lea: bool) -> Result<(), String> {
        let ast = self.ctx.ast_context();
        self.mem = MemoryAccess::new(0x1000, size)?;
        self.ctx.write_memory(&self.mem, &0x11u32.into(), false)?;
        let base = self.register("r1", "x1")?;
        let index = self.register("r2", "x2")?;
        self.ctx.write_register(&base, &0x1000u32.into(), false)?;
        self.ctx.write_register(&index, &4u32.into(), false)?;
        if lea {
            *self.mem.base_mut() = base.clone();
            *self.mem.index_mut() = index;
            let (variable, node) =
                self.variable(base.get_bit_size(), "address", 0x1000u32.into())?;
            self.mem.set_lea(Some(&node));
            self.address_variable = Some(variable);
        }
        let width =
            size * 8 - u32::from(source == 3) + if source >= 4 && size < 64 { 8 } else { 0 };
        let mut value = BigUint::from(0u32);
        for n in 0..size {
            value |= BigUint::from((n * 37 + 0x5a) & 255) << (n * 8);
        }
        value &= (BigUint::from(1u32) << width) - 1u32;
        if source == 5 && size < 64 {
            value |= BigUint::from(1u32) << (size * 8);
        }
        let input = if source == 1 {
            let (variable, node) = self.variable(width, "source", value)?;
            self.variable = Some(variable);
            node
        } else if source == 2 && size > 1 {
            AstContext::zx(
                &ast,
                width - 8,
                &AstContext::bitvector(&ast, 0x5au32.into(), 8)?,
            )?
        } else {
            AstContext::bitvector(&ast, value, width)?
        };
        self.trace.row(json!([
            "request",
            self.mem.address(),
            size,
            number(input.evaluate())?,
            input.bitvector_size(),
            input.is_symbolized(),
            lea
        ]));
        self.input = Some(input);
        Ok(())
    }
    fn input(&self) -> Result<NodeHandle, String> {
        self.input
            .clone()
            .ok_or_else(|| "missing fixture input".into())
    }
    fn record(&mut self, result: Result<ExpressionHandle, String>) -> Result<(), String> {
        match result {
            Ok(expression) => {
                self.trace
                    .expression(&self.ctx.ast_context(), "result", &expression)?;
                self.trace.row(json!([
                    "returned-input",
                    expression.root()?.ptr_eq(&self.input()?)
                ]));
                self.result = Some(expression);
            }
            Err(error) => self.trace.row(json!(["error", error])),
        }
        Ok(())
    }
    fn create(&mut self, comment: &str) -> Result<(), String> {
        let result = self.ctx.create_memory_expression(
            &self.inst,
            &self.input()?,
            &self.mem,
            comment.into(),
        );
        self.record(result)
    }
    fn state(&mut self) -> Result<(), String> {
        {
            let inst = self.inst.borrow();
            self.trace.row(json!([
                "state",
                inst.loads().len(),
                inst.reads().len(),
                inst.immediates().len(),
                inst.stores().len(),
                inst.writes().len(),
                inst.expressions().len()
            ]));
            for expression in inst.expressions() {
                self.trace
                    .expression(&self.ctx.ast_context(), "attached", expression)?;
            }
            for group in inst.reads().groups() {
                for entry in group.members() {
                    let node = entry.node().ok_or("missing read node")?;
                    self.trace.row(json!([
                        "read",
                        entry.value().get_name(),
                        number(node.evaluate())?,
                        node.bitvector_size()
                    ]));
                }
            }
            for group in inst.stores().groups() {
                let mut entries: Vec<_> = group.members().collect();
                let input = self.input()?;
                // ADR-029's frozen transport orders only equivalent keys by old/current identity.
                entries.sort_by_key(|entry| entry.node().is_some_and(|node| node.ptr_eq(&input)));
                for entry in entries {
                    let node = entry.node().ok_or("missing store node")?;
                    let memory = entry.value();
                    let same_lea = match (memory.lea(), self.mem.lea()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => a.ptr_eq(&b),
                        _ => false,
                    };
                    self.trace.row(json!([
                        "store",
                        memory.address(),
                        memory.size(),
                        same_lea,
                        node.ptr_eq(&input),
                        number(node.evaluate())?,
                        node.bitvector_size()
                    ]));
                }
            }
            for group in inst.writes().groups() {
                for entry in group.members() {
                    let node = entry.node().ok_or("missing written node")?;
                    self.trace.row(json!([
                        "written",
                        entry.value().get_name(),
                        node.ptr_eq(&self.input()?),
                        number(node.evaluate())?
                    ]));
                }
            }
        }
        match self.ctx.read_memory(&self.mem, false) {
            Ok(value) => self.trace.row(json!(["physical", number(value)?])),
            Err(error) => self.trace.row(json!(["physical-error", error])),
        }
        for offset in 0..self.mem.size() {
            let owner = self
                .ctx
                .symbolic_registry()?
                .symbolic_memory_byte(self.mem.address().wrapping_add(u64::from(offset)));
            let Some(owner) = owner else {
                self.trace.row(json!(["cell", offset, -1]));
                continue;
            };
            let root = owner.root()?;
            let array = root.node_type() == NodeType::Store;
            let children = root.children();
            let byte = if array {
                children
                    .get(2)
                    .and_then(Option::as_ref)
                    .ok_or("missing store byte")?
            } else {
                &root
            };
            let origin = owner.origin_memory();
            self.trace.row(json!([
                "cell",
                offset,
                owner.id(),
                array,
                number(byte.evaluate())?,
                byte.bitvector_size(),
                origin.address(),
                origin.size(),
                owner.comment()
            ]));
            if array {
                let index = children
                    .get(1)
                    .and_then(Option::as_ref)
                    .ok_or("missing store index")?;
                self.trace.row(json!([
                    "store-index",
                    offset,
                    number(index.evaluate())?,
                    index.bitvector_size(),
                    index.is_symbolized()
                ]));
            }
        }
        let live = self.ctx.symbolic_expressions()?;
        let mut ids: Vec<_> = live.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            self.trace.row(json!(["live", id]));
        }
        let zero = AstContext::bitvector(&self.ctx.ast_context(), 0u32.into(), 8)?;
        let next = self
            .ctx
            .new_expression_without_callbacks(&zero, "probe".into())?;
        self.trace.row(json!(["next-id", next.id()]));
        Ok(())
    }
    fn memory_case(&mut self, kind: usize, config: usize, source: usize) -> Result<(), String> {
        self.modes(config);
        self.setup(SIZES[kind], source, true)?;
        self.create("memory comment")?;
        self.state()?;
        let node = self.ctx.memory_ast(&mut self.mem)?;
        self.trace.row(json!([
            "readback",
            node.ptr_eq(&self.input()?),
            number(node.evaluate())?,
            node.bitvector_size(),
            node.is_symbolized()
        ]));
        Ok(())
    }
    fn callback_case(&mut self, action: usize, config: usize, lea: bool) -> Result<(), String> {
        self.modes([0, 1, 3][config]);
        self.setup(4, 1, lea)?;
        let trace = self.trace.clone();
        let inst = self.inst.clone();
        let variable = self.variable.clone().ok_or("missing source variable")?;
        self.ctx.on_register_read(CallbackId(0), move |owner, reg| {
            {
                let inst = inst.borrow();
                trace.row(json!([
                    "get-hook",
                    reg.get_name(),
                    inst.reads().len(),
                    inst.stores().len(),
                    inst.expressions().len()
                ]));
            }
            if action == 9 {
                return Err("implicit register read failure".into());
            }
            if action == 12 {
                owner
                    .symbolic_registry_mut()?
                    .set_concrete_variable_value(&variable, 1u32.into())?;
            }
            Ok(())
        });
        let trace = self.trace.clone();
        let inst = self.inst.clone();
        let retained = self.retained.clone();
        let variable = self.variable.clone().ok_or("missing source variable")?;
        let address_variable = self.address_variable.clone();
        let ast = self.ctx.ast_context();
        self.ctx
            .on_memory_write(CallbackId(0), move |owner, memory, value| {
                {
                    let inst = inst.borrow();
                    trace.row(json!([
                        "set-hook",
                        memory.address(),
                        memory.size(),
                        number(value.clone())?,
                        number(owner.read_memory(memory, false)?)?,
                        owner.symbolic_registry()?.symbolic_memory().len(),
                        inst.reads().len(),
                        inst.stores().len(),
                        inst.expressions().len()
                    ]));
                }
                match action {
                    1 => return Err("memory write failure".into()),
                    2 => owner
                        .symbolic_registry_mut()?
                        .set_concrete_variable_value(&variable, 1u32.into())?,
                    3 | 4 => {
                        let node = AstContext::bitvector(&ast, 7u32.into(), 8)?;
                        if action == 3 {
                            retained.borrow_mut().push(
                                owner.symbolic_registry_mut()?.new_expression(
                                    Some(&node),
                                    2,
                                    "callback".into(),
                                )?,
                            );
                        } else {
                            owner.create_volatile_expression(
                                &inst,
                                Some(&node),
                                "nested".into(),
                            )?;
                        }
                    }
                    5 => owner.concretize_memory(memory)?,
                    6 => {
                        inst.borrow_mut().set_address(0x600);
                        inst.borrow_mut()
                            .set_disassembly("callback metadata".into());
                    }
                    7 => {
                        if let Some(entry) = owner
                            .symbolic_registry()?
                            .symbolic_memory_byte(memory.address())
                        {
                            owner.remove_symbolic_expression(&entry)?;
                        }
                    }
                    8 => owner.write_memory(memory, &0x22u32.into(), false)?,
                    10 => {
                        if let Some(variable) = &address_variable {
                            owner
                                .symbolic_registry_mut()?
                                .set_concrete_variable_value(variable, 0x2000u32.into())?;
                        }
                    }
                    11 => {
                        owner
                            .symbolic_registry()?
                            .symbolic_memory_byte(memory.address())
                            .ok_or("missing owner")?
                            .set_tainted(true);
                        inst.borrow_mut().set_taint(true);
                    }
                    _ => {}
                }
                Ok(())
            });
        self.create("outer")?;
        self.state()?;
        if action == 1 {
            match self.ctx.write_memory(&self.mem, &3u32.into(), true) {
                Ok(()) => self.trace.row(json!([
                    "set-probe",
                    number(self.ctx.read_memory(&self.mem, false)?)?
                ])),
                Err(error) => self.trace.row(json!(["set-probe-error", error])),
            }
        }
        if action == 9 {
            match self.ctx.read_register(&self.register("r1", "x1")?, true) {
                Ok(value) => self.trace.row(json!(["get-probe", number(value)?])),
                Err(error) => self.trace.row(json!(["get-probe-error", error])),
            }
        }
        self.trace.row(json!([
            "lea",
            self.mem.address(),
            number(
                self.mem
                    .lea()
                    .map_or_else(|| 0u32.into(), |node| node.evaluate())
            )?,
            self.inst.borrow().is_tainted()
        ]));
        Ok(())
    }
    fn wrapper_case(&mut self, tag: usize, config: usize, symbolic: usize) -> Result<(), String> {
        self.modes(config);
        self.setup(4, symbolic, true)?;
        let register = self.register("r0", "w0")?;
        let destination = match tag {
            0 => OperandWrapper::from_memory(&self.mem),
            1 => OperandWrapper::from_register(&register),
            2 => OperandWrapper::from_immediate(&Immediate::new(7, 4)?),
            _ => OperandWrapper::from_register(&Register::default()),
        };
        let result =
            self.ctx
                .create_expression(&self.inst, &self.input()?, &destination, "wrapper".into());
        self.record(result)?;
        self.state()?;
        if tag == 1 {
            let parent = self.ctx.register_by_id(register.get_parent())?;
            self.trace.row(json!([
                "register-physical",
                number(self.ctx.read_register(&parent, false)?)?
            ]));
        }
        Ok(())
    }
    fn failure_case(&mut self, kind: usize, config: usize) -> Result<(), String> {
        self.modes(config);
        self.setup(4, 0, true)?;
        let ast = self.ctx.ast_context();
        let result = match kind {
            0 | 1 => {
                let mut empty = ArmContext::new();
                if kind == 0 {
                    empty.create_memory_expression(
                        &self.inst,
                        &self.input()?,
                        &self.mem,
                        String::new(),
                    )
                } else {
                    empty.create_expression(
                        &self.inst,
                        &self.input()?,
                        &OperandWrapper::from_memory(&self.mem),
                        String::new(),
                    )
                }
            }
            2 => self.ctx.create_memory_expression(
                &self.inst,
                &AstContext::bitvector(&ast, 7u32.into(), 8)?,
                &self.mem,
                "short".into(),
            ),
            3 | 4 => {
                let destination = if kind == 3 {
                    OperandWrapper::from_immediate(&Immediate::new(7, 4)?)
                } else {
                    OperandWrapper::from_register(&Register::default())
                };
                self.ctx
                    .create_expression(&self.inst, &self.input()?, &destination, String::new())
            }
            _ => {
                match kind {
                    5 => {
                        self.mem = MemoryAccess::default();
                        self.input = Some(AstContext::bitvector(&ast, 0u32.into(), 8)?);
                    }
                    6 => {
                        self.mem.range_mut().set_bits(23, 0)?;
                        self.input = Some(AstContext::bitvector(&ast, 0x765432u32.into(), 24)?);
                    }
                    7 => {
                        self.mem.range_mut().set_bits(23, 3)?;
                        self.input = Some(AstContext::bitvector(&ast, 0x7654u32.into(), 16)?);
                    }
                    8 => {
                        self.ctx.set_mode(Mode::MemoryArray, true);
                        self.mem
                            .set_lea(Some(&AstContext::bitvector(&ast, 0x1000u32.into(), 8)?));
                    }
                    9 => self.ctx.set_mode(Mode::MemoryArray, true),
                    10 => self.mem.set_address(u64::MAX - 1),
                    11 => {
                        let segment = self.register("r3", "x3")?;
                        self.ctx.write_register(&segment, &8u32.into(), false)?;
                        *self.mem.segment_mut() = segment;
                    }
                    _ => {}
                }
                let input = self.input()?;
                self.trace.row(json!([
                    "custom-memory",
                    self.mem.address(),
                    self.mem.size(),
                    self.mem.bit_size(),
                    number(input.evaluate())?,
                    input.bitvector_size()
                ]));
                self.ctx
                    .create_memory_expression(&self.inst, &input, &self.mem, "custom".into())
            }
        };
        self.record(result)?;
        self.state()
    }
    fn sequence_case(&mut self, kind: usize, config: usize, symbolic: usize) -> Result<(), String> {
        self.modes([0, 1, 3][config]);
        self.setup(4, symbolic, false)?;
        self.create("first")?;
        self.trace.row(json!([
            "first-physical",
            number(self.ctx.read_memory(&self.mem, false)?)?
        ]));
        let size = [1, 2, 4, 8][kind];
        self.mem = MemoryAccess::new(if kind & 1 != 0 { 0x1001 } else { 0x1000 }, size)?;
        self.input = Some(AstContext::bitvector(
            &self.ctx.ast_context(),
            0xa5u32.into(),
            size * 8,
        )?);
        self.inst.borrow_mut().set_address(0x500);
        self.inst
            .borrow_mut()
            .set_disassembly("overlapping store".into());
        self.create("second")?;
        self.state()?;
        for offset in 0..10 {
            let owner = self
                .ctx
                .symbolic_registry()?
                .symbolic_memory_byte(0x1000 + offset);
            self.trace.row(json!([
                "area",
                offset,
                self.ctx.read_byte(0x1000 + offset, false)?,
                owner.as_ref().map_or(-1, |e| e.id() as i64)
            ]));
        }
        let window = self.ctx.memory_ast(&mut MemoryAccess::new(0x1000, 4)?)?;
        self.trace.row(json!([
            "window",
            number(window.evaluate())?,
            window.bitvector_size(),
            window.is_symbolized()
        ]));
        Ok(())
    }
    fn run(&mut self, request: Request) -> Result<(), String> {
        match request.family.as_str() {
            "memory" => self.memory_case(request.a, request.b, request.c),
            "callback" => self.callback_case(request.a, request.b, request.c != 0),
            "wrapper" => self.wrapper_case(request.a, request.b, request.c),
            "failure" => self.failure_case(request.a, request.b),
            _ => self.sequence_case(request.a, request.b, request.c),
        }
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
        "memory" => (8, 10, 6),
        "callback" => (13, 3, 2),
        "wrapper" => (4, 4, 2),
        "failure" => (12, 2, 1),
        "sequence" => (4, 3, 2),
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

/// Return ordered core observations for the bounded `request`, or invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture::new(request.arch)?;
    if let Err(error) = fixture.run(request) {
        return native_json(&json!([["fixture-error", error]]));
    }
    native_json(&Value::Array(fixture.trace.0.borrow().clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_rejects_nonintegers_and_preserves_last_duplicate_key() -> Result<(), String> {
        assert!(parse(r#"{"arch":"arm32","family":"memory","a":99,"a":0,"b":0,"c":-0}"#).is_some());
        for value in ["0.0", "true", "null", "-1", "100000000000000000000000000"] {
            assert_eq!(
                scenario(format!(
                    r#"{{"arch":"arm32","family":"memory","a":{value},"b":0,"c":0}}"#
                ))?,
                INVALID
            );
        }
        Ok(())
    }

    #[test]
    fn failed_write_retains_effects_and_sticky_suppression() -> Result<(), String> {
        let text = scenario(r#"{"arch":"aarch64","family":"callback","a":1,"b":0,"c":1}"#.into())?;
        let rows: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let rows = rows.as_array().ok_or("missing rows")?;
        for row in [
            json!(["error", "memory write failure"]),
            json!(["state", 0, 2, 0, 1, 0, 0]),
            json!(["physical", 17]),
            json!(["set-probe", 3]),
        ] {
            assert!(rows.contains(&row));
        }
        Ok(())
    }
}
