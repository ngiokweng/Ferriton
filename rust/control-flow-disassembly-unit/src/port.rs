//! Defined stop-decoding observations through actual owning and scoped Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_arm_operands_core::ArmOperandProperties;
use ferriton_ast_foundation_core::{
    BasicBlock, EffectSet, EffectValue, Instruction, MemoryAccess, NodeHandle, OperandWrapper,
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
        if fields.len() != 5 {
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
        };
        (value.program < 17 && value.address < 5 && value.callback < 13 && value.entry < 3)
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

const ADDRESSES: [u64; 5] = [0x1000, 0, u64::MAX - 1, 0xffffffff, 0x100000000];

fn bytes(hex: &str) -> Result<Vec<u8>, String> {
    hex.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let text = std::str::from_utf8(pair).map_err(|error| error.to_string())?;
            u8::from_str_radix(text, 16).map_err(|error| error.to_string())
        })
        .collect()
}

fn nop(arch: u32) -> &'static str {
    match arch {
        1 => "00bf",
        2 => "1f2003d5",
        _ => "00f020e3",
    }
}

fn program(arch: u32, which: u32) -> String {
    let nop = nop(arch);
    let branch = match arch {
        1 => "00e0",
        2 => "00000014",
        _ => "000000ea",
    };
    let ret = match arch {
        1 => "00bd",
        2 => "c0035fd6",
        _ => "1eff2fe1",
    };
    match which {
        0 => nop.repeat(3),
        1 => format!("{branch}{nop}{ret}"),
        2 => "ffffffff".into(),
        3 => format!("{nop}ffffffff"),
        4 => String::new(),
        5 => nop[..2].into(),
        6 => nop.into(),
        7 => nop[..nop.len() - 2].into(),
        8 => match arch {
            1 => "0cbf002001200020",
            2 => "200040f91f2003d5",
            _ => "04001fe500f020e3",
        }
        .into(),
        9 => match arch {
            1 => "08bf08bf002000bf",
            2 => "000080f91f2003d5",
            _ => "100a00ee00f020e3",
        }
        .into(),
        10 => format!("{ret}{nop}"),
        11 => nop.repeat(6),
        12 => format!("{nop}{branch}ffffffff"),
        13 => format!("{nop}{ret}ffffffff"),
        14 if arch == 1 => "0cbf00bd002000bf".into(),
        14 => format!("{nop}{ret}{nop}"),
        15 if arch == 1 => "0cbf00e0002000bf".into(),
        15 => format!("{nop}{branch}{nop}"),
        _ => match arch {
            1 => "00f000f8ffffffff",
            2 => "00000094ffffffff",
            _ => "000000ebffffffff",
        }
        .into(),
    }
}

