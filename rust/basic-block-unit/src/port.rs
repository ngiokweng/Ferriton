//! Native-shaped BasicBlock observations through the shared binding-free value type.
#![forbid(unsafe_code)]

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext};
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

const INVALID: &str = "\"invalid request\"";
const ADDRESSES: [u64; 6] = [0x1000, 0, u64::MAX - 1, 0xffffffff, 0x100000000, u64::MAX];
const SIZES: [u32; 7] = [0, 1, 2, 4, 16, 17, u32::MAX];

#[derive(Clone, Copy)]
struct Request {
    arch: u32,
    address: u32,
    size: u32,
    construction: u32,
    operation: u32,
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
            address: integer("address")?,
            size: integer("size")?,
            construction: integer("construction")?,
            operation: integer("operation")?,
        };
        (value.address < 6 && value.size < 7 && value.construction < 2 && value.operation < 13)
            .then_some(value)
    })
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
    anchor: &NodeHandle,
    held: &ExpressionHandle,
) -> Result<Snapshot, String> {
    let expressions = value
        .expressions()
        .iter()
        .map(|expression| {
            let root = expression.root()?;
            Ok(json!([
                expression.ptr_eq(held),
                root.ptr_eq(anchor),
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
        loads: effects(value.loads(), Some(anchor), memory),
        stores: effects(value.stores(), Some(anchor), memory),
        reads: effects(value.reads(), Some(anchor), register),
        writes: effects(value.writes(), Some(anchor), register),
        immediates: effects(value.immediates(), Some(anchor), immediate),
        undefined: value.undefined_registers().map(register).collect(),
        expressions,
    })
}

struct Recorder {
    ctx: ArmContext,
    anchor: NodeHandle,
    expression: ExpressionHandle,
    step: u32,
    rows: Vec<String>,
}

impl Recorder {
    fn new(arch: u32) -> Result<(Self, Instruction), String> {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(if arch == 2 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        });
        let pc = ctx.register("pc")?;
        let reg = ctx.register(if arch == 2 { "x0" } else { "r0" })?;
        ctx.write_register(&pc, &0x4000u32.into(), false)?;
        ctx.set_thumb(arch == 1);
        let mut seed = Instruction::default();
        seed.set_opcode(&std::array::from_fn::<_, 16, _>(|i| 0xa0 + i as u8))?;
        seed.set_architecture(1);
        seed.set_thread_id(37);
        seed.set_instruction_type(123);
        seed.set_prefix(1);
        seed.set_condition(2);
        seed.set_disassembly("seed".into());
        seed.set_branch(true);
        seed.set_control_flow(true);
        seed.set_condition_taken(true);
        seed.set_taint(true);
        seed.set_thumb(true);
        seed.set_write_back(true);
        seed.set_update_flag(true);
        let immediate = Immediate::new(7, 1)?;
        seed.operands_mut()
            .push(OperandWrapper::from_immediate(&immediate));
        let anchor = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
        let mem = MemoryAccess::new(0x9000, 1)?;
        seed.loads_mut().insert(&mem, Some(&anchor));
        seed.stores_mut().insert(&mem, Some(&anchor));
        seed.reads_mut().insert(&reg, Some(&anchor));
        seed.writes_mut().insert(&reg, Some(&anchor));
        seed.immediates_mut().insert(&immediate, Some(&anchor));
        seed.set_undefined_register(&reg);
        let expression = ctx.new_expression(Some(&anchor), "keep".into())?;
        seed.add_symbolic_expression(Some(&expression))?;
        Ok((
            Self {
                ctx,
                anchor,
                expression,
                step: 0,
                rows: Vec::new(),
            },
            seed,
        ))
    }
    fn row(&mut self, row: impl Serialize) -> Result<(), String> {
        self.rows
            .push(serde_json::to_string(&row).map_err(|error| error.to_string())?);
        Ok(())
    }
    fn instruction(&mut self, label: &str, value: &Instruction) -> Result<(), String> {
        let state = snapshot(
            value,
            self.ctx.is_thumb(),
            0x4000,
            &self.anchor,
            &self.expression,
        )?;
        self.row((label, self.step, state))
    }
    fn show(&mut self, label: &str, block: &BasicBlock) -> Result<(), String> {
        let text = block.to_string();
        let first = block
            .first_address()
            .map(|v| v.to_string())
            .unwrap_or_else(|error| error);
        let last = block
            .last_address()
            .map(|v| v.to_string())
            .unwrap_or_else(|error| error);
        self.row((
            "block",
            self.step,
            label,
            block.size(),
            first,
            last,
            &text,
            &text,
        ))?;
        for value in block.instructions() {
            self.instruction("item", value)?;
        }
        self.step += 1;
        Ok(())
    }
    fn thumbs(&mut self, label: &str, block: &BasicBlock, limit: usize) -> Result<(), String> {
        for (i, instruction) in block.instructions().iter().take(limit).enumerate() {
            self.row(("thumb", self.step, label, i, instruction.is_thumb()))?;
        }
        Ok(())
    }
    fn remove(&mut self, block: &mut BasicBlock, position: u32) -> Result<(), String> {
        self.row(("remove", self.step, position, block.remove(position)))
    }
}

fn edit(block: &mut BasicBlock, start: u64) -> Result<(), String> {
    let first = block
        .instructions_mut()
        .first_mut()
        .ok_or("missing seeded instruction")?;
    first.set_address(start.wrapping_add(0x55));
    first.set_size(3);
    first.set_disassembly("edited".into());
    first.operands_mut()[0].immediate_mut().set_value(9, 1)
}

fn execute(request: Request) -> Result<String, String> {
    let start = ADDRESSES[request.address as usize];
    let (mut trace, seed) = Recorder::new(request.arch)?;
    let mut sources = Vec::new();
    for (i, (offset, text)) in [(0u64, "seed-0"), (0x123, "種子"), (0x21, "seed-2")]
        .into_iter()
        .enumerate()
    {
        let mut value = seed.clone();
        value.set_address(start.wrapping_add(offset));
        value.set_size(SIZES[(request.size as usize + i) % SIZES.len()]);
        value.set_disassembly(text.into());
        value.set_thumb(i % 2 == 0);
        trace.step = i as u32;
        trace.instruction("source", &value)?;
        sources.push(value);
    }
    trace.step = 3;
    let mut block = if request.construction == 0 {
        BasicBlock::from_instructions(&sources)
    } else {
        let mut value = BasicBlock::new();
        for source in &sources {
            value.add(source);
        }
        value
    };
    let mut other = BasicBlock::new();
    trace.show("base", &block)?;
    match request.operation {
        0 => trace.show("empty", &other)?,
        1 => {
            for position in [1, u32::MAX, 0, 0, 0] {
                trace.remove(&mut block, position)?;
                trace.show("removed", &block)?;
            }
        }
        2 => {
            let copied = block.clone();
            edit(&mut block, start)?;
            trace.show("edited", &block)?;
            trace.show("copied", &copied)?;
        }
        3 => {
            other.instructions_mut().reserve(8);
            for i in 0..4 {
                let mut value = Instruction::default();
                value.assign_from(&sources[i % 3]);
                value.set_thumb(i % 2 != 0);
                other.instructions_mut().push(value);
            }
            trace.thumbs("assignment-before", &other, usize::MAX)?;
            other.assign_from(&block);
            trace.thumbs("assignment-after", &other, usize::MAX)?;
            trace.show("assigned", &other)?;
            edit(&mut block, start)?;
            trace.show("edited", &block)?;
            trace.show("independent", &other)?;
        }
        4 => {
            edit(&mut block, start)?;
            trace.show("edited", &block)?;
            block.instructions_mut().remove(0);
            trace.show("erased", &block)?;
            block.instructions_mut().insert(0, sources[2].clone());
            trace.show("inserted", &block)?;
            block.instructions_mut().clear();
            trace.show("cleared", &block)?;
        }
        5 => {
            // Borrowing requires a local snapshot for native member-alias add.
            let source = block.instructions()[0].clone();
            block.add(&source);
            trace.show("alias-front", &block)?;
            let source = block
                .instructions()
                .last()
                .ok_or("missing alias source")?
                .clone();
            block.add(&source);
            trace.show("alias-back", &block)?;
        }
        6 => {
            for (i, value) in block.instructions_mut().iter_mut().enumerate() {
                value.set_thumb(i % 2 == 0);
            }
            trace.thumbs("self-before", &block, usize::MAX)?;
            // Native self-assignment is a no-op; safe Rust excludes simultaneous aliases.
            trace.thumbs("self-after", &block, usize::MAX)?;
            trace.show("self-assigned", &block)?;
            trace.remove(&mut block, 0)?;
            trace.thumbs("erase-after", &block, usize::MAX)?;
            trace.show("removed", &block)?;
        }
        7 => {
            other.assign_from(&block);
            trace.expression.set_comment("共有".into());
            trace.show("shared-source", &block)?;
            trace.show("shared-copy", &other)?;
        }
        8 => {
            other.instructions_mut().push(Instruction::default());
            trace.show("default", &other)?;
            trace.thumbs("default", &other, usize::MAX)?;
            other.add(&sources[0]);
            trace.show("after-default", &other)?;
        }
        9..=11 => {
            let count = match request.operation {
                9 => 3,
                10 => 2,
                _ => 1,
            };
            other
                .instructions_mut()
                .reserve(if request.operation == 11 { 1 } else { 8 });
            for i in 0..count {
                let mut value = Instruction::default();
                value.set_thumb(i % 2 != 0);
                other.instructions_mut().push(value);
            }
            trace.thumbs("assignment-before", &other, usize::MAX)?;
            other.assign_from(&block);
            if request.operation != 11 {
                trace.thumbs("assignment-after", &other, count)?;
            }
            trace.show("assigned", &other)?;
        }
        _ => {
            for (i, value) in block.instructions_mut().iter_mut().enumerate() {
                value.set_thumb(i % 2 == 0);
            }
            for position in [1, 1, 0] {
                trace.remove(&mut block, position)?;
                trace.thumbs("erase-after", &block, usize::MAX)?;
                trace.show("removed", &block)?;
            }
        }
    }
    Ok(format!("[{}]", trace.rows.join(",")))
}

/// Observe strict fixture JSON through BasicBlock; return invalid transport text or a fixture error.
pub fn scenario(request: String) -> Result<String, String> {
    match parse(&request) {
        Some(request) => execute(request),
        None => Ok(INVALID.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_transport_rejects_booleans_floats_and_unknown_fields() -> Result<(), String> {
        for request in [
            "null",
            r#"{"arch":"thumb","address":0,"size":0,"construction":0,"operation":true}"#,
            r#"{"arch":"thumb","address":0,"size":0.0,"construction":0,"operation":0}"#,
            r#"{"arch":"thumb","address":0,"size":0,"construction":0,"other":0}"#,
        ] {
            assert_eq!(scenario(request.into())?, INVALID);
        }
        Ok(())
    }
    #[test]
    fn wrapping_full_width_metadata_and_assigned_thumb_are_observed() -> Result<(), String> {
        let text = scenario(
            r#"{"arch":"thumb","address":5,"size":6,"construction":1,"operation":3}"#.into(),
        )?;
        let rows: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        assert_eq!(rows[0][2]["size"], u32::MAX);
        assert_eq!(rows[0][2]["next"], (u64::from(u32::MAX) - 1).to_string());
        assert!(text.contains("assignment-after"));
        Ok(())
    }
}
