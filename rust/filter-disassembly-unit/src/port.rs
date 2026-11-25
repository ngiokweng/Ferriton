//! Defined mutable-filter observations through actual owning and scoped Context APIs.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackContext, CallbackId};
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
    filter: u32,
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
            callback: integer("callback")?,
            entry: integer("entry")?,
            filter: integer("filter")?,
        };
        (value.program < 17
            && value.address < 5
            && value.callback < 13
            && value.entry < 5
            && value.filter < 24)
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

fn physical(owner: &mut CallbackContext<'_>, pc: &Register) -> Result<u64, String> {
    Ok(owner
        .read_register(pc, false)?
        .iter_u64_digits()
        .next()
        .unwrap_or(0))
}

fn make_filter(
    request: Request,
    trace: Trace,
    step: u32,
    pc: Register,
    start: u64,
) -> impl FnMut(&mut CallbackContext<'_>, &mut Vec<Instruction>) -> Result<bool, String> {
    let mut calls = 0u32;
    move |owner, values| {
        calls += 1;
        trace.row(("filter-enter", step, calls, values.len()))?;
        for value in values.iter() {
            trace.row((
                "filter-before",
                step,
                snapshot(value, owner.is_thumb(), physical(owner, &pc)?)?,
            ))?;
        }
        let mut stop = false;
        match request.filter {
            0 => stop = true,
            2 => stop = calls >= 2,
            3 => stop = values.last().is_some_and(Instruction::is_control_flow),
            4 | 5 => {
                values.clear();
                stop = request.filter == 4;
            }
            6 => {
                if values.len() > 1 {
                    values.remove(0);
                }
                stop = calls >= 3;
            }
            7 => {
                values
                    .last_mut()
                    .ok_or("Missing appended instruction")?
                    .set_address(0x9000 + u64::from(calls));
                stop = calls >= 3;
            }
            8 | 21 => {
                values
                    .last_mut()
                    .ok_or("Missing appended instruction")?
                    .set_size(if request.filter == 8 { 0 } else { u32::MAX });
                stop = calls >= 3;
            }
            9 => {
                let copy = values.last().ok_or("Missing appended instruction")?.clone();
                values.push(copy);
                stop = true;
            }
            10 => {
                values.reverse();
                stop = calls >= 3;
            }
            11 | 19 if request.filter == 11 || calls == 2 => {
                if request.filter == 19 {
                    owner.write_register(&pc, &0x6001u32.into(), false)?;
                    trace.row(("filter-pc", step, owner.is_thumb(), physical(owner, &pc)?))?;
                }
                trace.row(("filter-throw", step, calls))?;
                return Err(if request.filter == 11 {
                    "filter-stop"
                } else {
                    "later-filter-stop"
                }
                .into());
            }
            12 => {
                owner.clear_memory(&MemoryAccess::new(start, 32)?)?;
                trace.row(("filter-clear", step, start, 32))?;
            }
            13 => {
                if calls == 1 {
                    owner.write_register(&pc, &0x5001u32.into(), false)?;
                    owner.set_thumb(!owner.is_thumb());
                    trace.row(("filter-mode", step, owner.is_thumb(), physical(owner, &pc)?))?;
                }
                stop = calls >= 2;
            }
            14 | 15 | 23 => {
                if calls == 1 {
                    trace.row(("filter-nested-enter", step))?;
                    let nested = match request.filter {
                        14 => owner
                            .disassemble_memory(0xa000, 1)
                            .map(|values| BasicBlock::from_instructions(&values)),
                        15 => owner.disassemble_until_control_flow(0xa000),
                        _ => owner.disassemble_with_filter(
                            0xa000,
                            Some(
                                &mut |_: &mut CallbackContext<'_>, _: &mut Vec<Instruction>| {
                                    Ok(true)
                                },
                            ),
                        ),
                    };
                    match nested {
                        Ok(block) => {
                            trace.row(("filter-nested-result", step, true, block.size(), ""))?;
                            for value in block.instructions() {
                                trace.row((
                                    "filter-nested-instruction",
                                    step,
                                    snapshot(value, owner.is_thumb(), physical(owner, &pc)?)?,
                                ))?;
                            }
                        }
                        Err(error) => trace.row(("filter-nested-result", step, false, 0, error))?,
                    }
                    trace.row(("filter-nested-exit", step))?;
                }
                stop = calls >= 2;
            }
            17 => {
                values.pop();
            }
            18 => {
                let mut copy = values.last().ok_or("Missing appended instruction")?.clone();
                copy.set_address(0x7777);
                copy.set_size(1);
                values.clear();
                values.push(copy);
                stop = true;
            }
            20 => stop = values.len() >= 3,
            22 => {
                values
                    .last_mut()
                    .ok_or("Missing appended instruction")?
                    .set_thumb(true);
                trace.row(("filter-thumb-written", step, true))?;
                stop = true;
            }
            _ => {}
        }
        for value in values.iter() {
            trace.row((
                "filter-after",
                step,
                snapshot(value, owner.is_thumb(), physical(owner, &pc)?)?,
            ))?;
        }
        trace.row(("filter-return", step, calls, stop, values.len()))?;
        Ok(stop)
    }
}

