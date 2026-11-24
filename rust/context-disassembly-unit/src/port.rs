//! Complete native-shaped observations through actual owning/scoped Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_arm_operands_core::ArmOperandProperties;
use ferriton_ast_foundation_core::{
    AstContext, EffectSet, EffectValue, ExpressionHandle, Instruction, MemoryAccess, NodeHandle,
    OperandWrapper,
};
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
    program: u32,
    address: u32,
    seed: u32,
    callback: u32,
    entry: u32,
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
        if fields.len() != 6 {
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
            program: integer("program")?,
            address: integer("address")?,
            seed: integer("seed")?,
            callback: integer("callback")?,
            entry: integer("entry")?,
        };
        (value.program < 10
            && value.address < 5
            && value.seed < 2
            && value.callback < 4
            && value.entry < 2
            && (value.arch != 3 || value.callback == 0 && value.entry == 0))
            .then_some(value)
    })
}

fn program(arch: u32, which: u32) -> &'static [&'static str] {
    const ARM: &[&[&str]] = &[
        &["00f020e3"],
        &["000000ea", "00f020e3"],
        &["1eff2fe1", "00f020e3"],
        &["04001fe5", "020011e7"],
        &["010080e2", "", "00f020e3"],
        &["04001fe5", "ffffffff", "00f020e3"],
        &["00f020e300f020e3"],
        &["610020e0", "010080e2"],
        &["100a00ee", "ba0f07ee", "00f020e3"],
        &["", "00", "ffffffff", "00f020e3"],
    ];
    const THUMB: &[&[&str]] = &[
        &["00bf"],
        &["00e0", "00bf"],
        &["00bd", "00bf"],
        &["0048", "0130"],
        &["0020", "", "00bf"],
        &["0048", "ffffffff", "00bf"],
        &["00bf00bf"],
        &["0cbf", "0020", "0120", "0020"],
        &["08bf", "08bf", "0020", "00bf"],
        &["", "00", "ffffffff", "00bf"],
    ];
    const A64: &[&[&str]] = &[
        &["1f2003d5"],
        &["00000014", "1f2003d5"],
        &["c0035fd6", "1f2003d5"],
        &["200040f9", "1f2003d5"],
        &["200080d2", "", "1f2003d5"],
        &["200040f9", "ffffffff", "1f2003d5"],
        &["1f2003d51f2003d5"],
        &["0b02008b", "20003bd5", "20f44f38", "200c044e"],
        &["2080228b", "20c0228b", "007508d5", "000080f9"],
        &["", "00", "ffffffff", "1f2003d5"],
    ];
    let programs = match arch {
        1 => THUMB,
        2 => A64,
        _ => ARM,
    };
    programs[which as usize]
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
    anchor: Option<NodeHandle>,
    expression: Option<ExpressionHandle>,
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
        if request.seed != 0 {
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
        if request.callback != 0
            && let Some(pc) = pc.clone()
        {
            let trace = trace.clone();
            let step = step.clone();
            let armed = Cell::new(true);
            ctx.on_register_read(CallbackId(1), move |owner, value| {
                let physical = owner
                    .read_register(&pc, false)?
                    .iter_u64_digits()
                    .next()
                    .unwrap_or(0);
                trace.row((
                    "register",
                    step.get(),
                    value.get_id().0,
                    owner.is_thumb(),
                    physical,
                ))?;
                if request.callback >= 2 && armed.replace(false) {
                    owner.write_register(&pc, &0x5001u32.into(), false)?;
                    owner.set_thumb(!owner.is_thumb());
                    let physical = owner
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    trace.row(("mutation", step.get(), owner.is_thumb(), physical))?;
                    if request.callback == 3 {
                        return Err("pc-stop".into());
                    }
                }
                Ok(())
            });
        }
        if request.entry != 0 && request.arch != 3 {
            let trace = trace.clone();
            let step = step.clone();
            let instruction = instruction.clone();
            ctx.on_memory_read(CallbackId(2), move |owner, _| {
                trace.row(("memory-enter", step.get()))?;
                let result = owner.disassemble(&mut instruction.borrow_mut());
                trace.row((
                    "status",
                    step.get(),
                    result.is_ok(),
                    result.err().unwrap_or_default(),
                ))?;
                trace.row(("memory-exit", step.get()))
            });
        }
        Ok(Self {
            ctx,
            request,
            instruction,
            trace,
            step,
            pc,
            anchor,
            expression,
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
    fn run(mut self) -> Result<String, String> {
        for (step, code) in program(self.request.arch, self.request.program)
            .iter()
            .enumerate()
        {
            self.step.set(step as u32);
            let bytes = code
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| {
                    let text = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
                    u8::from_str_radix(text, 16).map_err(|e| e.to_string())
                })
                .collect::<Result<Vec<_>, String>>()?;
            {
                let mut instruction = self.instruction.borrow_mut();
                instruction.set_opcode(&bytes)?;
                instruction.set_address(match self.request.address {
                    3 => 0x1000,
                    4 => u64::MAX,
                    _ => 0,
                });
            }
            self.snapshot("before")?;
            if self.request.entry != 0 && self.request.arch != 3 {
                self.ctx.read_byte(0x8000, true)?;
            } else {
                let result = self.ctx.disassemble(&mut self.instruction.borrow_mut());
                self.trace.row((
                    "status",
                    self.step.get(),
                    result.is_ok(),
                    result.err().unwrap_or_default(),
                ))?;
            }
            self.snapshot("after")?;
        }
        Ok(format!("[{}]", self.trace.0.borrow().join(",")))
    }
}

/// Execute strict JSON through actual Context APIs, returning complete ordered snapshots.
/// Invalid transport returns the native invalid string; internal fixture failures return Err.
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
    fn supplemental_errors_match_complete_native_partial_snapshots() -> Result<(), String> {
        let recorded =
            include_str!("../../context-disassembly-integration/supplement-observations.jsonl");
        for (code, expected) in [[0, 0x0a, 0xb7, 0xee], [0xba, 0x0f, 7, 0xee]]
            .iter()
            .zip(recorded.lines())
        {
            let mut fixture = Fixture::new(Request {
                arch: 0,
                program: 0,
                address: 3,
                seed: 0,
                callback: 0,
                entry: 0,
            })?;
            fixture.instruction.borrow_mut().set_opcode(code)?;
            fixture.instruction.borrow_mut().set_address(0x1000);
            fixture.snapshot("before")?;
            let result = fixture
                .ctx
                .disassemble(&mut fixture.instruction.borrow_mut());
            fixture.trace.row((
                "status",
                0,
                result.is_ok(),
                result.err().unwrap_or_default(),
            ))?;
            fixture.snapshot("after")?;
            assert_eq!(
                format!("[{}]", fixture.trace.0.borrow().join(",")),
                expected
            );
        }
        Ok(())
    }

    fn observe(arch: &str, program: u32, callback: u32, entry: u32) -> Result<Vec<Value>, String> {
        serde_json::from_str(&scenario(
            json!({"arch":arch,"program":program,"address":0,
            "seed":1,"callback":callback,"entry":entry})
            .to_string(),
        )?)
        .map_err(|e| e.to_string())
    }

    #[test]
    fn strict_parser_rejects_bool_and_preserves_last_duplicate_key() -> Result<(), String> {
        assert_eq!(
            scenario(
                r#"{"arch":"arm32","program":0,"address":0,"seed":true,"callback":0,"entry":0}"#
                    .into()
            )?,
            INVALID
        );
        assert!(parse(r#"{"arch":"arm32","program":0,"address":0,"seed":NaN,"seed":0,"callback":0,"entry":0}"#).is_some());
        Ok(())
    }

    #[test]
    fn scoped_pc_failure_has_committed_mutation_and_suppressed_retry() -> Result<(), String> {
        let rows = observe("arm32", 1, 3, 1)?;
        assert_eq!(rows.iter().filter(|r| r[0] == "register").count(), 1);
        let after: Vec<_> = rows.iter().filter(|r| r[0] == "after").collect();
        assert_eq!(after[0][2]["address"], "0");
        assert_eq!(after[0][2]["pc"], "20480");
        assert_eq!(after[1][2]["address"], "20480");
        Ok(())
    }

    #[test]
    fn empty_size_retains_seeded_operands_before_later_invalid_clear() -> Result<(), String> {
        let rows = observe("aarch64", 9, 0, 0)?;
        let after: Vec<_> = rows.iter().filter(|r| r[0] == "after").collect();
        assert_eq!(after[0][2]["operands"].as_array().map(Vec::len), Some(1));
        assert_eq!(after[1][2]["operands"].as_array().map(Vec::len), Some(0));
        assert_eq!(after[3][2]["thumb"], true);
        assert_eq!(after[3][2]["loads"].as_array().map(Vec::len), Some(1));
        Ok(())
    }
}
