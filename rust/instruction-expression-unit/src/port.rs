//! Differential observations of instruction-associated expressions in the binding-free cores.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Register, RegisterId};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{
    AstContext, ContextHandle, ExpressionHandle, Instruction, NodeHandle, VariableHandle,
    print_node,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde_json::{Value, json, value::RawValue};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

const INVALID: &str = "\"invalid request\"";
const SEED: u64 = 0x1122334455667788;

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
            expression.origin_register().get_name(),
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
    retained: Rc<RefCell<Vec<ExpressionHandle>>>,
    input: Option<NodeHandle>,
    result: Option<ExpressionHandle>,
    source_variable: Option<VariableHandle>,
}

impl Fixture {
    fn new(arch: Architecture) -> Self {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let mut inst = Instruction::default();
        inst.set_address(0x400);
        inst.set_disassembly("fixture write".into());
        Self {
            ctx,
            arch,
            inst: Rc::new(RefCell::new(inst)),
            trace: Trace::default(),
            retained: Rc::default(),
            input: None,
            result: None,
            source_variable: None,
        }
    }
    fn base(&self) -> Result<Register, String> {
        self.ctx.register(if self.arch == Architecture::Arm32 {
            "r0"
        } else {
            "x0"
        })
    }
    fn parent(&self, register: &Register) -> Result<Register, String> {
        self.ctx.register_by_id(register.get_parent())
    }
    fn small(&self) -> Result<Register, String> {
        if self.arch == Architecture::Aarch64 {
            return self.ctx.register("h0");
        }
        let parent = self.base()?;
        Register::new(
            parent.get_id(),
            "low-byte".into(),
            parent.get_parent(),
            7,
            0,
            true,
        )
    }
    fn target(&self, kind: usize) -> Result<Register, String> {
        if kind == 11 {
            return Ok(Register::default());
        }
        if self.arch == Architecture::Aarch64 {
            return self.ctx.register(
                [
                    "x0", "w0", "q0", "d0", "s0", "h0", "b0", "v0", "xzr", "wzr", "c",
                ][kind],
            );
        }
        if kind < 8 {
            return self
                .ctx
                .register(["r0", "r1", "sp", "pc", "c", "n", "z", "apsr"][kind]);
        }
        let parent = self.base()?;
        Register::new(
            parent.get_id(),
            ["low-byte", "high-byte", "low-word"][kind - 8].into(),
            parent.get_parent(),
            if kind == 8 { 7 } else { 15 },
            if kind == 9 { 8 } else { 0 },
            true,
        )
    }
    fn seed(&mut self, register: &Register, symbolic: bool) -> Result<(), String> {
        if register.get_id() == RegisterId::INVALID {
            return Ok(());
        }
        let parent = self.parent(register)?;
        self.ctx.write_register(
            &parent,
            &(BigUint::from(SEED) & parent.get_max_value()),
            false,
        )?;
        if symbolic && parent.is_mutable() {
            self.ctx
                .symbolize_register_without_callbacks(&parent, "old-parent".into())?;
        }
        Ok(())
    }
    fn source(&mut self, width: u32, symbolic: bool) -> Result<NodeHandle, String> {
        let ast = self.ctx.ast_context();
        let value = BigUint::from(0x5au32) & ((BigUint::from(1u32) << width) - 1u32);
        if !symbolic {
            return AstContext::bitvector(&ast, value, width);
        }
        let variable = self.ctx.symbolic_registry_mut()?.new_variable(
            VariableKind::Undefined,
            0,
            width,
            "source".into(),
        )?;
        let node = AstContext::variable(&ast, variable.clone())?;
        AstContext::update_variable(&ast, variable.borrow().get_name(), value)?;
        self.source_variable = Some(variable);
        Ok(node)
    }
    fn input(&self) -> Result<NodeHandle, String> {
        self.input
            .clone()
            .ok_or_else(|| "fixture input is missing".into())
    }
    fn record(&mut self, result: Result<ExpressionHandle, String>) -> Result<(), String> {
        match result {
            Ok(expression) => {
                self.trace
                    .expression(&self.ctx.ast_context(), "result", &expression)?;
                self.trace.row(json!([
                    "returned-input",
                    self.input.as_ref().is_some_and(|input| expression
                        .root()
                        .is_ok_and(|root| root.ptr_eq(input)))
                ]));
                self.result = Some(expression);
            }
            Err(error) => self.trace.row(json!(["error", error])),
        }
        Ok(())
    }
    fn create_register(&mut self, register: &Register, comment: &str) -> Result<(), String> {
        let result = self.ctx.create_register_expression(
            &self.inst,
            &self.input()?,
            register,
            comment.into(),
        );
        self.record(result)
    }
    fn create_volatile(&mut self, node: Option<&NodeHandle>, comment: &str) -> Result<(), String> {
        let result = self
            .ctx
            .create_volatile_expression(&self.inst, node, comment.into());
        self.record(result)
    }
    fn state(&mut self, register: &Register) -> Result<(), String> {
        {
            let instruction = self.inst.borrow();
            self.trace.row(json!([
                "state",
                instruction.loads().len(),
                instruction.reads().len(),
                instruction.immediates().len(),
                instruction.stores().len(),
                instruction.writes().len(),
                instruction.expressions().len()
            ]));
            for expression in instruction.expressions() {
                self.trace
                    .expression(&self.ctx.ast_context(), "attached", expression)?;
            }
            for group in instruction.writes().groups() {
                for entry in group.members() {
                    let node = entry.node().ok_or("missing written node")?;
                    let operand = entry.value();
                    self.trace.row(json!([
                        "written",
                        operand.get_name(),
                        operand.properties().get_shift_type(),
                        operand.properties().get_shift_immediate(),
                        number(node.evaluate())?,
                        node.bitvector_size(),
                        self.input.as_ref().is_some_and(|input| node.ptr_eq(input))
                    ]));
                }
            }
        }
        if register.get_id() != RegisterId::INVALID {
            let observation = (|| -> Result<(), String> {
                let owner = self.ctx.symbolic_register(register)?;
                self.trace.row(json!([
                    "owner",
                    owner.as_ref().map_or(-1, |owner| owner.id() as i64),
                    owner
                        .as_ref()
                        .zip(self.result.as_ref())
                        .is_some_and(|(a, b)| a.ptr_eq(b))
                ]));
                if let Some(owner) = owner {
                    self.trace
                        .expression(&self.ctx.ast_context(), "owned", &owner)?;
                }
                let parent = self.parent(register)?;
                self.trace.row(json!([
                    "physical",
                    number(self.ctx.read_register(&parent, false)?)?
                ]));
                Ok(())
            })();
            if let Err(error) = observation {
                self.trace.row(json!(["owner-error", error]));
            }
        }
        let live = self.ctx.symbolic_expressions()?;
        let mut ids: Vec<_> = live.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            self.trace.row(json!(["live", id]));
        }
        let node = AstContext::bitvector(&self.ctx.ast_context(), 0u32.into(), 8)?;
        let probe = self
            .ctx
            .new_expression_without_callbacks(&node, "probe".into())?;
        self.trace.row(json!(["next-id", probe.id()]));
        Ok(())
    }
    fn prepopulate(&mut self, previous_address: bool) -> Result<(), String> {
        if previous_address {
            self.inst.borrow_mut().set_address(0x300);
        }
        let node = AstContext::bitvector(&self.ctx.ast_context(), 9u32.into(), 8)?;
        self.ctx
            .create_volatile_expression(&self.inst, Some(&node), "previous".into())?;
        self.inst.borrow_mut().set_address(0x400);
        Ok(())
    }
    fn register_case(&mut self, kind: usize, node_kind: usize, flags: usize) -> Result<(), String> {
        let mut reg = self.target(kind)?;
        self.seed(&reg, flags & 2 != 0)?;
        self.ctx.set_mode(Mode::AstOptimizations, flags & 1 != 0);
        if flags & 2 != 0 {
            reg.properties_mut().set_shift_type(2)?;
            reg.properties_mut().set_shift_immediate(3);
        }
        let bits = if kind == 11 { 32 } else { reg.get_bit_size() };
        let parent_bits = if kind == 11 {
            32
        } else {
            self.parent(&reg)?.get_bit_size()
        };
        let width = match node_kind {
            2 => {
                if bits == 1 {
                    2
                } else {
                    bits - 1
                }
            }
            3 => parent_bits + 1,
            _ => bits,
        };
        self.input = Some(self.source(width, node_kind == 1)?);
        self.trace.row(json!([
            "destination",
            reg.get_name(),
            bits,
            parent_bits,
            reg.is_mutable()
        ]));
        self.create_register(&reg, "register comment")?;
        self.state(&reg)
    }
    fn volatile_case(
        &mut self,
        kind: usize,
        optimize: bool,
        prepopulate: bool,
    ) -> Result<(), String> {
        let ast = self.ctx.ast_context();
        if prepopulate {
            self.prepopulate(true)?;
        }
        self.ctx.set_mode(Mode::AstOptimizations, optimize);
        let mut node = self.source(if kind == 6 { 512 } else { 8 }, kind == 1)?;
        node = match kind {
            2 => AstContext::zx(&ast, 8, &node)?,
            3 => AstContext::sx(&ast, 8, &AstContext::bitvector(&ast, 0x80u32.into(), 8)?)?,
            4 => AstContext::zx(
                &ast,
                8,
                &AstContext::sx(&ast, 8, &AstContext::bitvector(&ast, 0x80u32.into(), 8)?)?,
            )?,
            5 => AstContext::zx(&ast, 8, &self.source(8, true)?)?,
            7 => {
                let owner = self
                    .ctx
                    .new_expression_without_callbacks(&node, "outside".into())?;
                self.retained.borrow_mut().push(owner.clone());
                AstContext::zx(&ast, 8, &AstContext::reference(&ast, owner)?)?
            }
            _ => node,
        };
        self.input = Some(node.clone());
        self.create_volatile(Some(&node), "unicode é\0tail")?;
        self.state(&Register::default())
    }
    fn callback_case(
        &mut self,
        action: usize,
        destination: usize,
        prepopulate: bool,
    ) -> Result<(), String> {
        let ast = self.ctx.ast_context();
        let reg = match destination {
            0 => self.base()?,
            1 => self.small()?,
            _ => self.ctx.register(if self.arch == Architecture::Aarch64 {
                "xzr"
            } else {
                "c"
            })?,
        };
        self.seed(&reg, false)?;
        if prepopulate {
            self.prepopulate(false)?;
        }
        self.input = Some(self.source(reg.get_bit_size(), action == 8)?);
        let trace = self.trace.clone();
        self.ctx.on_register_read(CallbackId(0), move |_, r| {
            trace.row(json!(["get-hook", r.get_name()]));
            if action == 6 {
                Err("parent read failure".into())
            } else {
                Ok(())
            }
        });
        let trace = self.trace.clone();
        let inst = self.inst.clone();
        let retained = self.retained.clone();
        let variable = self.source_variable.clone();
        self.ctx
            .on_register_write(CallbackId(0), move |owner, r, value| {
                let installed = owner.symbolic_register(r)?;
                let (writes, expressions) = {
                    let inst = inst.borrow();
                    (inst.writes().len(), inst.expressions().len())
                };
                trace.row(json!([
                    "set-hook",
                    r.get_name(),
                    number(value.clone())?,
                    installed.as_ref().map_or(-1, |e| e.id() as i64),
                    number(owner.read_register(r, false)?)?,
                    writes,
                    expressions
                ]));
                if action == 1 {
                    return Err("register write failure".into());
                }
                if action == 2 || action == 7 {
                    let e = owner.symbolic_registry_mut()?.new_expression(
                        Some(&AstContext::bitvector(&ast, 7u32.into(), 8)?),
                        2,
                        "callback".into(),
                    )?;
                    retained.borrow_mut().push(e);
                }
                if action == 3 {
                    owner.create_volatile_expression(
                        &inst,
                        Some(&AstContext::bitvector(&ast, 7u32.into(), 8)?),
                        "nested".into(),
                    )?;
                }
                if action == 4 {
                    owner.write_register(r, &0u32.into(), false)?;
                }
                if action == 5 {
                    let _dead = owner.symbolic_registry_mut()?.new_expression(
                        Some(&AstContext::bitvector(&ast, 7u32.into(), 8)?),
                        2,
                        "expired".into(),
                    )?;
                }
                if action == 7 {
                    return Err("write failure after allocation".into());
                }
                if action == 8 {
                    let variable = variable
                        .as_ref()
                        .ok_or("missing callback source variable")?;
                    AstContext::update_variable(&ast, variable.borrow().get_name(), 1u32.into())?;
                }
                if action == 9 {
                    // The source symbolizer dispatches GET once; its raw SET is already suppressed.
                    owner.read_register(r, true)?;
                    owner.symbolize_register_without_callbacks(r, "replacement".into())?;
                }
                if action == 10 {
                    owner.remove_symbolic_expression(
                        installed.as_ref().ok_or("missing installed owner")?,
                    )?;
                    if !prepopulate {
                        let e = owner.symbolic_registry_mut()?.new_expression(
                            Some(&AstContext::bitvector(&ast, 7u32.into(), 8)?),
                            2,
                            "survivor".into(),
                        )?;
                        retained.borrow_mut().push(e);
                    }
                }
                Ok(())
            });
        self.create_register(&reg, "outer")?;
        self.state(&reg)?;
        let parent = self.parent(&reg)?;
        match self.ctx.read_register(&parent, true) {
            Ok(value) => self.trace.row(json!(["get-probe", number(value)?])),
            Err(error) => self.trace.row(json!(["get-probe-error", error])),
        }
        if action == 1 || action == 7 {
            match self.ctx.write_register(&parent, &1u32.into(), true) {
                Ok(()) => self.trace.row(json!([
                    "set-probe",
                    number(self.ctx.read_register(&parent, false)?)?
                ])),
                Err(error) => self.trace.row(json!(["set-probe-error", error])),
            }
        }
        Ok(())
    }
    fn failure_case(&mut self, kind: usize, optimize: bool) -> Result<(), String> {
        let ast = self.ctx.ast_context();
        self.ctx.set_mode(Mode::AstOptimizations, optimize);
        let reg = self.base()?;
        self.seed(&reg, false)?;
        let input = AstContext::bitvector(&ast, 0x5au32.into(), 8)?;
        self.input = Some(input.clone());
        let result = match kind {
            0 => ArmContext::new().create_volatile_expression(
                &self.inst,
                Some(&input),
                String::new(),
            ),
            1 => ArmContext::new().create_register_expression(
                &self.inst,
                &input,
                &reg,
                String::new(),
            ),
            2 => self.ctx.create_register_expression(
                &self.inst,
                &input,
                &Register::default(),
                String::new(),
            ),
            3 => {
                let other = Self::new(if self.arch == Architecture::Arm32 {
                    Architecture::Aarch64
                } else {
                    Architecture::Arm32
                });
                self.ctx.create_register_expression(
                    &self.inst,
                    &input,
                    &other.base()?,
                    String::new(),
                )
            }
            4 => {
                self.ctx.set_mode(Mode::AstOptimizations, false);
                self.ctx
                    .create_volatile_expression(&self.inst, None, String::new())
            }
            5 => {
                let short = Register::new(
                    reg.get_id(),
                    "odd-size".into(),
                    reg.get_parent(),
                    23,
                    0,
                    true,
                )?;
                self.ctx.create_register_expression(
                    &self.inst,
                    &AstContext::bitvector(&ast, 1u32.into(), 24)?,
                    &short,
                    String::new(),
                )
            }
            _ => self.ctx.create_volatile_expression(
                &self.inst,
                Some(&AstContext::equal(&ast, &input, &input)?),
                "logical".into(),
            ),
        };
        self.record(result)?;
        self.state(&reg)
    }
    fn sequence_case(
        &mut self,
        action: usize,
        optimize: bool,
        prepopulate: bool,
    ) -> Result<(), String> {
        let reg = self.base()?;
        self.seed(&reg, false)?;
        if prepopulate {
            self.prepopulate(false)?;
        }
        self.ctx.set_mode(Mode::AstOptimizations, optimize);
        self.input = Some(self.source(reg.get_bit_size(), false)?);
        self.create_register(&reg, "first")?;
        let first = self
            .ctx
            .symbolic_register(&reg)?
            .ok_or("missing first owner")?;
        {
            let mut inst = self.inst.borrow_mut();
            inst.set_address(0x500);
            inst.set_disassembly("second write".into());
        }
        if action == 2 {
            self.ctx.concretize_register(&reg)?;
            self.trace.row(json!([
                "after-concretize",
                first.id(),
                number(first.root()?.evaluate())?,
                self.ctx.symbolic_register(&reg)?.is_some()
            ]));
        }
        if action == 3 {
            self.ctx.remove_symbolic_expression(&first)?;
            self.trace.row(json!([
                "after-remove",
                first.id(),
                self.ctx.symbolic_registry()?.expression_exists(first.id()),
                self.inst
                    .borrow()
                    .expressions()
                    .first()
                    .is_some_and(|e| e.ptr_eq(&first))
            ]));
        }
        if action == 0 || action == 2 {
            self.create_register(&reg, "second")?;
        } else {
            self.create_volatile(Some(&self.input()?), "second")?;
        }
        self.trace.row(json!([
            "first-still-owned",
            self.ctx
                .symbolic_register(&reg)?
                .is_some_and(|e| e.ptr_eq(&first))
        ]));
        self.state(&reg)
    }
    fn custom_register(
        &mut self,
        kind: usize,
        optimize: bool,
        symbolic: bool,
    ) -> Result<(), String> {
        let parent = if kind == 3 || kind == 4 {
            self.ctx.register("c")?
        } else {
            self.base()?
        };
        let high = [0, 23, 31, 31, 7, 23, 15, 31, 31, 31][kind];
        let low = [0, 16, 24, 0, 0, 8, 0, 0, 0, 0][kind];
        let id = match kind {
            8 => RegisterId::INVALID,
            9 => Self::new(if self.arch == Architecture::Arm32 {
                Architecture::Aarch64
            } else {
                Architecture::Arm32
            })
            .base()?
            .get_id(),
            _ => parent.get_id(),
        };
        let reg = Register::new(
            id,
            "custom".into(),
            parent.get_parent(),
            high,
            low,
            kind != 7,
        )?;
        self.seed(&reg, false)?;
        self.ctx.set_mode(Mode::AstOptimizations, optimize);
        self.input = Some(self.source(reg.get_bit_size(), symbolic)?);
        let trace = self.trace.clone();
        self.ctx.on_register_read(CallbackId(0), move |_, r| {
            trace.row(json!(["get-hook", r.get_name()]));
            Ok(())
        });
        self.trace.row(json!([
            "custom",
            reg.get_bit_size(),
            low,
            high,
            reg.is_mutable()
        ]));
        self.create_register(&reg, "custom")?;
        self.state(&parent)
    }
    fn volatile_node(&mut self, kind: usize, optimize: bool, taint: bool) -> Result<(), String> {
        let ast = self.ctx.ast_context();
        self.ctx.set_mode(Mode::AstOptimizations, optimize);
        self.inst.borrow_mut().set_taint(taint);
        let input = match kind {
            0 => AstContext::integer(&ast, 3u32.into()),
            1 => AstContext::string(&ast, "scope".into()),
            2 => AstContext::array(
                &ast,
                if self.arch == Architecture::Arm32 {
                    32
                } else {
                    64
                },
            ),
            _ => AstContext::compound(
                &ast,
                &[
                    AstContext::bitvector(&ast, 7u32.into(), 8)?,
                    AstContext::bitvector(&ast, 9u32.into(), 8)?,
                ],
            )?,
        };
        self.input = Some(input.clone());
        self.create_volatile(Some(&input), "non-bitvector")?;
        self.trace.row(json!([
            "instruction-taint",
            self.inst.borrow().is_tainted()
        ]));
        self.state(&Register::default())
    }
    fn callback_metadata(
        &mut self,
        action: usize,
        optimize: bool,
        taint: bool,
    ) -> Result<(), String> {
        let ast = self.ctx.ast_context();
        let reg = self.base()?;
        self.seed(&reg, false)?;
        self.ctx.set_mode(Mode::AstOptimizations, optimize);
        self.inst.borrow_mut().set_taint(taint);
        self.input = Some(self.source(reg.get_bit_size(), false)?);
        let trace = self.trace.clone();
        let inst = self.inst.clone();
        self.ctx
            .on_register_write(CallbackId(0), move |owner, r, _| {
                let installed = owner
                    .symbolic_register(r)?
                    .ok_or("missing metadata owner")?;
                trace.row(json!([
                    "callback-taint",
                    inst.borrow().is_tainted(),
                    installed.is_tainted()
                ]));
                match action {
                    0 => {
                        let mut inst = inst.borrow_mut();
                        inst.set_address(0x600);
                        inst.set_disassembly("callback metadata".into());
                    }
                    1 => installed.set_tainted(true),
                    2 => inst.borrow_mut().set_taint(!taint),
                    _ => {
                        owner.create_volatile_expression(
                            &inst,
                            Some(&AstContext::bitvector(&ast, 7u32.into(), 8)?),
                            "nested".into(),
                        )?;
                    }
                }
                Ok(())
            });
        self.create_register(&reg, "metadata")?;
        if action == 3 {
            let returned = self.result.as_ref().ok_or("missing metadata result")?;
            returned.set_comment("after-alias".into());
            returned.set_tainted(true);
            for (index, e) in self.inst.borrow().expressions().iter().enumerate() {
                self.trace.row(json!([
                    "alias",
                    index,
                    e.ptr_eq(returned),
                    e.comment(),
                    e.is_tainted()
                ]));
            }
        }
        self.trace.row(json!([
            "instruction-taint",
            self.inst.borrow().is_tainted()
        ]));
        self.state(&reg)
    }
    fn run(&mut self, request: Request) -> Result<(), String> {
        let Request {
            family, a, b, c, ..
        } = request;
        match family.as_str() {
            "register" => self.register_case(a, b, c),
            "volatile" => self.volatile_case(a, b != 0, c != 0),
            "callback" => self.callback_case(a, b, c != 0),
            "failure" => self.failure_case(a, b != 0),
            "sequence" => self.sequence_case(a, b != 0, c != 0),
            "custom-register" => self.custom_register(a, b != 0, c != 0),
            "volatile-node" => self.volatile_node(a, b != 0, c != 0),
            _ => self.callback_metadata(a, b != 0, c != 0),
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
        "register" => (12, 4, 4),
        "volatile" => (8, 2, 2),
        "callback" => (11, 3, 2),
        "failure" => (7, 2, 1),
        "sequence" => (4, 2, 2),
        "custom-register" => (10, 2, 2),
        "volatile-node" | "callback-metadata" => (4, 2, 2),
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

/// Return ordered core observations for a bounded request, or stable invalid-request JSON text.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    let mut fixture = Fixture::new(request.arch);
    if let Err(error) = fixture.run(request) {
        return native_json(&json!([["fixture-error", error]]));
    }
    native_json(&Value::Array(fixture.trace.0.borrow().clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_integer_tokens_and_duplicate_keys() -> Result<(), String> {
        assert!(parse(r#"{"arch":"aarch64","family":"register","a":0,"b":0,"c":-0}"#).is_some());
        assert!(
            parse(r#"{"arch":"aarch64","family":"register","a":99,"a":0,"b":0,"c":0}"#).is_some()
        );
        for value in ["0.0", "true", "null", "-1", "100000000000000000000000000"] {
            assert_eq!(
                scenario(format!(
                    r#"{{"arch":"aarch64","family":"register","a":{value},"b":0,"c":0}}"#
                ))?,
                INVALID
            );
        }
        Ok(())
    }
    #[test]
    fn callback_failure_preserves_partial_state() -> Result<(), String> {
        let text = scenario(r#"{"arch":"aarch64","family":"callback","a":1,"b":0,"c":0}"#.into())?;
        let rows: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let rows = rows.as_array().ok_or("missing observation array")?;
        for row in [
            json!(["error", "register write failure"]),
            json!(["owner", 0, false]),
            json!(["state", 0, 0, 0, 0, 0, 0]),
            json!(["set-probe", 1]),
        ] {
            assert!(rows.contains(&row));
        }
        Ok(())
    }
}