fn decode_filtered(
    owner: &mut CallbackContext<'_>,
    request: Request,
    trace: Trace,
    step: u32,
    pc: Register,
    start: u64,
) -> Result<BasicBlock, String> {
    let mut filter = make_filter(request, trace, step, pc, start);
    owner.disassemble_with_filter(start, (request.filter != 16).then_some(&mut filter))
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
        if (request.callback != 0 || matches!(request.entry, 1 | 3))
            && let Some(pc) = pc.clone()
        {
            let trace = trace.clone();
            let step = step.clone();
            let changed = changed.clone();
            let inside = inside.clone();
            let reads = Cell::new(0);
            ctx.on_memory_read_mut(CallbackId(1), move |owner, memory| {
                if matches!(request.entry, 1 | 3) && memory.address() == 0xb000 && !inside.get() {
                    trace.row(("entry", step.get(), "memory"))?;
                    inside.set(true);
                    let result = decode_filtered(
                        owner,
                        request,
                        trace.clone(),
                        step.get(),
                        pc.clone(),
                        start,
                    );
                    let escaped = result.as_ref().err().cloned();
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
                    if request.entry >= 3
                        && let Some(error) = escaped
                    {
                        return Err(error);
                    }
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
                        let result = owner
                            .disassemble_memory(0xa000, 1)
                            .map(|values| BasicBlock::from_instructions(&values));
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
        if (request.callback != 0 || matches!(request.entry, 2 | 4))
            && let (Some(pc), Some(reg)) = (pc.clone(), reg.clone())
        {
            let trace = trace.clone();
            let step = step.clone();
            ctx.on_register_read(CallbackId(2), move |owner, value| {
                if matches!(request.entry, 2 | 4) && value.get_id() == reg.get_id() && !inside.get()
                {
                    trace.row(("entry", step.get(), "register"))?;
                    inside.set(true);
                    let result = decode_filtered(
                        owner,
                        request,
                        trace.clone(),
                        step.get(),
                        pc.clone(),
                        start,
                    );
                    let escaped = result.as_ref().err().cloned();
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
                    if request.entry >= 3
                        && let Some(error) = escaped
                    {
                        return Err(error);
                    }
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
            let entered = if self.request.arch != 3
                && (self.request.entry == 1 || self.request.entry == 3 && step == 0)
            {
                self.ctx.read_byte(0xb000, true).map(|_| ())
            } else if let Some(reg) = &self.reg
                && (self.request.entry == 2 || self.request.entry == 4 && step == 0)
            {
                self.ctx.read_register(reg, true).map(|_| ())
            } else {
                let mut filter = make_filter(
                    self.request,
                    self.trace.clone(),
                    step,
                    self.pc.clone().unwrap_or_default(),
                    self.start,
                );
                let result = self.ctx.disassemble_with_filter(
                    self.start,
                    (self.request.filter != 16).then_some(&mut filter),
                );
                let physical = self.physical()?;
                record_result(
                    &self.trace,
                    step,
                    result,
                    self.ctx.is_thumb(),
                    physical,
                    false,
                )?;
                Ok(())
            };
            if let Err(error) = entered {
                self.trace.row(("entry-error", step, error))?;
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

    fn observe(filter: u32, entry: u32) -> Result<Vec<Value>, String> {
        serde_json::from_str(&scenario(
            json!({"arch":"aarch64","program":0,"address":1,
            "callback":1,"entry":entry,"filter":filter})
            .to_string(),
        )?)
        .map_err(|error| error.to_string())
    }

    #[test]
    fn strict_types_and_duplicate_keys_follow_python_json() -> Result<(), String> {
        let base = r#"{"arch":"thumb","program":0,"address":0,"callback":0,"entry":0,"filter":0}"#;
        for key in ["address", "filter", "entry"] {
            for token in ["true", "false", "0.0", "NaN", "Infinity", "[]", "{}"] {
                assert_eq!(
                    scenario(base.replace(&format!("\"{key}\":0"), &format!("\"{key}\":{token}")))?,
                    INVALID
                );
            }
        }
        assert_eq!(
            scenario(base.replace("\"filter\":0", "\"filter\":NaN,\"filter\":-0"))?,
            scenario(base.into())?
        );
        Ok(())
    }

    #[test]
    fn edited_maximum_sizes_preserve_zero_cursor_progression() -> Result<(), String> {
        let rows = observe(21, 0)?;
        let values: Vec<_> = rows
            .iter()
            .filter(|row| row[0] == "instruction" && row[1] == 0)
            .collect();
        assert_eq!(values.len(), 3);
        for (value, address) in values.iter().zip([16384, 4, 8]) {
            assert_eq!(value[2]["address"], address.to_string());
            assert_eq!(value[2]["size"], u32::MAX);
            assert!(value[2].get("thumb").is_none());
        }
        Ok(())
    }

    #[test]
    fn escaping_filter_errors_suppress_only_the_active_entry_kind() -> Result<(), String> {
        for (entry, expected) in [(0, 16), (3, 0)] {
            let rows = observe(11, entry)?;
            for step in 0..2 {
                assert_eq!(
                    rows.iter()
                        .filter(|row| row[0] == "memory" && row[1] == step)
                        .count(),
                    expected
                );
                assert!(
                    rows.iter()
                        .any(|row| row[0] == "result" && row[1] == step && row[4] == "filter-stop")
                );
            }
            assert_eq!(
                rows.iter().filter(|row| row[0] == "entry-error").count(),
                usize::from(entry == 3)
            );
        }
        Ok(())
    }
}
