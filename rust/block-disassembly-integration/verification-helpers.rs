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