fn snapshot(value: &Instruction, cpu_thumb: bool, pc: u64) -> Result<Snapshot, String> {
    let expressions = value
        .expressions()
        .iter()
        .map(|expression| {
            let root = expression.root()?;
            Ok(json!([
                false,
                false,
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
        loads: effects(value.loads(), None, memory),
        stores: effects(value.stores(), None, memory),
        reads: effects(value.reads(), None, register),
        writes: effects(value.writes(), None, register),
        immediates: effects(value.immediates(), None, immediate),
        undefined: value.undefined_registers().map(register).collect(),
        expressions,
    })
}

fn record_result(
    trace: &Trace,
    step: u32,
    result: Result<BasicBlock, String>,
    thumb: bool,
    pc: u64,
    nested: bool,
) -> Result<(), String> {
    let (result_label, instruction_label) = if nested {
        ("nested-result", "nested-instruction")
    } else {
        ("result", "instruction")
    };
    match result {
        Ok(block) => {
            trace.row((result_label, step, true, block.size(), ""))?;
            if !nested {
                trace.row(("block", step, block.size(), block.to_string()))?;
                for (label, result) in [
                    ("first", block.first_address()),
                    ("last", block.last_address()),
                ] {
                    match result {
                        Ok(address) => trace.row((label, step, true, address, ""))?,
                        Err(error) => trace.row((label, step, false, 0, error))?,
                    }
                }
            }
            for instruction in block.instructions() {
                trace.row((instruction_label, step, snapshot(instruction, thumb, pc)?))?;
            }
        }
        Err(error) => trace.row((result_label, step, false, 0, error))?,
    }
    Ok(())
}

struct Fixture {
    ctx: ArmContext,
    request: Request,
    trace: Trace,
    step: Rc<Cell<u32>>,
    pc: Option<Register>,
    reg: Option<Register>,
    start: u64,
}

impl Fixture {
    fn new(request: Request) -> Result<Self, String> {
        let mut ctx = ArmContext::new();
        let trace = Trace::default();
        let step = Rc::new(Cell::new(0));
        let start = ADDRESSES[request.address as usize];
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
            ctx.write_byte(0x8000, 0x5a, false)?;
            ctx.write_register(&current, &0x4000u32.into(), false)?;
            ctx.set_thumb(request.arch == 1);
            ctx.write_memory_area(
                start,
                &bytes(&program(request.arch, request.program))?,
                false,
            )?;
            if request.program == 6 {
                let nop = bytes(nop(request.arch))?;
                ctx.write_memory_area(start.wrapping_add(2 * nop.len() as u64), &nop, false)?;
            }
            let ret = match request.arch {
                1 => "00bd",
                2 => "c0035fd6",
                _ => "1eff2fe1",
            };
            ctx.write_memory_area(0xa000, &bytes(&format!("{ret}ffffffff"))?, false)?;
            ctx.write_byte(0xb000, 0x5a, false)?;
            pc = Some(current);
        }
        let changed = Rc::new(Cell::new(false));
        let inside = Rc::new(Cell::new(false));
        if (request.callback != 0 || request.entry == 1)
            && let Some(pc) = pc.clone()
        {
            let trace = trace.clone();
            let step = step.clone();
            let changed = changed.clone();
            let inside = inside.clone();
            let reads = Cell::new(0);
            ctx.on_memory_read_mut(CallbackId(1), move |owner, memory| {
                if request.entry == 1 && memory.address() == 0xb000 && !inside.get() {
                    trace.row(("entry", step.get(), "memory"))?;
                    inside.set(true);
                    let result = owner.disassemble_until_control_flow(start);
                    let physical = owner
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    record_result(
                        &trace,
                        step.get(),
                        result,
                        owner.is_thumb(),
                        physical,
                        false,
                    )?;
                    inside.set(false);
                    return trace.row(("exit", step.get()));
                }
                let physical = owner
                    .read_register(&pc, false)?
                    .iter_u64_digits()
                    .next()
                    .unwrap_or(0);
                trace.row((
                    "memory",
                    step.get(),
                    memory.address(),
                    memory.size(),
                    owner.is_thumb(),
                    physical,
                ))?;
                reads.set(reads.get() + 1);
                if request.callback == 3 && reads.get() == 3 {
                    return Err("fetch-stop".into());
                }
                if request.callback == 9 && reads.get() == 17 {
                    return Err("later-fetch-stop".into());
                }
                if request.callback == 11 && reads.get() == 3 {
                    changed.set(true);
                    owner.write_byte(start, 255, false)?;
                    owner.write_byte(start.wrapping_add(3), 255, false)?;
                    trace.row(("mid-patch", step.get(), start, start.wrapping_add(3)))?;
                }
                if changed.get() {
                    return Ok(());
                }
                match request.callback {
                    2 => {
                        changed.set(true);
                        owner.write_byte(memory.address(), 255, false)?;
                        trace.row(("patch", step.get(), memory.address(), 255))?;
                    }
                    4 => {
                        changed.set(true);
                        owner.write_register(&pc, &0x5001u32.into(), false)?;
                        owner.set_thumb(!owner.is_thumb());
                        let physical = owner
                            .read_register(&pc, false)?
                            .iter_u64_digits()
                            .next()
                            .unwrap_or(0);
                        trace.row(("mode", step.get(), owner.is_thumb(), physical))?;
                    }
                    7 | 12 => {
                        changed.set(true);
                        trace.row(("nested-enter", step.get()))?;
                        let result = if request.callback == 7 {
                            owner
                                .disassemble_memory(0xa000, 1)
                                .map(|values| BasicBlock::from_instructions(&values))
                        } else {
                            owner.disassemble_until_control_flow(0xa000)
                        };
                        let physical = owner
                            .read_register(&pc, false)?
                            .iter_u64_digits()
                            .next()
                            .unwrap_or(0);
                        record_result(
                            &trace,
                            step.get(),
                            result,
                            owner.is_thumb(),
                            physical,
                            true,
                        )?;
                        trace.row(("nested-exit", step.get()))?;
                    }
                    8 => {
                        changed.set(true);
                        owner.clear_memory(&MemoryAccess::new(start, 32)?)?;
                        trace.row(("clear", step.get(), start, 32))?;
                    }
                    10 => {
                        changed.set(true);
                        memory.set_address(0xa000);
                        trace.row(("descriptor", step.get(), memory.address(), memory.size()))?;
                    }
                    _ => {}
                }
                Ok(())
            });
        }
        if (request.callback != 0 || request.entry == 2)
            && let (Some(pc), Some(reg)) = (pc.clone(), reg.clone())
        {
            let trace = trace.clone();
            let step = step.clone();
            ctx.on_register_read(CallbackId(2), move |owner, value| {
                if request.entry == 2 && value.get_id() == reg.get_id() && !inside.get() {
                    trace.row(("entry", step.get(), "register"))?;
                    inside.set(true);
                    let result = owner.disassemble_until_control_flow(start);
                    let physical = owner
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    record_result(
                        &trace,
                        step.get(),
                        result,
                        owner.is_thumb(),
                        physical,
                        false,
                    )?;
                    inside.set(false);
                    return trace.row(("exit", step.get()));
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
                if !changed.get() && matches!(request.callback, 5 | 6) {
                    changed.set(true);
                    owner.write_register(&pc, &0x5001u32.into(), false)?;
                    owner.set_thumb(!owner.is_thumb());
                    let physical = owner
                        .read_register(&pc, false)?
                        .iter_u64_digits()
                        .next()
                        .unwrap_or(0);
                    trace.row(("mode", step.get(), owner.is_thumb(), physical))?;
                    if request.callback == 6 {
                        return Err("pc-stop".into());
                    }
                }
                Ok(())
            });
        }
        Ok(Self {
            ctx,
            request,
            trace,
            step,
            pc,
            reg,
            start,
        })
    }

    fn physical(&mut self) -> Result<u64, String> {
        self.pc
            .as_ref()
            .map(|pc| self.ctx.read_register(pc, false))
            .transpose()
            .map(|value| {
                value
                    .unwrap_or_default()
                    .iter_u64_digits()
                    .next()
                    .unwrap_or(0)
            })
    }

    fn state(&mut self) -> Result<(), String> {
        let physical = self.physical()?;
        self.trace
            .row(("state", self.step.get(), self.ctx.is_thumb(), physical))?;
        if self.request.arch != 3 {
            let values = (0..32)
                .map(|i| {
                    let address = self.start.wrapping_add(i);
                    Ok((
                        address,
                        self.ctx
                            .is_memory_defined(&MemoryAccess::new(address, 1)?)?,
                        self.ctx.read_byte(address, false)?,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            self.trace.row(("memory-state", self.step.get(), values))?;
        }
        Ok(())
    }

    fn run(mut self) -> Result<String, String> {
        for step in 0..2 {
            self.step.set(step);
            self.state()?;
            if self.request.arch != 3 && self.request.entry == 1 {
                self.ctx.read_byte(0xb000, true)?;
            } else if let Some(reg) = &self.reg
                && self.request.entry == 2
            {
                self.ctx.read_register(reg, true)?;
            } else {
                let result = self.ctx.disassemble_until_control_flow(self.start);
                let physical = self.physical()?;
                record_result(
                    &self.trace,
                    step,
                    result,
                    self.ctx.is_thumb(),
                    physical,
                    false,
                )?;
            }
            if self.request.arch != 3 {
                let opcode = bytes(if self.request.arch == 2 {
                    "1f2003d5"
                } else if self.ctx.is_thumb() {
                    "0020"
                } else {
                    "00f020e3"
                })?;
                let mut probe = Instruction::at(0xc000, &opcode)?;
                match self.ctx.disassemble(&mut probe) {
                    Ok(()) => self.trace.row(("probe-status", step, true, ""))?,
                    Err(error) => self.trace.row(("probe-status", step, false, error))?,
                }
                let physical = self.physical()?;
                self.trace.row((
                    "probe",
                    step,
                    snapshot(&probe, self.ctx.is_thumb(), physical)?,
                ))?;
            }
            self.state()?;
        }
        Ok(format!("[{}]", self.trace.0.borrow().join(",")))
    }
}

/// Execute strict JSON through real Context APIs, returning ordered defined native fields.
/// Invalid transport returns its recorded string; internal fixture failures return Err.
pub fn scenario(request: String) -> Result<String, String> {
    let Some(request) = parse(&request) else {
        return Ok(INVALID.into());
    };
    Fixture::new(request)?.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observe(program: u32, address: u32, callback: u32) -> Result<Vec<Value>, String> {
        serde_json::from_str(&scenario(
            json!({"arch":"aarch64","program":program,"address":address,
                "callback":callback,"entry":0})
            .to_string(),
        )?)
        .map_err(|error| error.to_string())
    }

    #[test]
    fn strict_types_and_last_duplicate_match_python_json() -> Result<(), String> {
        let base = r#"{"arch":"thumb","program":14,"address":0,"callback":0,"entry":0}"#;
        for token in ["true", "false", "0.0", "NaN", "Infinity", "[]", "{}"] {
            assert_eq!(
                scenario(base.replace("\"address\":0", &format!("\"address\":{token}")))?,
                INVALID
            );
        }
        assert_eq!(
            scenario(base.replace("\"address\":0", "\"address\":NaN,\"address\":-0"))?,
            scenario(base.into())?,
        );
        Ok(())
    }

    #[test]
    fn control_only_return_keeps_block_display_and_full_terminal_fetch() -> Result<(), String> {
        let rows = observe(13, 0, 1)?;
        let first: Vec<_> = rows
            .iter()
            .filter(|row| row[0] == "instruction" && row[1] == 0)
            .collect();
        assert_eq!(first.len(), 2);
        assert_eq!(first[1][2]["text"], "ret");
        assert_eq!(first[1][2]["control"], true);
        assert_eq!(first[1][2]["branch"], false);
        assert!(first[1][2].get("thumb").is_none());
        assert_eq!(
            rows.iter()
                .filter(|row| row[0] == "memory" && row[1] == 0)
                .count(),
            32
        );
        let block = rows
            .iter()
            .find(|row| row[0] == "block" && row[1] == 0)
            .ok_or("Missing block")?;
        assert_eq!(block[3], "0x1000: nop\n0x1004: ret");
        Ok(())
    }

    #[test]
    fn zero_pc_label_does_not_rebase_the_following_return() -> Result<(), String> {
        let rows = observe(13, 1, 0)?;
        let items: Vec<_> = rows
            .iter()
            .filter(|row| row[0] == "instruction" && row[1] == 0)
            .collect();
        assert_eq!(items[0][2]["address"], "16384");
        assert_eq!(items[1][2]["address"], "4");
        assert_eq!(items[0][2]["pc"], "16384");
        Ok(())
    }
}
