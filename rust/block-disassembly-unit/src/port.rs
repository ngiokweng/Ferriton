//! Complete native-shaped block observations through owning and scoped Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_arm_operands_core::ArmOperandProperties;
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, EffectSet, EffectValue, ExpressionHandle, Instruction, MemoryAccess,
    NodeHandle, OperandWrapper,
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
const STARTS: [u64; 6] = [0, 0x1000, u64::MAX - 1, 0xffffffff, 0x100000000, u64::MAX];

#[derive(Clone, Copy)]
struct Request {
    arch: u32,
    program: u32,
    address: u32,
    callback: u32,
    entry: u32,
    seed: u32,
    explicit: u32,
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
            program: integer("program")?,
            address: integer("address")?,
            callback: integer("callback")?,
            entry: integer("entry")?,
            seed: integer("seed")?,
            explicit: integer("explicit")?,
        };
        (value.program < 11
            && value.address < 6
            && value.callback < 5
            && value.entry < 3
            && value.seed < 2
            && value.explicit < 2)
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

fn snapshot(
    value: &Instruction,
    cpu_thumb: bool,
    pc: u64,
    anchor: Option<&NodeHandle>,
    held: Option<&ExpressionHandle>,
) -> Result<Snapshot, String> {
    let expressions = value
        .expressions()
        .iter()
        .map(|expression| {
            let root = expression.root()?;
            Ok(json!([
                held.is_some_and(|held| expression.ptr_eq(held)),
                anchor.is_some_and(|anchor| root.ptr_eq(anchor)),
                expression.id(),
                expression.address(),
                expression.comment(),
                expression.disassembly(),
                root.evaluate().to_string()
            ]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    // Native copies leave Instruction Thumb uninitialized. Every other field is queried.
    Ok(Snapshot {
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
        writeback: value.is_write_back(),
        update: value.is_update_flag(),
        symbolized: value.is_symbolized(),
        cpu_thumb,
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
    })
}

fn bytes(code: &str) -> Result<Vec<u8>, String> {
    code.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let text = std::str::from_utf8(pair).map_err(|error| error.to_string())?;
            u8::from_str_radix(text, 16).map_err(|error| error.to_string())
        })
        .collect()
}

struct Seed {
    value: Instruction,
    anchor: Option<NodeHandle>,
    expression: Option<ExpressionHandle>,
}

fn seed(request: Request) -> Result<Seed, String> {
    let mut ctx = ArmContext::new();
    if request.arch != 3 {
        ctx.set_architecture(if request.arch == 2 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        });
    }
    let mut value = Instruction::default();
    let mut anchor = None;
    let mut expression = None;
    if request.seed != 0 {
        value.set_opcode(&std::array::from_fn::<_, 16, _>(|i| 0xa0 + i as u8))?;
        value.set_architecture(1);
        value.set_thread_id(37);
        value.set_instruction_type(123);
        value.set_prefix(1);
        value.set_condition(2);
        value.set_disassembly("seed".into());
        value.set_branch(true);
        value.set_control_flow(true);
        value.set_condition_taken(true);
        value.set_taint(true);
        value.set_thumb(true);
        value.set_write_back(true);
        value.set_update_flag(true);
        let immediate = Immediate::new(7, 1)?;
        value
            .operands_mut()
            .push(OperandWrapper::from_immediate(&immediate));
        if request.arch != 3 {
            let reg = ctx.register(if request.arch == 2 { "x0" } else { "r0" })?;
            let node = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
            let mem = MemoryAccess::new(0x9000, 1)?;
            value.loads_mut().insert(&mem, Some(&node));
            value.stores_mut().insert(&mem, Some(&node));
            value.reads_mut().insert(&reg, Some(&node));
            value.writes_mut().insert(&reg, Some(&node));
            value.immediates_mut().insert(&immediate, Some(&node));
            value.set_undefined_register(&reg);
            let expr = ctx.new_expression(Some(&node), "keep".into())?;
            value.add_symbolic_expression(Some(&expr))?;
            anchor = Some(node);
            expression = Some(expr);
        }
    }
    Ok(Seed {
        value,
        anchor,
        expression,
    })
}

struct Fixture {
    ctx: ArmContext,
    block: Rc<RefCell<BasicBlock>>,
    request: Request,
    trace: Trace,
    step: Rc<Cell<u32>>,
    pc: Option<Register>,
    reg: Option<Register>,
    anchor: Option<NodeHandle>,
    expression: Option<ExpressionHandle>,
}

impl Fixture {
    fn new(request: Request) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        let mut pc = None;
        let mut reg = None;
        if request.arch != 3 {
            ctx.set_architecture(if request.arch == 2 {
                Architecture::Aarch64
            } else {
                Architecture::Arm32
            });
            let current = ctx.register("pc")?;
            ctx.write_register(&current, &0x4000u32.into(), false)?;
            ctx.set_thumb(request.arch == 1);
            ctx.write_byte(0x8000, 0x5a, false)?;
            pc = Some(current);
            reg = Some(ctx.register(if request.arch == 2 { "x0" } else { "r0" })?);
        }
        let Seed {
            value,
            anchor,
            expression,
        } = seed(request)?;
        let codes = if request.program == 0 {
            &[][..]
        } else {
            program(request.arch, request.program - 1)
        };
        let mut block = BasicBlock::new();
        block
            .instructions_mut()
            .resize_with(codes.len(), Instruction::default);
        for (index, (slot, code)) in block.instructions_mut().iter_mut().zip(codes).enumerate() {
            slot.assign_from(&value);
            slot.set_opcode(&bytes(code)?)?;
            slot.set_address(0x9000 + index as u64 * 0x123);
            slot.set_thumb(index % 2 == 0);
        }
        let block = Rc::new(RefCell::new(block));
        let trace = Trace::default();
        let step = Rc::new(Cell::new(0));
        let address = if request.explicit != 0 {
            STARTS[request.address as usize]
        } else {
            0
        };
        if let (Some(pc), Some(reg)) = (pc.clone(), reg.clone()) {
            let trace = trace.clone();
            let step = step.clone();
            let block = block.clone();
            let anchor = anchor.clone();
            let expression = expression.clone();
            let fired = Cell::new(false);
            let entering = Cell::new(false);
            ctx.on_register_read(CallbackId(1), move |owner, value| {
                if request.entry == 2 && value.get_id() == reg.get_id() && !entering.get() {
                    trace.row(("entry", step.get(), "register"))?;
                    entering.set(true);
                    let result = owner.disassemble_block(&mut block.borrow_mut(), address);
                    entering.set(false);
                    trace.row((
                        "status",
                        step.get(),
                        result.is_ok(),
                        result.err().unwrap_or_default(),
                    ))?;
                    return trace.row(("exit", step.get()));
                }
                if request.callback == 0 {
                    return Ok(());
                }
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
                if request.callback == 1 || fired.replace(true) {
                    return Ok(());
                }
                if request.callback == 2 || request.callback == 3 {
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
                } else {
                    let code = bytes(if request.arch == 2 {
                        "1f2003d5"
                    } else if owner.is_thumb() {
                        "00bf"
                    } else {
                        "00f020e3"
                    })?;
                    let mut nested = BasicBlock::new();
                    nested.instructions_mut().push(Instruction::new(&code)?);
                    trace.row(("nested-enter", step.get()))?;
                    let result = owner.disassemble_block(&mut nested, 0x6000);
                    trace.row((
                        "nested-status",
                        step.get(),
                        result.is_ok(),
                        result.err().unwrap_or_default(),
                    ))?;
                    let item = &nested.instructions()[0];
                    let physical = owner
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    trace.row((
                        "nested",
                        step.get(),
                        snapshot(
                            item,
                            owner.is_thumb(),
                            physical,
                            anchor.as_ref(),
                            expression.as_ref(),
                        )?,
                    ))?;
                    trace.row(("nested-thumb", step.get(), item.is_thumb()))?;
                    trace.row(("nested-exit", step.get()))?;
                }
                Ok(())
            });
        }
        if request.arch != 3 && request.entry == 1 {
            let trace = trace.clone();
            let step = step.clone();
            let block = block.clone();
            ctx.on_memory_read(CallbackId(2), move |owner, _| {
                trace.row(("entry", step.get(), "memory"))?;
                let result = owner.disassemble_block(&mut block.borrow_mut(), address);
                trace.row((
                    "status",
                    step.get(),
                    result.is_ok(),
                    result.err().unwrap_or_default(),
                ))?;
                trace.row(("exit", step.get()))
            });
        }
        Ok(Self {
            ctx,
            block,
            request,
            trace,
            step,
            pc,
            reg,
            anchor,
            expression,
        })
    }

    fn show(&mut self, label: &str) -> Result<(), String> {
        let pc = self
            .pc
            .as_ref()
            .map(|pc| self.ctx.read_register(pc, false))
            .transpose()?
            .unwrap_or_default();
        let pc = pc.iter_u64_digits().next().unwrap_or(0);
        let block = self.block.borrow();
        self.trace.row((
            "block",
            self.step.get(),
            label,
            block.size(),
            block.to_string(),
            self.ctx.is_thumb(),
            pc,
        ))?;
        for (index, value) in block.instructions().iter().enumerate() {
            self.trace.row((
                "item",
                self.step.get(),
                snapshot(
                    value,
                    self.ctx.is_thumb(),
                    pc,
                    self.anchor.as_ref(),
                    self.expression.as_ref(),
                )?,
            ))?;
            self.trace
                .row(("slot-thumb", self.step.get(), index, value.is_thumb()))?;
        }
        Ok(())
    }

    fn run(mut self) -> Result<String, String> {
        for step in 0..2 {
            self.step.set(step);
            self.show("before")?;
            if self.request.arch != 3 && self.request.entry == 1 {
                self.ctx.read_byte(0x8000, true)?;
            } else if self.request.arch != 3 && self.request.entry == 2 {
                let reg = self.reg.as_ref().ok_or("Missing fixture register")?;
                self.ctx.read_register(reg, true)?;
            } else {
                let address = if self.request.explicit != 0 {
                    STARTS[self.request.address as usize]
                } else {
                    0
                };
                let result = self
                    .ctx
                    .disassemble_block(&mut self.block.borrow_mut(), address);
                self.trace.row((
                    "status",
                    step,
                    result.is_ok(),
                    result.err().unwrap_or_default(),
                ))?;
            }
            self.show("after")?;
        }
        Ok(format!("[{}]", self.trace.0.borrow().join(",")))
    }
}

