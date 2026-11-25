//! Complete native-shaped NOP/IR observations through the binding-free owning Context.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_arm_operands_core::ArmOperandProperties;
use ferriton_ast_foundation_core::{
    AstContext, EffectSet, EffectValue, ExpressionHandle, Instruction, MemoryAccess, NodeHandle,
    OperandWrapper,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;
use pyo3::{
    prelude::*,
    types::{PyBool, PyDict, PyInt},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const INVALID: &str = "\"invalid request\"";

#[derive(Clone, Copy)]
struct Request {
    arch: u32,
    entry: u32,
    modes: u32,
    seed: u32,
    address: u32,
    callback: u32,
    shape: u32,
}

fn parse(request: &str) -> Option<Request> {
    Python::initialize();
    Python::attach(|py| {
        let value = py
            .import("json")
            .ok()?
            .call_method1("loads", (request,))
            .ok()?;
        let fields = value.cast::<PyDict>().ok()?;
        if fields.len() != 7 {
            return None;
        }
        let arch = match fields
            .get_item("arch")
            .ok()??
            .extract::<String>()
            .ok()?
            .as_str()
        {
            "arm32" => 0,
            "thumb" => 1,
            "aarch64" => 2,
            "unconfigured" => 3,
            _ => return None,
        };
        let integer = |key: &str| {
            let value = fields.get_item(key).ok()??;
            if value.is_instance_of::<PyBool>() {
                return None;
            }
            value.cast::<PyInt>().ok()?.extract::<u32>().ok()
        };
        let value = Request {
            arch,
            entry: integer("entry")?,
            modes: integer("modes")?,
            seed: integer("seed")?,
            address: integer("address")?,
            callback: integer("callback")?,
            shape: integer("shape")?,
        };
        (value.entry < 3
            && value.modes < 8
            && value.seed < 8
            && value.address < 5
            && value.callback < 8
            && value.shape < 8
            && !(matches!(value.shape, 1 | 7) && value.entry != 0)
            && !((2..7).contains(&value.shape) && value.entry == 0))
            .then_some(value)
    })
}

#[derive(Clone, Default)]
struct Trace(Rc<RefCell<Vec<String>>>);
impl Trace {
    fn row(&self, row: impl Serialize) -> Result<(), String> {
        self.0
            .borrow_mut()
            .push(serde_json::to_string(&row).map_err(|e| e.to_string())?);
        Ok(())
    }
}
fn properties(value: &ArmOperandProperties) -> Value {
    json!([
        value.get_shift_type(),
        value.get_shift_immediate(),
        value.get_shift_register(),
        value.get_extend_type(),
        value.get_extend_size(),
        value.get_vas_type(),
        value.get_vector_index(),
        value.is_subtracted()
    ])
}
fn register(value: &Register) -> Value {
    json!([
        value.get_id().0,
        value.get_name(),
        value.get_parent().0,
        value.get_bit_size(),
        value.get_size(),
        value.get_high(),
        value.get_low(),
        value.is_mutable(),
        properties(value.properties()),
        value.to_string()
    ])
}
fn immediate(value: &Immediate) -> Value {
    json!([
        value.get_value().to_string(),
        value.get_bit_size(),
        value.get_size(),
        value.get_high(),
        value.get_low(),
        properties(value.properties()),
        value.to_string()
    ])
}
fn memory(value: &MemoryAccess) -> Value {
    json!([
        value.address().to_string(),
        value.bit_size(),
        value.size(),
        value.range().get_high(),
        value.range().get_low(),
        value.pc_relative().to_string(),
        register(value.segment()),
        register(value.base()),
        register(value.index()),
        immediate(value.displacement()),
        immediate(value.scale()),
        value.lea().is_some(),
        value.to_string()
    ])
}
fn operand(value: &OperandWrapper) -> Value {
    json!([
        value.kind() as u32,
        value.bit_size(),
        value.size(),
        value.high(),
        value.low(),
        value.to_string(),
        immediate(value.immediate()),
        register(value.register()),
        memory(value.memory())
    ])
}
fn effects<T: EffectValue>(
    values: &EffectSet<T>,
    anchor: Option<&NodeHandle>,
    emit: impl Fn(&T) -> Value,
) -> Value {
    Value::Array(
        values
            .groups()
            .flat_map(|group| group.members())
            .map(|entry| {
                json!([
                    emit(entry.value()),
                    entry.node().zip(anchor).is_some_and(|(a, b)| a.ptr_eq(b)),
                    entry.node().map(|node| node.evaluate().to_string())
                ])
            })
            .collect(),
    )
}

// Field order belongs to the exact native string transport, including nested snapshots.
#[derive(Serialize)]
struct Snapshot {
    address: String,
    next: String,
    architecture: u32,
    thread: u32,
    #[serde(rename = "type")]
    instruction_type: u32,
    prefix: u32,
    condition: u32,
    size: u32,
    text: String,
    printed: String,
    branch: bool,
    control: bool,
    taken: bool,
    tainted: bool,
    thumb: bool,
    writeback: bool,
    update: bool,
    symbolized: bool,
    cpu_thumb: bool,
    pc: String,
    buffer: [u8; 16],
    operands: Vec<Value>,
    loads: Value,
    stores: Value,
    reads: Value,
    writes: Value,
    immediates: Value,
    undefined: Vec<Value>,
    expressions: Vec<Value>,
}

struct Fixture {
    ctx: ArmContext,
    request: Request,
    instruction: Rc<RefCell<Instruction>>,
    trace: Trace,
    step: Rc<Cell<u32>>,
    pc: Option<Register>,
    reg: Option<Register>,
    anchor: Option<NodeHandle>,
    expression: Option<ExpressionHandle>,
    held: Option<ExpressionHandle>,
}

impl Fixture {
    fn new(request: Request) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        let mut instruction = Instruction::default();
        let mut pc = None;
        let mut reg = None;
        if request.arch != 3 {
            ctx.set_architecture(if request.arch == 2 {
                Architecture::Aarch64
            } else {
                Architecture::Arm32
            });
            let current = ctx.register("pc")?;
            reg = Some(ctx.register(if request.arch == 2 { "x0" } else { "r0" })?);
            let maximum = if request.arch == 2 {
                u64::MAX
            } else {
                u64::from(u32::MAX)
            };
            let value = match request.address {
                1 | 3 => 0x4000,
                2 => maximum,
                _ => 0,
            };
            ctx.write_register(&current, &value.into(), false)?;
            ctx.set_thumb(request.arch == 1);
            ctx.write_byte(0x8000, 0x5a, false)?;
            pc = Some(current);
        }
        let mut anchor = None;
        let mut expression = None;
        {
            instruction.set_opcode(&std::array::from_fn::<_, 16, _>(|i| 0xa0 + i as u8))?;
            instruction.set_architecture(1);
            instruction.set_thread_id(37);
            instruction.set_instruction_type(123);
            instruction.set_prefix(1);
            instruction.set_condition(2);
            instruction.set_disassembly("seed".into());
            instruction.set_branch(true);
            instruction.set_control_flow(true);
            instruction.set_condition_taken(true);
            instruction.set_taint(true);
            instruction.set_thumb(true);
            instruction.set_write_back(true);
            instruction.set_update_flag(true);
            instruction
                .operands_mut()
                .push(OperandWrapper::from_immediate(&Immediate::new(7, 1)?));
            if let Some(reg) = &reg {
                let node = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
                let mem = MemoryAccess::new(0x9000, 1)?;
                instruction.loads_mut().insert(&mem, Some(&node));
                instruction.stores_mut().insert(&mem, Some(&node));
                instruction.reads_mut().insert(reg, Some(&node));
                instruction.writes_mut().insert(reg, Some(&node));
                instruction
                    .immediates_mut()
                    .insert(&Immediate::new(7, 1)?, Some(&node));
                instruction.set_undefined_register(reg);
                let expr = ctx.new_expression(Some(&node), "keep".into())?;
                instruction.add_symbolic_expression(Some(&expr))?;
                anchor = Some(node);
                expression = Some(expr);
            }
        }
        let trace = Trace::default();
        let step = Rc::new(Cell::new(0));
        let instruction = Rc::new(RefCell::new(instruction));

        instruction.borrow_mut().set_taint(request.seed & 4 != 0);
        if let Some(pc) = &pc {
            ctx.set_mode(Mode::OnlyOnSymbolized, request.modes & 1 != 0);
            ctx.set_mode(Mode::OnlyOnTainted, request.modes & 2 != 0);
            ctx.set_mode(Mode::PcTrackingSymbolic, request.modes & 4 != 0);
            if request.seed & 1 != 0 {
                ctx.symbolize_register(pc, "old-pc".into())?;
            }
            ctx.set_register_taint(pc, request.seed & 2 != 0)?;
            if request.shape == 3
                && let Some(reg) = &reg
            {
                ctx.write_register(reg, &0x8000u32.into(), false)?;
                ctx.symbolize_register(reg, "lea-base".into())?;
            }
        }
        if let Some(pc) = pc.clone() {
            let fired = Rc::new(Cell::new(false));
            {
                let trace = trace.clone();
                let step = step.clone();
                let pc = pc.clone();
                let fired = fired.clone();
                ctx.on_register_read(CallbackId(1), move |owner, value| {
                    let physical = owner
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    trace.row((
                        "read-hook",
                        step.get(),
                        value.get_id().0,
                        physical,
                        owner.is_thumb(),
                    ))?;
                    if !fired.get() && matches!(request.callback, 1 | 2) {
                        fired.set(true);
                        owner.write_register(&pc, &0x5000u32.into(), false)?;
                        let physical = owner
                            .read_register(&pc, false)?
                            .iter_u64_digits()
                            .next()
                            .unwrap_or(0);
                        trace.row(("pc-patch", step.get(), physical))?;
                        if request.callback == 2 {
                            return Err("nop-read-stop".into());
                        }
                    }
                    Ok(())
                });
            }
            {
                let trace = trace.clone();
                let step = step.clone();
                let pc = pc.clone();
                let fired = fired.clone();
                ctx.on_register_write(CallbackId(2), move |owner, value, proposed| {
                    let physical = owner
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    trace.row((
                        "write-hook",
                        step.get(),
                        value.get_id().0,
                        proposed.to_string(),
                        physical,
                    ))?;
                    if !fired.get() && request.callback == 3 {
                        fired.set(true);
                        return Err("nop-write-stop".into());
                    }
                    Ok(())
                });
            }
            {
                let trace = trace.clone();
                let step = step.clone();
                ctx.on_symbolic_simplification(CallbackId(3), move |owner, node| {
                    let node = node.ok_or("Missing NOP simplification node")?;
                    trace.row((
                        "simplify-hook",
                        step.get(),
                        node.evaluate().to_string(),
                        node.is_symbolized(),
                    ))?;
                    if !fired.get() && request.callback >= 4 {
                        fired.set(true);
                        if request.callback == 4 {
                            return Err("nop-simplify-stop".into());
                        }
                        let context = owner.ast_context();
                        if request.callback == 6 {
                            let root =
                                AstContext::bitvector(&context, 0x42u32.into(), pc.get_bit_size())?;
                            let expr = owner.new_expression(Some(&root), "nested".into())?;
                            expr.set_tainted(true);
                            trace.row(("nested-expression", step.get(), expr.id()))?;
                            return Ok(Some(node.clone()));
                        }
                        if request.callback == 7 {
                            return Ok(Some(AstContext::bitvector(
                                &context,
                                0x7001u32.into(),
                                pc.get_bit_size(),
                            )?));
                        }
                        let var = owner.symbolic_registry_mut()?.new_variable(
                            VariableKind::Undefined,
                            0,
                            pc.get_bit_size(),
                            "new-pc".into(),
                        )?;
                        let replacement = AstContext::variable(&context, var.clone())?;
                        owner
                            .symbolic_registry_mut()?
                            .set_concrete_variable_value(&var, node.evaluate())?;
                        trace.row((
                            "replacement",
                            step.get(),
                            replacement.evaluate().to_string(),
                        ))?;
                        return Ok(Some(replacement));
                    }
                    Ok(Some(node.clone()))
                });
            }
        }
        Ok(Self {
            ctx,
            request,
            instruction,
            trace,
            step,
            pc,
            reg,
            anchor,
            expression,
            held: None,
        })
    }

    fn snapshot(&mut self, label: &str) -> Result<(), String> {
        let value = self.instruction.borrow();
        let pc = self
            .pc
            .as_ref()
            .map(|pc| self.ctx.read_register(pc, false))
            .transpose()?
            .unwrap_or_default();
        let anchor = self.anchor.as_ref();
        let expressions = value
            .expressions()
            .iter()
            .map(|expr| {
                let root = expr.root()?;
                Ok(json!([
                    self.expression
                        .as_ref()
                        .is_some_and(|held| expr.ptr_eq(held)),
                    anchor.is_some_and(|held| root.ptr_eq(held)),
                    expr.id(),
                    expr.address(),
                    expr.comment(),
                    expr.disassembly(),
                    root.evaluate().to_string()
                ]))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let snapshot = Snapshot {
            address: value.address().to_string(),
            next: value.next_address().to_string(),
            architecture: value.architecture(),
            thread: value.thread_id(),
            instruction_type: value.instruction_type(),
            prefix: value.prefix(),
            condition: value.condition(),
            size: value.size(),
            text: value.disassembly().into(),
            printed: value.to_string(),
            branch: value.is_branch(),
            control: value.is_control_flow(),
            taken: value.is_condition_taken(),
            tainted: value.is_tainted(),
            thumb: value.is_thumb(),
            writeback: value.is_write_back(),
            update: value.is_update_flag(),
            symbolized: value.is_symbolized(),
            cpu_thumb: self.ctx.is_thumb(),
            pc: pc.to_string(),
            buffer: *value.opcode_buffer(),
            operands: value.operands().iter().map(operand).collect(),
            loads: effects(value.loads(), anchor, memory),
            stores: effects(value.stores(), anchor, memory),
            reads: effects(value.reads(), anchor, register),
            writes: effects(value.writes(), anchor, register),
            immediates: effects(value.immediates(), anchor, immediate),
            undefined: value.undefined_registers().map(register).collect(),
            expressions,
        };
        self.trace.row((label, self.step.get(), snapshot))
    }

    fn engine(&mut self, label: &str) -> Result<(), String> {
        let step = self.step.get();
        let physical = self
            .pc
            .as_ref()
            .map(|pc| self.ctx.read_register(pc, false))
            .transpose()?
            .unwrap_or_default();
        let tainted = self.pc.as_ref().is_some_and(|pc| {
            self.ctx
                .taint_engine()
                .is_ok_and(|engine| engine.is_register_tainted(pc))
        });
        self.trace.row((
            label,
            step,
            physical.iter_u64_digits().next().unwrap_or(0),
            self.ctx.is_thumb(),
            tainted,
        ))?;
        let Some(pc) = &self.pc else {
            return Ok(());
        };
        let expression = self.ctx.symbolic_register(pc)?;
        self.trace
            .row(("pc-symbolic", step, expression.is_some()))?;
        if let Some(expr) = expression {
            let root = expr.root()?;
            self.trace.row((
                "pc-expression",
                step,
                expr.id(),
                root.evaluate().to_string(),
                root.is_symbolized(),
                expr.is_tainted(),
                expr.comment(),
            ))?;
        }
        let expressions = self.ctx.symbolic_expressions()?;
        let mut ids: Vec<_> = expressions.keys().copied().collect();
        ids.sort_unstable();
        self.trace.row((
            "registry-count",
            step,
            ids.len(),
            self.ctx.symbolic_registry()?.path_manager().paths().len(),
        ))?;
        for id in ids {
            let expr = &expressions[&id];
            let root = expr.root()?;
            self.trace.row((
                "registry-expression",
                step,
                id,
                expr.kind(),
                expr.origin_register().get_id().0,
                expr.address(),
                expr.disassembly(),
                expr.comment(),
                ferriton_ast_foundation_core::print_node(&root)?,
                root.evaluate().to_string(),
                root.is_symbolized(),
                expr.is_tainted(),
            ))?;
        }
        if let Some(expr) = self.instruction.borrow().expressions().last() {
            self.held = Some(expr.clone());
        }
        if let Some(expr) = &self.held {
            self.trace.row((
                "held-expression",
                step,
                expr.id(),
                expr.root()?.evaluate().to_string(),
                expr.is_tainted(),
            ))?;
        }
        Ok(())
    }

    fn run(mut self) -> Result<String, String> {
        for step in 0..2 {
            self.step.set(step);
            let code: &[u8] = if self.request.shape == 1 {
                if self.request.arch == 1 {
                    &[0]
                } else {
                    &[255; 4]
                }
            } else if self.request.arch == 2 {
                &[0x1f, 0x20, 0x03, 0xd5]
            } else if self.ctx.is_thumb() {
                &[0x00, 0xbf]
            } else {
                &[0x00, 0xf0, 0x20, 0xe3]
            };
            {
                let mut inst = self.instruction.borrow_mut();
                inst.set_opcode(code)?;
                if self.request.shape == 7 {
                    inst.set_size(0);
                }
                inst.set_address(match self.request.address {
                    3 => 0x1000,
                    4 => u64::MAX,
                    _ => 0,
                });
                if self.request.entry != 0 && self.request.arch != 3 {
                    let label = inst.address();
                    inst.set_address(0x1000);
                    self.ctx.disassemble(&mut inst)?;
                    inst.set_address(label);
                    if self.request.entry == 2 {
                        inst.set_instruction_type(0);
                    }
                    if matches!(self.request.shape, 2 | 3)
                        && let Some(reg) = &self.reg
                    {
                        let mut mem = MemoryAccess::new(0, 4)?;
                        *mem.base_mut() = reg.clone();
                        *mem.displacement_mut() = Immediate::new(3, reg.get_size())?;
                        self.ctx.write_register(reg, &0x8000u32.into(), false)?;
                        inst.operands_mut().push(OperandWrapper::from_memory(&mem));
                    }
                    match self.request.shape {
                        4 => inst.set_size(0),
                        5 => inst.set_size(u32::MAX),
                        6 => {
                            inst.set_size(1);
                            inst.set_architecture(if self.request.arch == 2 { 2 } else { 1 });
                        }
                        _ => {}
                    }
                }
            }
            self.snapshot("before")?;
            self.engine("engine-before")?;
            let result = if self.request.entry == 0 {
                self.ctx.process_nop(&self.instruction)
            } else {
                self.ctx.build_nop_semantics(&self.instruction)
            };
            let (success, fault, message) = match result {
                Ok(fault) => (true, fault as i32, String::new()),
                Err(error) => (false, -1, error),
            };
            self.trace.row(("status", step, success, fault, message))?;
            self.snapshot("after")?;
            self.engine("engine-after")?;
        }
        Ok(format!("[{}]", self.trace.0.borrow().join(",")))
    }
}

/// Observe the complete finite NOP request, returning invalid-request JSON for malformed input.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    Fixture::new(request)?.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_boolean_float_and_unsupported_shape_transports() -> Result<(), String> {
        for request in [
            r#"{"arch":"arm32","entry":false,"modes":0,"seed":0,"address":0,"callback":0,"shape":0}"#,
            r#"{"arch":"arm32","entry":0.0,"modes":0,"seed":0,"address":0,"callback":0,"shape":0}"#,
            r#"{"arch":"arm32","entry":0,"modes":0,"seed":0,"address":0,"callback":0,"shape":2}"#,
        ] {
            assert_eq!(scenario(request.into())?, INVALID);
        }
        Ok(())
    }

    #[test]
    fn duplicate_key_preserves_python_last_value() {
        assert!(parse(r#"{"arch":"thumb","arch":"arm32","entry":0,"modes":0,"seed":0,"address":0,"callback":0,"shape":0}"#).is_some_and(|request| request.arch == 0));
    }

    #[test]
    fn write_failure_and_retry_keep_distinct_partial_states() -> Result<(), String> {
        let text = scenario(
            r#"{"arch":"arm32","entry":1,"modes":0,"seed":2,"address":3,"callback":3,"shape":0}"#
                .into(),
        )?;
        let rows: Vec<Value> = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let after: Vec<_> = rows.iter().filter(|row| row[0] == "after").collect();
        assert_eq!(after[0][2]["pc"], "16384");
        assert_eq!(after[1][2]["pc"], "4100");
        assert_eq!(rows.iter().filter(|row| row[0] == "write-hook").count(), 1);
        Ok(())
    }
}