/// Execute a strict fixture request through owning/scoped block APIs and return complete rows.
/// Invalid transport returns the native invalid string; unexpected fixture errors return Err.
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
    fn strict_integer_domains_and_last_duplicate_key_match_python() -> Result<(), String> {
        let request = r#"{"arch":"thumb","program":0,"address":0,"callback":0,"entry":0,"seed":0,"explicit":1}"#;
        for token in ["true", "0.0", "-1", "NaN", "999999999999999999999"] {
            assert_eq!(
                scenario(request.replace("\"seed\":0", &format!("\"seed\":{token}")))?,
                INVALID
            );
        }
        assert_eq!(
            scenario(request.replace("\"seed\":0", "\"seed\":NaN,\"seed\":0"))?,
            scenario(request.into())?
        );
        Ok(())
    }

    #[test]
    fn bridge_observes_sticky_pc_failure_and_full_retry_without_replacing_slots()
    -> Result<(), String> {
        let rows: Vec<Value> = serde_json::from_str(&scenario(
            r#"{"arch":"aarch64","program":2,"address":0,"callback":3,"entry":1,"seed":1,"explicit":1}"#.into()
        )?).map_err(|error| error.to_string())?;
        assert_eq!(rows.iter().filter(|row| row[0] == "register").count(), 1);
        let statuses: Vec<_> = rows.iter().filter(|row| row[0] == "status").collect();
        assert_eq!(statuses[0][2], false);
        assert_eq!(statuses[0][3], "pc-stop");
        assert_eq!(statuses[1][2], true);
        let items: Vec<_> = rows.iter().filter(|row| row[0] == "item").collect();
        assert!(items.iter().all(|row| row[2]["expressions"][0][0] == true));
        assert_eq!(
            items.last().map(|row| &row[2]["address"]),
            Some(&json!("4"))
        );
        Ok(())
    }
}
