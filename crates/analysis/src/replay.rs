//! Streaming recorded-state validation and AArch64 execution through Ferriton.

use super::{models, symbolic::SymbolicObserver};
use crate::request::RunSettings;
use ferriton::ast::OperandType;
use ferriton::context::CallbackId;
use ferriton::values::{Register, RegisterId};
use ferriton::{
    ArmContext, CallbackContext, ExecutionFault, Instruction, InstructionHandle, MemoryAccess,
};
use num_bigint::BigUint;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    fs::File,
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

pub(crate) const MAX_LINE: usize = 4 * 1024 * 1024;

/// Cancellation and deadline shared by every stage of one replay.
#[derive(Clone, Copy)]
pub(crate) struct ReplayControl<'a> {
    cancelled: &'a AtomicBool,
    deadline: Instant,
}

/// Keep one instruction's observations paired with its bytes and continuation.
#[derive(Clone, Copy)]
struct ReplayInstruction<'a> {
    row: &'a Value,
    transitions: &'a [Transition],
    code: &'a [u8],
    next: &'a Value,
}

pub(super) fn failure(code: &str, message: impl std::fmt::Display) -> String {
    format!("{code}: {message}")
}

/// Parse a recorded unsigned integer without truncating register or vector values.
pub(super) fn number(value: &Value) -> Result<BigUint, String> {
    let text = value
        .as_str()
        .ok_or_else(|| failure("invalid_number", "expected unsigned decimal or hex text"))?;
    let (digits, radix) = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .map_or((text, 10), |hex| (hex, 16));
    if digits.is_empty()
        || !digits.bytes().all(|byte| {
            if radix == 16 {
                byte.is_ascii_hexdigit()
            } else {
                byte.is_ascii_digit()
            }
        })
    {
        return Err(failure(
            "invalid_number",
            "expected unsigned decimal or hex text",
        ));
    }
    BigUint::parse_bytes(digits.as_bytes(), radix).ok_or_else(|| failure("invalid_number", text))
}

pub(super) fn address(value: &Value) -> Result<u64, String> {
    let text = value
        .as_str()
        .ok_or_else(|| failure("invalid_address", "address must be hex text"))?;
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .ok_or_else(|| failure("invalid_address", "address must be hex text"))?;
    u64::from_str_radix(digits, 16).map_err(|_| failure("invalid_address", "address exceeds u64"))
}

fn canonical_id(value: &Value) -> Result<u64, String> {
    let text = value
        .as_str()
        .ok_or_else(|| failure("execution_id", "expected canonical decimal text"))?;
    let id = text
        .parse::<u64>()
        .map_err(|_| failure("execution_id", "expected canonical decimal text"))?;
    if text != id.to_string() {
        return Err(failure("execution_id", "expected canonical decimal text"));
    }
    Ok(id)
}

fn bytes(value: &Value) -> Result<Vec<u8>, String> {
    let text = value
        .as_str()
        .ok_or_else(|| failure("missing_memory_value", "missing observed bytes"))?;
    if text.len() % 2 != 0 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(failure(
            "invalid_memory_event",
            "expected hexadecimal byte pairs",
        ));
    }
    (0..text.len())
        .step_by(2)
        .map(|offset| {
            u8::from_str_radix(&text[offset..offset + 2], 16)
                .map_err(|_| failure("invalid_memory_event", "invalid byte"))
        })
        .collect()
}

fn decode(raw: &[u8]) -> Result<Value, String> {
    crate::wire::decode(raw).map_err(|error| failure("invalid_json", error))
}

fn require_fields(row: &Value, fields: &[&str]) -> Result<(), String> {
    let object = row
        .as_object()
        .ok_or_else(|| failure("invalid_record", "record must be an object"))?;
    for field in fields {
        if !object.contains_key(*field) {
            return Err(failure("invalid_record", format!("missing {field}")));
        }
    }
    Ok(())
}

fn validate_events(events: &Value) -> Result<(), String> {
    let events = events
        .as_array()
        .ok_or_else(|| failure("invalid_record", "memoryEvents must be an array"))?;
    for event in events {
        let size = event["declaredSize"]
            .as_u64()
            .filter(|size| *size > 0)
            .ok_or_else(|| failure("invalid_memory_event", "invalid memory size"))?;
        if !matches!(event["direction"].as_str(), Some("Read" | "Write"))
            || !event["diagnostics"].is_array()
            || event["sourceLine"].as_u64().is_none_or(|line| line == 0)
            || !event["rawHeader"].is_string()
            || !event["rawDump"].is_string()
        {
            return Err(failure(
                "invalid_memory_event",
                "invalid memory evidence fields",
            ));
        }
        if !event["address"].is_null() {
            let start = address(&event["address"])?;
            if u128::from(start) + u128::from(size) > 1u128 << 64 {
                return Err(failure("invalid_memory_event", "memory range wraps"));
            }
        }
        if !event["observedBytes"].is_null() && bytes(&event["observedBytes"])?.len() as u64 > size
        {
            return Err(failure(
                "invalid_memory_event",
                "observed bytes exceed declared range",
            ));
        }
    }
    Ok(())
}

fn identity(row: &Value) -> Value {
    json!({"executionId":row["executionId"],"sourceLine":row["sourceLine"],"absoluteAddress":row["absoluteAddress"]})
}

/// Coalesce byte membership in address order into the result's lossless ranges.
pub(super) fn ranges(values: impl IntoIterator<Item = u64>) -> Vec<Value> {
    let values: BTreeSet<_> = values.into_iter().collect();
    let mut result = Vec::new();
    let mut current: Option<(u64, u64)> = None;
    for value in values {
        if let Some((start, end)) = current {
            if end.checked_add(1) == Some(value) {
                current = Some((start, value));
            } else {
                result.push(json!({"address":format!("0x{start:x}"),"size":end-start+1}));
                current = Some((value, value));
            }
        } else {
            current = Some((value, value));
        }
    }
    if let Some((start, end)) = current {
        result.push(json!({"address":format!("0x{start:x}"),"size":end-start+1}));
    }
    result
}

/// Resolve logger aliases, including the packed NZCV observation.
pub(super) fn register_values(
    ctx: &ArmContext,
    name: &str,
    value: &Value,
) -> Result<Vec<(Register, BigUint)>, String> {
    let name = name.to_ascii_lowercase();
    let value = number(value)?;
    if matches!(name.as_str(), "nzcv" | "pstate" | "cpsr") {
        if value.bits() > 32 {
            return Err(failure("number_overflow", "NZCV exceeds 32 bits"));
        }
        return ["n", "z", "c", "v"]
            .into_iter()
            .zip([31usize, 30, 29, 28])
            .map(|(name, bit)| Ok((ctx.register(name)?, (&value >> bit) & BigUint::from(1u8))))
            .collect();
    }
    let name = match name.as_str() {
        "lr" => "x30".to_owned(),
        "fp" => "x29".to_owned(),
        _ if name.starts_with('v') && name[1..].parse::<u32>().is_ok() => {
            format!("q{}", &name[1..])
        }
        _ => name,
    };
    let register = ctx
        .register(&name)
        .map_err(|error| failure("unknown_register", error))?;
    if value.bits() > u64::from(register.get_bit_size()) {
        return Err(failure(
            "number_overflow",
            format!("{} exceeds register width", register.get_name()),
        ));
    }
    Ok(vec![(register, value)])
}

#[derive(Clone)]
struct Transition {
    register: Register,
    before: BigUint,
    after: BigUint,
}

fn transitions(ctx: &ArmContext, row: &Value) -> Result<Vec<Transition>, String> {
    let rows = row
        .as_array()
        .ok_or_else(|| failure("invalid_record", "registerTransitions must be an array"))?;
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for row in rows {
        let name = row["register"]
            .as_str()
            .ok_or_else(|| failure("invalid_record", "missing transition register"))?;
        if !seen.insert(name) {
            return Err(failure("invalid_record", "duplicate transition register"));
        }
        let before = register_values(ctx, name, &row["before"])?;
        let after = register_values(ctx, name, &row["after"])?;
        result.extend(
            before
                .into_iter()
                .zip(after)
                .map(|((register, before), (_, after))| Transition {
                    register,
                    before,
                    after,
                }),
        );
    }
    Ok(result)
}

#[derive(Clone)]
struct PendingByte {
    event: usize,
    read: bool,
    value: u8,
}

#[derive(Clone)]
pub(super) struct ReplayState {
    header: Value,
    register_origins: HashMap<u32, Value>,
    pub known_memory: HashSet<u64>,
    zero_initialized_memory: bool,
    known_registers: HashSet<u32>,
    partial_registers: HashMap<u32, u32>,
    unknown_flags: HashSet<u32>,
    unknown_system_registers: HashSet<u32>,
    system_defaults_valid: bool,
    pending: BTreeMap<u64, VecDeque<PendingByte>>,
    events: Vec<Value>,
    read_taint: Vec<HashSet<u64>>,
    callback_failure: Option<String>,
    attempted_writes: Vec<(u64, u32)>,
    native_instruction: Option<InstructionHandle>,
    native_completed: bool,
    reconciliations: BTreeSet<String>,
    pub applying: bool,
    memory_invalidation: Option<Value>,
    stale_memory: HashSet<u64>,
    memory_gaps: HashMap<u64, Value>,
    opaque_registers: HashMap<u32, Value>,
    pub(super) observer: Option<Rc<RefCell<SymbolicObserver>>>,
}

impl ReplayState {
    fn system_available(&self, id: u32) -> bool {
        !self.unknown_system_registers.contains(&id)
            && (self.system_defaults_valid || self.known_registers.contains(&id))
    }

    /// Only a replay from the original entry can rely on the virtual zero image.
    fn memory_available(&self, location: u64) -> bool {
        !self.stale_memory.contains(&location)
            && !self.memory_gaps.contains_key(&location)
            && (self.known_memory.contains(&location)
                || self.zero_initialized_memory && self.memory_invalidation.is_none())
    }

    fn prepare(&mut self, events: &Value, allow_partial: bool) -> Result<(), String> {
        self.events = events
            .as_array()
            .ok_or_else(|| failure("invalid_record", "memoryEvents must be an array"))?
            .clone();
        self.pending.clear();
        self.reconciliations.clear();
        self.callback_failure = None;
        self.attempted_writes.clear();
        self.native_instruction = None;
        self.native_completed = false;
        self.read_taint = vec![HashSet::new(); self.events.len()];
        for (event_index, event) in self.events.iter().enumerate() {
            if !event["diagnostics"]
                .as_array()
                .is_some_and(|items| items.is_empty())
            {
                return Err(failure(
                    "input_diagnostics",
                    "memory evidence has diagnostics",
                ));
            }
            let start = if event["address"].is_null() && allow_partial {
                continue;
            } else if event["address"].is_null() {
                return Err(failure(
                    "missing_memory_value",
                    "recorded memory address is unknown",
                ));
            } else {
                address(&event["address"])?
            };
            let size = event["declaredSize"]
                .as_u64()
                .filter(|size| *size > 0)
                .ok_or_else(|| failure("invalid_memory_event", "invalid memory size"))?;
            if u128::from(start) + u128::from(size) > 1u128 << 64 {
                return Err(failure("invalid_memory_event", "memory range wraps"));
            }
            let values = if event["observedBytes"].is_null() && allow_partial {
                Vec::new()
            } else {
                bytes(&event["observedBytes"])?
            };
            if values.len() as u64 != size && !allow_partial {
                return Err(failure("missing_memory_value", "partial observed bytes"));
            }
            let read = match event["direction"].as_str() {
                Some("Read") => true,
                Some("Write") => false,
                _ => return Err(failure("invalid_memory_event", "unknown memory direction")),
            };
            if event["sourceLine"].as_u64().is_none_or(|line| line == 0)
                || !event["rawHeader"].is_string()
                || !event["rawDump"].is_string()
            {
                return Err(failure(
                    "invalid_memory_event",
                    "missing original memory evidence",
                ));
            }
            for (offset, value) in values.into_iter().enumerate() {
                self.pending
                    .entry(start + offset as u64)
                    .or_default()
                    .push_back(PendingByte {
                        event: event_index,
                        read,
                        value,
                    });
            }
        }
        Ok(())
    }
    fn take(
        &mut self,
        start: u64,
        size: u32,
        read: bool,
    ) -> Result<Vec<(u64, Option<PendingByte>)>, String> {
        let mut result = Vec::new();
        for offset in 0..size {
            let location = start
                .checked_add(u64::from(offset))
                .ok_or_else(|| failure("memory_access_mismatch", "native access wraps"))?;
            // Trace exporters may omit ordinary memory accesses. The native CPU's
            // sparse memory is the virtual image for those bytes; only an event
            // that is present can constrain the replay.
            let Some(observations) = self.pending.get_mut(&location) else {
                result.push((location, None));
                continue;
            };
            if observations.front().is_none_or(|byte| byte.read != read) {
                result.push((location, None));
                continue;
            }
            let byte = observations.pop_front().unwrap();
            if observations.is_empty() {
                self.pending.remove(&location);
            }
            result.push((location, Some(byte)));
        }
        Ok(result)
    }
}

fn memory_read(
    state: &Rc<RefCell<ReplayState>>,
    ctx: &mut CallbackContext<'_>,
    memory: &MemoryAccess,
) -> Result<(), String> {
    if state.borrow().applying {
        return Ok(());
    }
    let parts = state
        .borrow_mut()
        .take(memory.address(), memory.size(), true)?;
    for (location, byte) in parts {
        let Some(byte) = byte else {
            let (available, observer, provenance) = {
                let state = state.borrow();
                (
                    state.memory_available(location),
                    state.observer.clone(),
                    state.memory_gaps.get(&location).cloned().unwrap_or_else(|| {
                        if state.memory_invalidation.is_some() {
                            json!({"kind":"observationGap","reason":"unobservedExternalMemory","boundary":state.memory_invalidation})
                        } else {
                            json!({"kind":"observationGap","reason":"unobservedInitialMemory","startingState":state.header["startingState"]})
                        }
                    }),
                )
            };
            if available {
                state.borrow_mut().known_memory.insert(location);
                // A requested taint source still needs an entry node even when
                // its initial concrete value comes from the virtual zero image.
                if let Some(observer) = observer
                    && ctx.is_memory_range_tainted(location, 1)?
                {
                    let value = ctx.read_byte(location, false)?;
                    state.borrow_mut().applying = true;
                    let result = observer
                        .borrow_mut()
                        .memory_read(ctx, location, value, None);
                    state.borrow_mut().applying = false;
                    result?;
                }
            } else {
                if state.borrow_mut().stale_memory.remove(&location) {
                    ctx.concretize_memory(&MemoryAccess::new(location, 1)?)?;
                    state.borrow_mut().known_memory.remove(&location);
                }
                ctx.set_address_taint(location, true)?;
                if let Some(observer) = observer
                    && ctx.symbolic_memory_byte(location)?.is_none()
                {
                    state.borrow_mut().applying = true;
                    let result = observer
                        .borrow_mut()
                        .recorded_memory(ctx, location, None, None, provenance);
                    state.borrow_mut().applying = false;
                    result?;
                }
            }
            continue;
        };
        if state.borrow_mut().stale_memory.remove(&location) {
            ctx.concretize_memory(&MemoryAccess::new(location, 1)?)?;
            state.borrow_mut().known_memory.remove(&location);
        }
        let (known, observer) = {
            let state = state.borrow();
            (
                state.known_memory.contains(&location),
                state.observer.clone(),
            )
        };
        if known {
            let actual = ctx.read_byte(location, false)?;
            if actual != byte.value {
                return Err(failure(
                    "memory_read_mismatch",
                    format!("known memory at {location:#x} differs"),
                ));
            }
        } else {
            // A copied unknown byte already owns a symbolic origin. Updating its
            // variable below keeps that origin; a concrete write would erase it.
            if ctx.symbolic_memory_byte(location)?.is_none() {
                ctx.write_byte(location, byte.value, false)?;
            }
            state.borrow_mut().known_memory.insert(location);
        }
        if ctx.is_memory_range_tainted(location, 1)? {
            state.borrow_mut().read_taint[byte.event].insert(location);
        }
        if let Some(observer) = observer {
            // Attaching the source may rewrite the same physical byte. Those
            // writes initialize symbolic state and consume no recorded W event.
            state.borrow_mut().applying = true;
            let provenance = if !known {
                let mut retained = state.borrow_mut();
                retained.memory_gaps.remove(&location).or_else(|| {
                    retained.memory_invalidation.as_ref().map(|boundary| {
                        if boundary["kind"] == "unmodeledInstruction" {
                            boundary.clone()
                        } else {
                            json!({"kind":"OpaqueCall","boundary":boundary,"policy":"frozen"})
                        }
                    })
                })
            } else {
                None
            };
            let result = if let Some(provenance) = provenance {
                observer.borrow_mut().recorded_memory(
                    ctx,
                    location,
                    Some(byte.value),
                    Some(byte.event),
                    provenance,
                )
            } else {
                observer
                    .borrow_mut()
                    .memory_read(ctx, location, byte.value, Some(byte.event))
            };
            state.borrow_mut().applying = false;
            result?;
        }
    }
    Ok(())
}

fn memory_write(
    state: &Rc<RefCell<ReplayState>>,
    _ctx: &mut CallbackContext<'_>,
    memory: &MemoryAccess,
    value: &BigUint,
) -> Result<(), String> {
    if state.borrow().applying {
        return Ok(());
    }
    let mut actual = value.to_bytes_le();
    // Keep the entire attempted access, including bytes after a rejected observation.
    state
        .borrow_mut()
        .attempted_writes
        .push((memory.address(), memory.size()));
    actual.resize(memory.size() as usize, 0);
    let parts = state
        .borrow_mut()
        .take(memory.address(), memory.size(), false)?;
    for ((location, byte), actual) in parts.into_iter().zip(actual) {
        state.borrow_mut().stale_memory.remove(&location);
        state.borrow_mut().memory_gaps.remove(&location);
        if let Some(byte) = byte
            && actual != byte.value
        {
            return Err(failure(
                "memory_write_mismatch",
                format!("native write at {location:#x} differs"),
            ));
        }
        // Native writes establish the virtual byte even when the logger omitted
        // the corresponding event. A later observed read can still validate it.
        state.borrow_mut().known_memory.insert(location);
    }
    Ok(())
}

/// System state uses the native CPU's model defaults when the exporter omits it.
fn is_defaulted_system_register(register: &Register) -> bool {
    ferriton::aarch64::is_system_register(register.get_id())
}

/// Import an otherwise unrecorded system read from the instruction's observed result.
/// Read-only implementation configuration is learned once; hardware counters can
/// change between reads without a traced MSR instruction.
fn observe_system_read(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    instruction: &Instruction,
    transitions: &[Transition],
    row: &Value,
) -> Result<(), String> {
    if instruction.instruction_type() != 209 || instruction.operands().len() != 2 {
        return Ok(());
    }
    let destination = instruction.operands()[0].register();
    let source = instruction.operands()[1].register();
    let parent = ctx.parent_register(source)?;
    if !is_defaulted_system_register(source)
        || !source.is_mutable()
        || matches!(
            source.get_name().as_str(),
            "nzcv" | "spsr" | "n" | "z" | "c" | "v"
        )
        || state
            .borrow()
            .opaque_registers
            .contains_key(&parent.get_id().0)
        || !state.borrow().system_available(parent.get_id().0)
    {
        return Ok(());
    }
    let encoding =
        u32::from_le_bytes(instruction.opcode_buffer()[..4].try_into().unwrap()) >> 5 & 0xffff;
    if !volatile_system_read(encoding)
        && state.borrow().known_registers.contains(&parent.get_id().0)
    {
        return Ok(());
    }
    let Some(observed) = transitions
        .iter()
        .find(|t| t.register.get_id() == destination.get_id())
    else {
        return Ok(());
    };
    if ctx.read_register(source, false)? != observed.after {
        ctx.write_register(source, &observed.after, false)?;
        let observer = state.borrow().observer.clone();
        if let Some(observer) = observer {
            observer.borrow_mut().system_observation(ctx, source, row)?;
        }
        state
            .borrow_mut()
            .reconciliations
            .insert("systemRegisterObservation".into());
    }
    state.borrow_mut().known_registers.insert(parent.get_id().0);
    Ok(())
}

/// Classify autonomous inputs by architectural encoding, including unnamed register views.
fn volatile_system_read(encoding: u32) -> bool {
    matches!(encoding,
        0xdf01 | 0xdf02 | 0xdf05 | 0xdf06 // Physical/virtual counters and self-synchronized views.
        | 0xdf10 | 0xdf18 | 0xef10 | 0xef18 | 0xe710 | 0xe718 | 0xe720 | 0xe728 | 0xff10 // Timer countdowns.
        | 0xdce8 | 0xdcea // PMU cycle and selected event counters.
        | 0xdf40..=0xdf5e // PMU event counters 0..30.
        | 0xdea0..=0xdeaf | 0xdee0..=0xdeef // AMU counter groups 0 and 1.
    )
}

fn install_callbacks(ctx: &mut ArmContext, state: &Rc<RefCell<ReplayState>>) {
    let read = state.clone();
    ctx.on_memory_read(CallbackId(1), move |ctx, memory| {
        let result = memory_read(&read, ctx, memory);
        if let Err(error) = &result {
            read.borrow_mut().callback_failure = Some(error.clone());
        }
        result
    });
    let write = state.clone();
    ctx.on_memory_write(CallbackId(2), move |ctx, memory, value| {
        let result = memory_write(&write, ctx, memory, value);
        if let Err(error) = &result {
            write.borrow_mut().callback_failure = Some(error.clone());
        }
        result
    });
    let registers = state.clone();
    ctx.on_register_read(CallbackId(3), move |ctx, register| {
        if registers.borrow().applying {
            return Ok(());
        }
        let parent = ctx.parent_register(register)?;
        let check = |parent: Register| {
            if is_defaulted_system_register(&parent)
                && !registers
                    .borrow()
                    .unknown_flags
                    .contains(&parent.get_id().0)
                && !registers
                    .borrow()
                    .opaque_registers
                    .contains_key(&parent.get_id().0)
                && registers.borrow().system_available(parent.get_id().0)
            {
                return Ok(());
            }
            if !parent.is_mutable()
                || registers
                    .borrow()
                    .known_registers
                    .contains(&parent.get_id().0)
                || registers
                    .borrow()
                    .partial_registers
                    .get(&parent.get_id().0)
                    .is_some_and(|bits| *bits >= register.get_bit_size())
            {
                return Ok(());
            }
            let error = if registers
                .borrow()
                .unknown_flags
                .contains(&parent.get_id().0)
            {
                failure(
                    "starting_flags_unknown",
                    format!("starting flag {} is unknown", parent.get_name()),
                )
            } else {
                failure(
                    "missing_register",
                    format!("unknown parent {}", parent.get_name()),
                )
            };
            registers.borrow_mut().callback_failure = Some(error.clone());
            Err(error)
        };
        // The logger initializes individual flags; Ferriton can read their packed alias.
        if parent.get_name() == "nzcv" {
            for name in ["n", "z", "c", "v"] {
                check(ctx.register(name)?)?;
            }
            Ok(())
        } else {
            check(parent)
        }
    });
}

fn initialize(
    header: &Value,
    observer: Option<Rc<RefCell<SymbolicObserver>>>,
) -> Result<(ArmContext, Rc<RefCell<ReplayState>>), String> {
    let mut ctx = super::new_context();
    let zero_initialized_memory = header["startingState"]["globalPosition"]
        .as_u64()
        .unwrap_or(0)
        == 0;
    if let Some(observer) = &observer {
        observer
            .borrow_mut()
            .set_initial_memory(zero_initialized_memory);
    }
    ctx.set_mode(ferriton::modes::Mode::TaintThroughPointers, false);
    let mut parsed = Vec::new();
    for (name, value) in header["entryRegisters"]
        .as_object()
        .ok_or_else(|| failure("entry_state", "entryRegisters must be an object"))?
    {
        parsed.extend(register_values(&ctx, name, value)?);
    }
    parsed.sort_by_key(|(register, _)| std::cmp::Reverse(register.get_bit_size()));
    let mut known = HashSet::new();
    let mut partial = HashMap::new();
    for (register, value) in &parsed {
        let parent = ctx.parent_register(register)?;
        if !known.contains(&parent.get_id().0) && !partial.contains_key(&parent.get_id().0) {
            ctx.write_register(register, value, false)?;
            if parent.get_id() == register.get_id() {
                known.insert(parent.get_id().0);
            } else {
                partial
                    .entry(parent.get_id().0)
                    .or_insert(register.get_bit_size());
            }
        }
        if ctx.read_register(register, false)? != *value {
            return Err(failure("alias_mismatch", "entry aliases disagree"));
        }
    }
    let mut unknown_flags = HashSet::new();
    if let Some(flags) = header["startingState"]["unknownFlags"].as_array() {
        for flag in flags {
            let register = ctx.register(flag.as_str().ok_or("invalid unknown flag")?)?;
            known.remove(&register.get_id().0);
            unknown_flags.insert(register.get_id().0);
        }
    }
    let register_origins = known
        .iter()
        .map(|id| {
            (
                *id,
                json!({"kind":if header.get("startingState").is_some() {"recordedStartState"} else {"entrySnapshot"},
                    "executionId":header["entryExecutionId"],"prefixVerified":false}),
            )
        })
        .collect();
    let state = Rc::new(RefCell::new(ReplayState {
        header: header.clone(),
        register_origins,
        known_memory: HashSet::new(),
        zero_initialized_memory,
        known_registers: known,
        partial_registers: partial,
        unknown_flags,
        unknown_system_registers: HashSet::new(),
        system_defaults_valid: true,
        pending: BTreeMap::new(),
        events: vec![],
        read_taint: vec![],
        callback_failure: None,
        attempted_writes: Vec::new(),
        native_instruction: None,
        native_completed: false,
        reconciliations: BTreeSet::new(),
        applying: false,
        memory_invalidation: None,
        stale_memory: HashSet::new(),
        memory_gaps: HashMap::new(),
        opaque_registers: HashMap::new(),
        observer,
    }));
    install_callbacks(&mut ctx, &state);
    Ok((ctx, state))
}

fn set_diagnostic(summary: &mut Value, error: String, row: &Value, line: u64, runtime: &Value) {
    if !summary["diagnostic"].is_null() {
        summary["replayDiagnostic"] = summary["diagnostic"].clone();
    }
    let (code, message) = error
        .split_once(": ")
        .unwrap_or(("native_execution_error", &error));
    let stopped = matches!(
        code,
        "cancelled"
            | "deadline"
            | "slice_budget"
            | "simplification_budget"
            | "record_unsupported"
            | "unsupported_instruction"
            | "starting_flags_unknown"
    );
    summary["status"] = json!(if stopped { "stopped" } else { "error" });
    summary["diagnostic"] =
        json!({"code":code,"message":message,"inputLine":line,"record":row,"runtime":runtime});
    if let Some(details) = summary.as_object_mut().unwrap().remove("pendingDiagnostic")
        && let Some(details) = details.as_object()
    {
        summary["diagnostic"]
            .as_object_mut()
            .unwrap()
            .extend(details.clone());
    }
    for key in [
        "executionId",
        "sourceLine",
        "absoluteAddress",
        "instructionBytes",
    ] {
        if let Some(value) = row.get(key) {
            summary["diagnostic"][key] = value.clone();
        }
    }
    if matches!(code, "deadline" | "cancelled") {
        summary["diagnostic"]["stopReason"] = json!(if code == "deadline" {
            "time"
        } else {
            "cancelled"
        });
    }
    if code == "slice_budget" {
        summary["diagnostic"]["stopReason"] = json!(message);
    }
}

fn check_stop(cancelled: &AtomicBool, deadline: Instant) -> Result<(), String> {
    if cancelled.load(Ordering::Acquire) {
        return Err(failure("cancelled", "native replay cancelled"));
    }
    if Instant::now() >= deadline {
        return Err(failure("deadline", "native replay deadline reached"));
    }
    Ok(())
}

// Delay lookahead errors until their own line.
// `raw` holds the original NDJSON bytes for file/stream inputs (verifying an
// explicit trailing summary seal); `None` denotes a trusted in-process row stream
// whose canonical `inputSha256` is computed directly during replay.
pub(crate) struct ReplayRow {
    pub raw: Option<Vec<u8>>,
    pub value: Result<Value, String>,
}

struct HashWriter<'a>(&'a mut Sha256);
impl Write for HashWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn hash_row(digest: &mut Sha256, row: &Value) -> Result<(), String> {
    serde_json::to_writer(HashWriter(digest), row).map_err(|error| error.to_string())?;
    digest.update(b"\n");
    Ok(())
}

fn read_line(input: &mut impl BufRead) -> Result<Option<Vec<u8>>, String> {
    let mut raw = Vec::new();
    let size = input
        .take((MAX_LINE + 1) as u64)
        .read_until(b'\n', &mut raw)
        .map_err(|error| error.to_string())?;
    if size > MAX_LINE {
        return Err(failure("input_budget", "input record exceeds line budget"));
    }
    Ok((size > 0).then_some(raw))
}

fn admit(settings: &RunSettings) -> Result<Value, String> {
    let kind = settings.analysis_kind.as_deref().unwrap_or("forwardTaint");
    if !matches!(
        kind,
        "forwardTaint"
            | "influence"
            | "registerSlice"
            | "registerFormula"
            | "memorySlice"
            | "pathFormula"
    ) {
        return Err(failure(
            "invalid_analysis_kind",
            "unsupported analysis capability",
        ));
    }
    canonical_id(&json!(settings.source_execution_id))?;
    canonical_id(&json!(settings.end_execution_id))?;
    let formula = matches!(kind, "registerFormula" | "pathFormula");
    if settings.source_policies.len() > 256 {
        return Err(failure(
            "invalid_source_policy",
            "source policies support at most 256 original sources",
        ));
    }
    if settings
        .source_policies
        .iter()
        .any(|(key, value)| key.len() > 32 || !matches!(value.as_str(), "parameter" | "frozen"))
        || !formula && !settings.source_policies.is_empty()
    {
        return Err(failure(
            "invalid_source_policy",
            "source policies require formula sources and parameter/frozen values",
        ));
    }
    if settings.branch_evidence.as_deref().is_some_and(|value| {
        !matches!(kind, "registerSlice" | "memorySlice")
            || !matches!(value, "none" | "conditions" | "full")
    }) {
        return Err(failure(
            "invalid_branch_evidence",
            "branch evidence applies only to slice graph retention",
        ));
    }
    if settings.solving.is_some() as u8
        + settings.simplification.is_some() as u8
        + settings.synthesis.is_some() as u8
        > 1
        || !formula
            && (settings.solving.is_some()
                || settings.simplification.is_some()
                || settings.synthesis.is_some())
    {
        return Err(failure(
            "invalid_target",
            "derived operations require exactly one formula operation",
        ));
    }
    let ctx = super::new_context();
    if !settings.targets.is_empty() {
        if kind != "pathFormula"
            || settings.target_id.is_some()
            || settings.target_memory.is_some()
            || settings.target_register.is_some()
            || settings.target_bit_offset.is_some()
            || settings.target_bit_width.is_some()
            || settings.target_bytes.is_some()
            || settings.target_observed.is_some()
            || settings.target_value.is_some()
            || !settings.registers.is_empty()
            || !settings.memory.is_empty()
            || settings.solving.is_some()
            || settings.simplification.is_some()
            || settings.synthesis.is_some()
            || settings.output_scope.is_some()
            || settings.scope_context.is_some()
        {
            return Err(failure(
                "invalid_target",
                "batch requires pathFormula without single-output fields",
            ));
        }
        let limits = settings.limits.clone().unwrap_or_default();
        limits.validate()?;
        if settings
            .targets
            .len()
            .saturating_mul(std::mem::size_of::<RunSettings>())
            > limits.scratch_bytes as usize
        {
            return Err(failure("slice_budget", "scratch"));
        }
        for target in &settings.targets {
            canonical_id(&json!(target.execution()))?;
            validate_target(&ctx, &target.settings())?;
        }
    } else if matches!(kind, "forwardTaint" | "influence") {
        if settings.registers.is_empty() && settings.memory.is_empty() {
            return Err(failure(
                "invalid_source",
                "at least one register or memory source is required",
            ));
        }
        for source in &settings.registers {
            for (register, _) in register_values(&ctx, source, &json!("0"))? {
                if !register.is_mutable() {
                    return Err(failure("invalid_source", "immutable taint source"));
                }
            }
        }
    } else {
        if !settings.registers.is_empty()
            || !settings.memory.is_empty()
            || settings.target_id.as_deref().is_none_or(str::is_empty)
            || settings.target_register.is_some() == settings.target_memory.is_some()
        {
            return Err(failure(
                "invalid_target",
                "slice requires one target and its identity, without taint sources",
            ));
        }
        if kind != "pathFormula" && (kind == "memorySlice") != settings.target_memory.is_some() {
            return Err(failure("invalid_target", "target kind mismatch"));
        }
        validate_target(&ctx, settings)?;
        let limits = settings.limits.clone().unwrap_or_default();
        if !(1..=100000).contains(&limits.executions)
            || !(256..=8192).contains(&limits.nodes)
            || !(1..=30000).contains(&limits.millis)
            || !(1..=32768).contains(&limits.native_states)
            || !(1..=32768).contains(&limits.ast_work)
            || !(32768..=64 * 1024 * 1024).contains(&limits.scratch_bytes)
        {
            return Err(failure(
                "invalid_target",
                "slice limits exceed capabilities",
            ));
        }
    }
    crate::wire::settings(settings).map_err(|error| failure("invalid_source", error))
}

fn validate_target(ctx: &ArmContext, settings: &RunSettings) -> Result<(), String> {
    if let Some(target) = &settings.target_register {
        let bits = if matches!(target.as_str(), "nzcv" | "pstate" | "cpsr") {
            32
        } else {
            register_values(ctx, target, &json!("0"))?
                .first()
                .ok_or_else(|| failure("invalid_target", "missing target register"))?
                .0
                .get_bit_size()
        };
        let offset = settings.target_bit_offset.unwrap_or(0);
        let width = settings
            .target_bit_width
            .unwrap_or(bits.saturating_sub(offset));
        if width == 0 || offset.checked_add(width).is_none_or(|end| end > bits) {
            return Err(failure(
                "invalid_target",
                "target register bits exceed its width",
            ));
        }
    }
    if let Some(target) = &settings.target_memory {
        let (_, size) = target
            .bounds()
            .map_err(|error| failure("invalid_target", error))?;
        if settings
            .target_observed
            .as_ref()
            .is_some_and(|values| values.len() != size)
            || settings.target_bytes.as_ref().is_some_and(|values| {
                values.len() != size
                    || values.iter().flatten().any(|value| {
                        value.len() != 2 || !value.bytes().all(|byte| byte.is_ascii_hexdigit())
                    })
            })
        {
            return Err(failure(
                "invalid_target",
                "captured target bytes and observation mask must match the address-ordered range",
            ));
        }
    }
    Ok(())
}

fn report_progress(summary: &Value, phase: &str, progress: &dyn Fn(Value)) {
    progress(
        json!({"type":"progress","schemaVersion":1,"phase":phase,"warmupInstructions":summary["warmupInstructions"],"analyzedInstructions":summary["analyzedInstructions"],"replayedInstructions":summary["replayedInstructions"],"evidenceCount":summary["evidenceCount"],"sourceInjected":summary["sourceInjected"],"endpointReached":summary["endpointReached"],"inputVerified":summary["inputVerified"],"status":summary["status"]}),
    );
}

/// Execute one finite input stream and seal independent input/result completion records.
pub(super) fn run(
    input: &Path,
    output: &Path,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity_value: &Value,
    progress: &dyn Fn(Value),
) -> Result<(), String> {
    let mut input = BufReader::new(File::open(input).map_err(|e| e.to_string())?);
    let mut output = BufWriter::new(
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .map_err(|e| e.to_string())?,
    );
    run_stream(
        &mut input,
        &mut output,
        settings,
        cancelled,
        deadline,
        identity_value,
        progress,
    )
}

/// Stream pre-built header and ordered instruction/boundary records directly into
/// Ferriton replay, writing result NDJSON to `output` without any intermediate input file.
/// Returns the canonical `inputSha256` recorded in the summary when the stream finishes.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_records(
    header: Value,
    records: &mut impl FnMut() -> Result<Option<Value>, String>,
    output: &Path,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity_value: &Value,
    progress: &dyn Fn(Value),
) -> Result<Option<String>, String> {
    let mut output = BufWriter::new(
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .map_err(|e| e.to_string())?,
    );
    run_records_to_writer(
        header,
        records,
        &mut output,
        settings,
        cancelled,
        deadline,
        identity_value,
        progress,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_records_to_writer(
    header: Value,
    records: &mut impl FnMut() -> Result<Option<Value>, String>,
    output: &mut impl Write,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity_value: &Value,
    progress: &dyn Fn(Value),
) -> Result<Option<String>, String> {
    let mut header = Some(header);
    let mut emit = |row: &Value| {
        serde_json::to_writer(&mut *output, row).map_err(|error| error.to_string())?;
        output.write_all(b"\n").map_err(|error| error.to_string())
    };
    let summary = run_rows(
        &mut || {
            if let Some(header) = header.take() {
                return Ok(Some(ReplayRow {
                    raw: None,
                    value: Ok(header),
                }));
            }
            Ok(records()?.map(|row| ReplayRow {
                raw: None,
                value: Ok(row),
            }))
        },
        &mut |row| emit(&row),
        settings,
        cancelled,
        deadline,
        identity_value,
        progress,
    )?;
    emit(&summary)?;
    output.flush().map_err(|error| error.to_string())?;
    report_progress(&summary, "finished", progress);
    Ok(summary["inputSha256"].as_str().map(str::to_owned))
}

/// Stream a bounded slice `[start..=end]` directly from a `TraceSource` into `output`,
/// without writing or re-parsing an intermediate NDJSON input file.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_source<S: crate::TraceSource>(
    source: &S,
    start: usize,
    end: usize,
    output: &Path,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity_value: &Value,
    progress: &dyn Fn(Value),
) -> Result<Option<String>, String> {
    if start > end || end >= source.record_count() {
        return Err(failure("invalid_interval", "source range out of bounds"));
    }
    check_stop(cancelled, deadline)?;
    let scratch = settings
        .limits
        .as_ref()
        .map_or(crate::SliceLimits::default().scratch_bytes, |l| {
            l.scratch_bytes
        }) as usize;
    let header = source.header()?;
    let mut cursor = start;
    let mut batch = Vec::new().into_iter();
    let mut sequence = 0usize;
    let mut next_record = || -> Result<Option<Value>, String> {
        check_stop(cancelled, deadline)?;
        if batch.len() == 0 && cursor <= end {
            let mut count = (end - cursor + 1).min(128);
            let rows = loop {
                match source.read_records(cursor, count, scratch / 2) {
                    Err(error) if count > 1 && error.starts_with("trace_read_budget") => {
                        check_stop(cancelled, deadline)?;
                        count /= 2;
                    }
                    result => break result?,
                }
            };
            if rows.is_empty() || rows.len() > count {
                return Err(failure("invalid_interval", "unexpected trace batch size"));
            }
            cursor += rows.len();
            batch = rows.into_iter();
        }
        Ok(batch.next().map(|mut row| {
            row["sequence"] = json!(sequence);
            sequence += 1;
            row
        }))
    };
    run_records(
        header,
        &mut next_record,
        output,
        settings,
        cancelled,
        deadline,
        identity_value,
        progress,
    )
}

pub(crate) fn run_stream(
    input: &mut impl BufRead,
    output: &mut impl Write,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity_value: &Value,
    progress: &dyn Fn(Value),
) -> Result<(), String> {
    let mut emit = |row: &Value| {
        serde_json::to_writer(&mut *output, row).map_err(|error| error.to_string())?;
        output.write_all(b"\n").map_err(|error| error.to_string())
    };
    let summary = run_rows(
        &mut || {
            Ok(read_line(input)?.map(|raw| ReplayRow {
                value: decode(&raw),
                raw: Some(raw),
            }))
        },
        &mut |row| emit(&row),
        settings,
        cancelled,
        deadline,
        identity_value,
        progress,
    )?;
    emit(&summary)?;
    output.flush().map_err(|error| error.to_string())?;
    report_progress(&summary, "finished", progress);
    Ok(())
}

pub(crate) fn run_rows(
    input: &mut impl FnMut() -> Result<Option<ReplayRow>, String>,
    output: &mut impl FnMut(Value) -> Result<(), String>,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity_value: &Value,
    progress: &dyn Fn(Value),
) -> Result<Value, String> {
    let runtime = &identity_value["runtime"];
    let mut summary = json!({"type":"summary","status":"completed","phase":"warmup","sourceInjected":false,"endpointReached":false,"inputVerified":false,"replayedInstructions":0,"warmupInstructions":0,"analyzedInstructions":0,"evidenceCount":0,"lastSuccessfulReplay":null,"lastSuccessfulAnalysis":null,"remainingExecution":"unanalyzed","effectSemantics":"precise-or-observed-v2","unknownInstructions":0,"unknownAudit":[],"unknownAuditTruncated":false,"taintPassedThroughUnknown":false,"targetDependsOnUnknown":false,"advisory":false,"gaps":[],"opaqueCalls":[],"skippedCalls":[],"modeledCalls":[],"replayVerification":{"nativeInstructions":0,"recordedInstructions":0,"recordedContinuations":[]}});
    report_progress(&summary, "preparing", progress);
    let result = (|| {
        let config = admit(settings)?;
        let result_header = json!({"type":"header","format":"ferriton-analysis-result","schemaVersion":2,"settings":config,"settingsSha256":crate::wire::settings_digest(&config),"runnerSha256":identity_value["runnerSha256"],"runtime":runtime});
        #[cfg(any(test, feature = "native-test-hooks"))]
        let result_header = {
            let mut result_header = result_header;
            super::test_hook("header", &mut result_header, cancelled, deadline)?;
            result_header
        };
        output(result_header)?;
        report_progress(&summary, "warmup", progress);
        replay(
            input,
            output,
            settings,
            ReplayControl {
                cancelled,
                deadline,
            },
            runtime,
            &mut summary,
            progress,
        )
    })();
    if let Err(error) = result {
        let row = summary["currentRecord"].clone();
        let line = summary["currentLine"].as_u64().unwrap_or(1);
        set_diagnostic(&mut summary, error, &row, line, runtime);
    }
    if settings.targets.is_empty()
        && matches!(
            settings.analysis_kind.as_deref(),
            Some("registerSlice" | "memorySlice" | "registerFormula" | "pathFormula")
        )
    {
        let field = if matches!(
            settings.analysis_kind.as_deref(),
            Some("registerFormula" | "pathFormula")
        ) {
            "formula"
        } else {
            "slice"
        };
        if summary[field].is_null() {
            summary[field] = SymbolicObserver::new(settings).retained_summary()?;
        }
    }
    summary.as_object_mut().unwrap().remove("currentRecord");
    summary.as_object_mut().unwrap().remove("currentLine");
    if summary["status"] == "completed" {
        summary["remainingExecution"] = json!("none");
    }
    #[cfg(any(test, feature = "native-test-hooks"))]
    super::test_hook("summary", &mut summary, cancelled, deadline)?;
    Ok(summary)
}

fn increment(summary: &mut Value, key: &str) {
    summary[key] = json!(summary[key].as_u64().unwrap_or(0) + 1);
}

fn replay(
    input: &mut impl FnMut() -> Result<Option<ReplayRow>, String>,
    output: &mut impl FnMut(Value) -> Result<(), String>,
    settings: &RunSettings,
    control: ReplayControl<'_>,
    runtime: &Value,
    summary: &mut Value,
    progress: &dyn Fn(Value),
) -> Result<(), String> {
    let ReplayControl {
        cancelled,
        deadline,
    } = control;
    check_stop(cancelled, deadline)?;
    let first = input()?.ok_or_else(|| failure("invalid_header", "missing header"))?;
    let header = first.value?;
    summary["currentRecord"] = header.clone();
    summary["currentLine"] = json!(1);
    require_fields(
        &header,
        &[
            "type",
            "format",
            "schemaVersion",
            "architecture",
            "byteOrder",
            "traceId",
            "scopeId",
            "entryExecutionId",
            "endExecutionId",
            "entryRegisters",
        ],
    )?;
    if header["type"] != "header"
        || header["format"] != "nggtui2-analysis-input"
        || header["schemaVersion"] != 1
    {
        return Err(failure("schema_version", "unsupported input format/schema"));
    }
    if header["architecture"] != "aarch64" || header["byteOrder"] != "little" {
        return Err(failure(
            "architecture",
            "only AArch64 little endian is supported",
        ));
    }
    for key in ["traceId", "scopeId", "entryExecutionId", "endExecutionId"] {
        if !header[key].as_str().is_some_and(|text| !text.is_empty()) {
            return Err(failure("invalid_header", key));
        }
    }
    canonical_id(&header["entryExecutionId"])?;
    canonical_id(&header["endExecutionId"])?;
    if header["endExecutionId"] != settings.end_execution_id {
        return Err(failure("endpoint", "settings endpoint differs from export"));
    }
    let symbolic = settings
        .analysis_kind
        .as_deref()
        .is_some_and(|kind| kind != "forwardTaint");
    if symbolic && header["entryExecutionId"] != settings.source_execution_id {
        return Err(failure(
            "slice_interval",
            "symbolic start differs from exported entry",
        ));
    }
    if let Some(start) = header.get("startingState") {
        if start["mode"] != "recorded-pre-state"
            || start["memory"] != "recorded-reads"
            || start["exclusiveMonitor"] != "unknown"
            || start["flags"] != "native-from-interval"
            || start["globalPosition"].as_u64().is_none()
        {
            return Err(failure(
                "starting_state",
                "invalid recorded starting-state provenance",
            ));
        }
        let flags = start["unknownFlags"]
            .as_array()
            .ok_or_else(|| failure("starting_state", "missing unknown flags"))?;
        let names: HashSet<_> = flags.iter().filter_map(Value::as_str).collect();
        if names.len() != flags.len()
            || names
                .iter()
                .any(|name| !matches!(*name, "n" | "z" | "c" | "v"))
        {
            return Err(failure("starting_state", "invalid unknown flags"));
        }
        canonical_id(&start["originalEntryExecutionId"])?;
        if header["entryExecutionId"] != settings.source_execution_id {
            return Err(failure(
                "starting_state",
                "recorded replay must start at source",
            ));
        }
    }
    let mut input_identity = json!({"type":"input","traceId":header["traceId"],"scopeId":header["scopeId"],"entryExecutionId":header["entryExecutionId"],"sourceExecutionId":settings.source_execution_id,"endExecutionId":header["endExecutionId"]});
    if let Some(start) = header.get("startingState") {
        input_identity["startingState"] = start.clone();
    }
    output(input_identity)?;
    let observer = symbolic.then(|| {
        let mut observer = SymbolicObserver::new(settings);
        observer.set_deadline(deadline);
        Rc::new(RefCell::new(observer))
    });
    let (mut ctx, state) = initialize(&header, observer.clone())?;
    let replay_result = (|| -> Result<(), String> {
        let mut digest = Sha256::new();
        let require_summary = first.raw.is_some();
        if let Some(raw) = first.raw {
            digest.update(raw);
        } else {
            hash_row(&mut digest, &header)?;
        }
        let mut count = 0u64;
        let mut instructions = 0u64;
        let mut last_id = Value::Null;
        let mut seen = HashSet::new();
        let mut previous_pc = None;
        let mut preceding_line = 0;
        let mut source_seen = false;
        let mut seen_summary = false;
        let mut injected = false;
        let mut call_state = None;
        let mut pending_boundaries = Vec::new();
        let mut next = input()?;
        while let Some(ReplayRow { raw, value }) = next.take() {
            next = input()?;
            let following = next
                .as_ref()
                .and_then(|next| next.value.as_ref().ok())
                .unwrap_or(&Value::Null);
            let line = count + 2;
            summary["currentLine"] = json!(line);
            summary["currentRecord"] = Value::Null;
            let row = value?;
            summary["currentRecord"] = row.clone();
            if row["type"] == "summary" {
                report_progress(summary, "validating", progress);
                require_fields(
                    &row,
                    &[
                        "recordCount",
                        "instructionCount",
                        "lastExecutionId",
                        "sha256",
                    ],
                )?;
                if row["recordCount"] != count
                    || row["instructionCount"] != instructions
                    || row["lastExecutionId"] != last_id
                {
                    return Err(failure(
                        "summary_mismatch",
                        "input counts/last execution differ",
                    ));
                }
                let hash = format!("{:x}", digest.finalize_reset());
                summary["inputSha256"] = json!(hash);
                if row["sha256"] != hash {
                    return Err(failure("digest_mismatch", "input SHA-256 differs"));
                }
                if next.is_some() {
                    return Err(failure("trailing_data", "data follows input summary"));
                }
                seen_summary = true;
                break;
            }
            if let Some(raw) = raw {
                digest.update(&raw);
            } else {
                hash_row(&mut digest, &row)?;
            }
            if row["sequence"] != count {
                return Err(failure(
                    "record_order",
                    "record sequence must be contiguous from zero",
                ));
            }
            count += 1;
            if row["type"] == "boundary" {
                canonical_id(&row["occurrenceId"])?;
                canonical_id(&row["nextExecutionId"])?;
                let source_line = row["sourceLine"]
                    .as_u64()
                    .filter(|line| *line > preceding_line)
                    .ok_or_else(|| {
                        failure("record_order", "boundary source positions out of order")
                    })?;
                preceding_line = source_line;
                if !matches!(
                    row["category"].as_str(),
                    Some("ExternalFunction" | "Jni" | "Svc")
                ) || !row["name"].as_str().is_some_and(|name| !name.is_empty())
                {
                    return Err(failure("invalid_record", "invalid external boundary"));
                }
                let observed =
                    transitions(&ctx, row.get("registerTransitions").unwrap_or(&json!([])))?;
                pending_boundaries.push(row.clone());
                if summary["status"] == "completed" {
                    let crossed = cross_boundary(
                        &mut ctx,
                        &state,
                        &row,
                        following,
                        call_state.as_ref(),
                        summary,
                        control,
                    );
                    if let Err(error) = crossed {
                        set_diagnostic(summary, error, &row, line, runtime);
                    } else {
                        for transition in observed {
                            let parent = ctx.parent_register(&transition.register)?;
                            let modeled =
                                summary["modeledCalls"].as_array().is_some_and(|groups| {
                                    groups.iter().any(|group| {
                                        group["occurrences"].as_array().is_some_and(|occurrences| {
                                            occurrences.iter().any(|occurrence| {
                                                occurrence["occurrenceId"] == row["occurrenceId"]
                                            })
                                        })
                                    })
                                });
                            if modeled
                                && parent.get_name() == "x0"
                                && ctx.read_register(&transition.register, false)?
                                    != transition.after
                            {
                                return Err(failure(
                                    "model_register_mismatch",
                                    "modeled return differs from recorded effects",
                                ));
                            }
                            state.borrow_mut().known_registers.insert(parent.get_id().0);
                        }
                    }
                }
                continue;
            }
            if row["type"] != "instruction" {
                if summary["status"] == "completed" {
                    set_diagnostic(
                        summary,
                        failure("record_unsupported", "unsupported record type"),
                        &row,
                        line,
                        runtime,
                    );
                }
                continue;
            }
            instructions += 1;
            require_fields(
                &row,
                &[
                    "executionId",
                    "sourceLine",
                    "absoluteAddress",
                    "traceOffset",
                    "instructionBytes",
                    "disassembly",
                    "diagnostics",
                    "registerTransitions",
                    "memoryEvents",
                    "nextRecordedPc",
                ],
            )?;
            let id = canonical_id(&row["executionId"])?;
            if !seen.insert(id) {
                return Err(failure("record_order", "duplicate execution ID"));
            }
            let source_line = row["sourceLine"]
                .as_u64()
                .filter(|line| *line > preceding_line)
                .ok_or_else(|| failure("source_line", "instruction positions out of order"))?;
            preceding_line = source_line;
            for boundary in pending_boundaries.drain(..) {
                if boundary["nextExecutionId"] != row["executionId"] {
                    return Err(failure(
                        "record_order",
                        "boundary has nonadjacent continuation",
                    ));
                }
            }
            let pc = address(&row["absoluteAddress"])?;
            address(&row["traceOffset"])?;
            if instructions > 1 && previous_pc != Some(pc) {
                return Err(failure(
                    "record_order",
                    "nextRecordedPc differs from adjacent address",
                ));
            }
            previous_pc = if row["nextRecordedPc"].is_null() {
                None
            } else {
                Some(address(&row["nextRecordedPc"])?)
            };
            let code = bytes(&row["instructionBytes"])
                .map_err(|error| failure("instruction_bytes", error))?;
            if code.len() != 4 {
                return Err(failure(
                    "instruction_bytes",
                    "AArch64 instructions require four bytes",
                ));
            }
            if !row["disassembly"].is_string() || !row["diagnostics"].is_array() {
                return Err(failure("invalid_record", "missing instruction fields"));
            }
            let observed = transitions(&ctx, &row["registerTransitions"])?;
            validate_events(&row["memoryEvents"])?;
            if let Some(boundary) = row.get("nextBoundary") {
                require_fields(
                    boundary,
                    &[
                        "occurrenceId",
                        "sourceLine",
                        "category",
                        "name",
                        "nextExecutionId",
                        "nextInstructionSourceLine",
                    ],
                )?;
                canonical_id(&boundary["occurrenceId"])?;
                canonical_id(&boundary["nextExecutionId"])?;
                if row["executionId"] != settings.end_execution_id
                    || boundary["sourceLine"]
                        .as_u64()
                        .is_none_or(|line| line <= source_line)
                    || boundary["nextInstructionSourceLine"]
                        .as_u64()
                        .is_none_or(|line| {
                            line <= boundary["sourceLine"].as_u64().unwrap_or(u64::MAX)
                        })
                    || !matches!(
                        boundary["category"].as_str(),
                        Some("ExternalFunction" | "Jni" | "Svc")
                    )
                    || !boundary["name"]
                        .as_str()
                        .is_some_and(|name| !name.is_empty())
                {
                    return Err(failure(
                        "invalid_record",
                        "nextBoundary must identify an intervening boundary after the endpoint",
                    ));
                }
            }
            last_id = row["executionId"].clone();
            source_seen |= last_id == settings.source_execution_id;
            if instructions == 1 && last_id != header["entryExecutionId"] {
                return Err(failure(
                    "entry_execution",
                    "first instruction differs from entry",
                ));
            }
            if summary["endpointReached"] == true {
                return Err(failure(
                    "endpoint",
                    "instruction follows requested endpoint",
                ));
            }
            if summary["status"] != "completed" {
                continue;
            }
            let executed = (|| {
                check_stop(cancelled, deadline)?;
                if observer.is_some()
                    && instructions > settings.limits.clone().unwrap_or_default().executions
                {
                    return Err(failure("slice_budget", "executions"));
                }
                if row["diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|diagnostic| diagnostic != "Missing entry register snapshot")
                {
                    return Err(failure(
                        "input_diagnostics",
                        "instruction evidence has diagnostics",
                    ));
                }
                state.borrow_mut().prepare(&row["memoryEvents"], true)?;
                if ctx.read_register(&ctx.register("pc")?, false)? != BigUint::from(pc) {
                    return Err(failure(
                        "pc_mismatch",
                        "recorded address differs from native PC",
                    ));
                }
                let mut recorded_before = Vec::new();
                for transition in &observed {
                    let parent = ctx.parent_register(&transition.register)?;
                    let actual = ctx.read_register(&transition.register, false)?;
                    let opaque = state
                        .borrow_mut()
                        .opaque_registers
                        .remove(&parent.get_id().0);
                    let known = state.borrow().known_registers.contains(&parent.get_id().0);
                    if actual != transition.before || !known || opaque.is_some() {
                        ctx.write_register(&transition.register, &transition.before, false)?;
                        recorded_before.push((transition.register.clone(), opaque));
                        state
                            .borrow_mut()
                            .reconciliations
                            .insert("registerBefore".into());
                    }
                    if transition.register.get_id() == parent.get_id() {
                        state.borrow_mut().known_registers.insert(parent.get_id().0);
                        state
                            .borrow_mut()
                            .unknown_system_registers
                            .remove(&parent.get_id().0);
                    } else if !known {
                        state
                            .borrow_mut()
                            .partial_registers
                            .entry(parent.get_id().0)
                            .and_modify(|bits| {
                                *bits = (*bits).max(transition.register.get_bit_size())
                            })
                            .or_insert(transition.register.get_bit_size());
                    }
                    state.borrow_mut().unknown_flags.remove(&parent.get_id().0);
                }
                if row["executionId"] == settings.source_execution_id && !injected {
                    for name in &settings.registers {
                        for (register, _) in register_values(&ctx, name, &json!("0"))? {
                            if !register.is_mutable() {
                                return Err(failure("invalid_source", "immutable taint source"));
                            }
                            ctx.set_register_taint(&register, true)?;
                        }
                    }
                    for range in &settings.memory {
                        let (start, size) = range.split_once(':').ok_or("invalid memory source")?;
                        let start = address(&json!(start))?;
                        let size = number(&json!(size))?;
                        let size = u64::try_from(&size).map_err(|_| "memory source exceeds u64")?;
                        if size > 1024 * 1024 || u128::from(start) + u128::from(size) > 1u128 << 64
                        {
                            return Err(failure("invalid_source", "memory source exceeds budget"));
                        }
                        for offset in 0..size {
                            ctx.set_address_taint(start + offset, true)?;
                        }
                    }
                    injected = true;
                    summary["sourceInjected"] = json!(true);
                    summary["phase"] = json!("analysis");
                }
                if let Some(observer) = &observer {
                    observer.borrow_mut().prepare(
                        &mut ctx,
                        &row,
                        &state.borrow().known_registers,
                    )?;
                    if instructions == 1 {
                        for (name, value) in header["entryRegisters"].as_object().unwrap() {
                            for (register, _) in register_values(&ctx, name, value)? {
                                let parent = ctx.parent_register(&register)?;
                                if !state.borrow().known_registers.contains(&parent.get_id().0)
                                    && state
                                        .borrow()
                                        .partial_registers
                                        .contains_key(&parent.get_id().0)
                                    && !recorded_before
                                        .iter()
                                        .any(|(observed, _)| observed.get_id() == register.get_id())
                                {
                                    observer.borrow_mut().recorded_register(&mut ctx, &register, &row, "beforeExecution",
                                        json!({"kind":"observationGap","reason":"partialEntrySnapshot"}))?;
                                }
                            }
                        }
                    }
                }
                for (register, opaque) in recorded_before {
                    if let Some(observer) = &observer {
                        observer.borrow_mut().recorded_register(&mut ctx,&register,&row,"beforeExecution",
                            match opaque {Some(boundary)=>json!({"kind":"OpaqueCall","boundary":boundary,"policy":"frozen"}),None=>json!({"kind":"observationGap","reason":"missingOrMismatchedBeforeState"})})?;
                    }
                }
                // ABI snapshots allocate native ASTs and full register values. Only
                // an immediately following boundary can consume that pre-call state.
                call_state = if following["type"] == "boundary" {
                    Some(models::CallState::capture(
                        &mut ctx,
                        &row,
                        &state.borrow().known_registers,
                    )?)
                } else {
                    None
                };
                execute(
                    &mut ctx,
                    &state,
                    ReplayInstruction {
                        row: &row,
                        transitions: &observed,
                        code: &code,
                        next: following,
                    },
                    settings,
                    summary,
                    control,
                )
            })();
            match executed {
                Ok(evidence) => {
                    #[cfg(any(test, feature = "native-test-hooks"))]
                    let mut hook_error = {
                        let mut hook_row = row.clone();
                        super::test_hook("instruction", &mut hook_row, cancelled, deadline).err()
                    };
                    increment(summary, "replayedInstructions");
                    summary["lastSuccessfulReplay"] = identity(&row);
                    if injected {
                        if let Some(evidence) = evidence {
                            #[cfg(any(test, feature = "native-test-hooks"))]
                            let evidence = {
                                let mut evidence = evidence;
                                if let Err(error) =
                                    super::test_hook("evidence", &mut evidence, cancelled, deadline)
                                {
                                    hook_error.get_or_insert(error);
                                }
                                evidence
                            };
                            output(evidence)?;
                            increment(summary, "evidenceCount");
                        }
                        increment(summary, "analyzedInstructions");
                        summary["lastSuccessfulAnalysis"] = identity(&row);
                        summary["phase"] = json!("analysis");
                    } else {
                        increment(summary, "warmupInstructions");
                    }
                    summary["endpointReached"] = json!(last_id == settings.end_execution_id);
                    let reasons = state.borrow().reconciliations.clone();
                    if reasons.is_empty() {
                        let n = summary["replayVerification"]["nativeInstructions"]
                            .as_u64()
                            .unwrap_or(0);
                        summary["replayVerification"]["nativeInstructions"] = json!(n + 1);
                    } else {
                        let n = summary["replayVerification"]["recordedInstructions"]
                            .as_u64()
                            .unwrap_or(0);
                        summary["replayVerification"]["recordedInstructions"] = json!(n + 1);
                        let mut record = identity(&row);
                        record["reasons"] = json!(reasons);
                        summary["replayVerification"]["recordedContinuations"]
                            .as_array_mut()
                            .unwrap()
                            .push(record);
                    }
                    // Native semantics and graph recording already succeeded. A stop at
                    // the publication gate must retain that entire row before sealing.
                    #[cfg(any(test, feature = "native-test-hooks"))]
                    if let Some(error) = hook_error {
                        return Err(error);
                    }
                }
                Err(error)
                    if error.starts_with("cancelled: ") || error.starts_with("deadline: ") =>
                {
                    return Err(error);
                }
                Err(error) => set_diagnostic(summary, error, &row, line, runtime),
            }
            report_progress(
                summary,
                summary["phase"].as_str().unwrap_or("warmup"),
                progress,
            );
        }
        if !seen_summary {
            if require_summary {
                summary["currentLine"] = json!(count + 2);
                summary["currentRecord"] = Value::Null;
                return Err(failure(
                    "missing_summary",
                    "input stream lacks completion summary",
                ));
            }
            report_progress(summary, "validating", progress);
            summary["inputSha256"] = json!(format!("{:x}", digest.finalize()));
        }
        if last_id != header["endExecutionId"] {
            return Err(failure("endpoint", "exported endpoint missing"));
        }
        summary["inputVerified"] = json!(true);
        if !source_seen {
            return Err(failure("source_execution", "source execution missing"));
        }
        if summary["status"] == "completed" && (!injected || summary["endpointReached"] != true) {
            return Err(failure("endpoint", "endpoint not replayed"));
        }
        Ok(())
    })();
    // Forward taint has no selected target graph to qualify these recorded effects.
    if observer.is_none() {
        summary["advisory"] = json!(
            summary["replayVerification"]["recordedInstructions"]
                .as_u64()
                .unwrap_or(0)
                > 0
                || summary["opaqueCalls"]
                    .as_array()
                    .is_some_and(|calls| !calls.is_empty())
        );
    }
    ctx.clear_callbacks();
    if let Some(observer) = observer {
        if replay_result.is_err() || summary["status"] != "completed" {
            observer.borrow_mut().suppress_derivation();
        }
        let final_state = observer.borrow_mut().finish(&mut ctx, cancelled, deadline);
        if !settings.targets.is_empty() {
            let mut result = final_state?;
            let outputs = result["outputs"].take();
            summary["targetDependsOnUnknown"] = json!(
                outputs
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|out| out["formula"]["targetDependsOnUnknown"] == true)
            );
            summary["outputs"] = outputs;
            summary["graph"] = result["graph"].take();
            replay_result?;
            if summary["status"] == "completed"
                && summary["outputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|out| out["formula"]["root"].is_null())
            {
                return Err(failure(
                    "invalid_target",
                    "output execution missing from replay",
                ));
            }
            return Ok(());
        }
        let retained = observer.borrow().retained_summary()?;
        summary[if matches!(
            settings.analysis_kind.as_deref(),
            Some("registerFormula" | "pathFormula")
        ) {
            "formula"
        } else {
            "slice"
        }] = retained;
        match final_state {
            Ok(final_state) => {
                if let Some(fields) = final_state.as_object() {
                    for (key, value) in fields {
                        summary[key] = value.clone();
                    }
                }
            }
            Err(error) => {
                replay_result?;
                return Err(error);
            }
        }
        if summary["diagnostic"].is_object() {
            summary["diagnostic"]["runtime"] = runtime.clone();
        }
        let field = if matches!(
            settings.analysis_kind.as_deref(),
            Some("registerFormula" | "pathFormula")
        ) {
            "formula"
        } else {
            "slice"
        };
        summary["targetDependsOnUnknown"] = summary[field]["targetDependsOnUnknown"].clone();
    }
    replay_result
}

fn tainted_registers(ctx: &ArmContext) -> Result<BTreeMap<u32, String>, String> {
    Ok(ctx
        .tainted_registers()?
        .into_iter()
        .map(|register| (register.get_id().0, register.get_name()))
        .collect())
}

fn memory_accesses(ctx: &ArmContext, state: &ReplayState) -> Result<Vec<Value>, String> {
    state
        .events
        .iter()
        .enumerate()
        .map(|(index, event)| {
            let mut event = event.clone();
            if event["address"].is_null() {
                let field = if event["direction"] == "Read" {
                    "preTainted"
                } else {
                    "postTainted"
                };
                event[field] = json!([]);
                return Ok(event);
            }
            let start = address(&event["address"])?;
            let size = event["declaredSize"].as_u64().unwrap_or(0);
            if event["direction"] == "Read" {
                event["preTainted"] = json!(ranges(state.read_taint[index].iter().copied()));
            } else {
                event["postTainted"] =
                    json!(ranges((0..size).map(|offset| start + offset).filter(
                        |location| ctx.is_memory_range_tainted(*location, 1).unwrap_or(false)
                    )));
            }
            Ok(event)
        })
        .collect()
}

fn evidence(
    ctx: &ArmContext,
    state: &ReplayState,
    row: &Value,
    instruction: &InstructionHandle,
    before: &BTreeMap<u32, String>,
    before_memory: &HashSet<u64>,
) -> Result<Option<Value>, String> {
    let after = tainted_registers(ctx)?;
    let after_memory = ctx.tainted_memory()?;
    let instruction = instruction.borrow();
    let mut inputs = Vec::new();
    let mut writes = Vec::new();
    for entry in instruction.reads().entries_by_address() {
        let register = entry.value();
        let parent = ctx.parent_register(register)?;
        if before.contains_key(&parent.get_id().0) {
            inputs.push(json!({"register":register.get_name(),"parent":parent.get_name()}));
        }
    }
    for entry in instruction.writes().entries_by_address() {
        let register = entry.value();
        let parent = ctx.parent_register(register)?;
        writes.push(json!({"register":register.get_name(),"parent":parent.get_name(),"postTainted":ctx.is_register_tainted(register)?}));
    }
    inputs.sort_by(|left, right| left["register"].as_str().cmp(&right["register"].as_str()));
    inputs.dedup();
    writes.sort_by(|left, right| left["register"].as_str().cmp(&right["register"].as_str()));
    writes.dedup();
    let added: Vec<_> = after
        .iter()
        .filter(|(id, _)| !before.contains_key(id))
        .map(|(_, name)| name.clone())
        .collect();
    let cleared: Vec<_> = before
        .iter()
        .filter(|(id, _)| !after.contains_key(id))
        .map(|(_, name)| name.clone())
        .collect();
    let memory_added = ranges(after_memory.difference(before_memory).copied());
    let memory_cleared = ranges(before_memory.difference(after_memory).copied());
    let accesses = memory_accesses(ctx, state)?;
    let relevant = !inputs.is_empty()
        || instruction.is_tainted()
        || !added.is_empty()
        || !cleared.is_empty()
        || !memory_added.is_empty()
        || !memory_cleared.is_empty()
        || accesses.iter().any(|event| {
            event["preTainted"]
                .as_array()
                .is_some_and(|ranges| !ranges.is_empty())
        });
    if !relevant {
        return Ok(None);
    }
    let mut result = identity(row);
    let object = result.as_object_mut().unwrap();
    object.insert("type".into(), json!("evidence"));
    object.insert("taintedInputs".into(), json!(inputs));
    object.insert(
        "nativeInstructionTainted".into(),
        json!(instruction.is_tainted()),
    );
    object.insert("registerWrites".into(), json!(writes));
    object.insert(
        "taintDelta".into(),
        json!({"added":added,"cleared":cleared}),
    );
    object.insert("memoryAccesses".into(), json!(accesses));
    object.insert(
        "memoryTaintDelta".into(),
        json!({"added":memory_added,"cleared":memory_cleared}),
    );
    Ok(Some(result))
}

fn pc_failure(
    ctx: &mut ArmContext,
    state: &ReplayState,
    row: &Value,
    summary: &mut Value,
    pre_values: &HashMap<u32, BigUint>,
    opcode: u32,
) -> Result<String, String> {
    let actual = ctx.read_register(&ctx.register("pc")?, false)?;
    let mut details = json!({"pcComparison":{"computedPc":format!("0x{actual:x}"),"recordedPc":row["nextRecordedPc"]},
        "replayContext":{"entryExecutionId":state.header["entryExecutionId"],"validatedInstructions":summary["replayedInstructions"]}});
    if matches!(opcode & 0xfffffc1f, 0xd65f0000 | 0xd61f0000 | 0xd63f0000) {
        let register = ctx.register(&format!("x{}", (opcode >> 5) & 31))?;
        let id = register.get_id().0;
        let value = pre_values
            .get(&id)
            .cloned()
            .unwrap_or_else(|| BigUint::from(0u8));
        details["controlFlow"] = json!({"targetRegister":{"register":register.get_name(),"value":format!("0x{value:x}"),"known":state.known_registers.contains(&id),"origin":state.register_origins.get(&id)}});
    }
    // A single-instruction replay starts from the exact native pre-state and
    // retains the failed continuation check even when the logger recorded a post-PC.
    let mut header = state.header.clone();
    header["entryExecutionId"] = row["executionId"].clone();
    header["endExecutionId"] = row["executionId"].clone();
    header.as_object_mut().unwrap().remove("startingState");
    let mut registers = serde_json::Map::new();
    for (id, value) in pre_values {
        registers.insert(
            ctx.register_by_id(RegisterId(*id))?.get_name(),
            json!(format!("0x{value:x}")),
        );
    }
    header["entryRegisters"] = Value::Object(registers);
    let mut instruction = row.clone();
    instruction["sequence"] = json!(0);
    instruction.as_object_mut().unwrap().remove("nextBoundary");
    let mut omitted = Vec::new();
    if let Some(transitions) = instruction["registerTransitions"].as_array_mut()
        && transitions
            .iter()
            .any(|transition| transition["register"] == "pc")
    {
        transitions.retain(|transition| transition["register"] != "pc");
        omitted.push("recordedPostPc");
    }
    let mut raw = Vec::new();
    for record in [header, instruction] {
        serde_json::to_writer(&mut raw, &record).map_err(|error| error.to_string())?;
        raw.push(b'\n');
    }
    let footer = json!({"type":"summary","recordCount":1,"instructionCount":1,"lastExecutionId":row["executionId"],"sha256":format!("{:x}",Sha256::digest(&raw))});
    serde_json::to_writer(&mut raw, &footer).map_err(|error| error.to_string())?;
    raw.push(b'\n');
    details["reproducer"] = json!({"inputNdjson":String::from_utf8(raw).map_err(|error|error.to_string())?,"sourceExecutionId":row["executionId"],"endExecutionId":row["executionId"],"omittedChecks":omitted});
    summary["pendingDiagnostic"] = details;
    Ok(failure(
        "next_pc_mismatch",
        "computed PC differs from recorded continuation",
    ))
}

fn execute(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    record: ReplayInstruction<'_>,
    settings: &RunSettings,
    summary: &mut Value,
    control: ReplayControl<'_>,
) -> Result<Option<Value>, String> {
    let ReplayInstruction {
        row,
        transitions,
        code,
        next,
    } = record;
    let following = next;
    let opcode = u32::from_le_bytes(code.try_into().map_err(|_| "instruction_bytes")?);
    if following["type"] == "boundary"
        && (opcode & 0xffe0001f == 0xd4000001
            || opcode & 0xfc000000 == 0x94000000
            || opcode & 0xfffffc1f == 0xd63f0000)
    {
        // BL/BLR's link write belongs to the instruction, even when the callee's
        // effects are represented by the following opaque event.
        let link = opcode & 0xffe0001f != 0xd4000001;
        // BLR X30 must consume the old link value, and the callee target must
        // remain independent of the PC used to resume after the opaque event.
        let destination = if opcode & 0xfc000000 == 0x94000000 {
            let offset = i64::from((opcode << 6) as i32 >> 4);
            Some(BigUint::from(
                address(&row["absoluteAddress"])?.wrapping_add_signed(offset),
            ))
        } else if opcode & 0xfffffc1f == 0xd63f0000 {
            let target = ctx.register(&format!("x{}", (opcode >> 5) & 31))?;
            if state.borrow().known_registers.contains(&target.get_id().0) {
                Some(ctx.read_register(&target, false)?)
            } else {
                transitions
                    .iter()
                    .find(|change| change.register.get_name() == "pc")
                    .map(|change| change.after.clone())
            }
        } else {
            None
        };
        let instruction = Rc::new(RefCell::new(Instruction::at(
            address(&row["absoluteAddress"])?,
            code,
        )?));
        let before = tainted_registers(ctx)?;
        let before_memory = ctx.tainted_memory()?.clone();
        if link {
            ctx.disassemble(&mut instruction.borrow_mut())?;
            let lr = ctx.register("x30")?;
            let value = BigUint::from(address(&row["absoluteAddress"])?.wrapping_add(4));
            let node = ferriton::ast::AstContext::bitvector(&ctx.ast_context(), value, 64)?;
            ctx.create_register_expression(&instruction, &node, &lr, String::new())?;
            ctx.set_register_taint(&lr, false)?;
            let mut retained = state.borrow_mut();
            retained.known_registers.insert(lr.get_id().0);
            retained.partial_registers.remove(&lr.get_id().0);
            retained.opaque_registers.remove(&lr.get_id().0);
            let mut origin = identity(row);
            origin["kind"] = json!("nativeExecution");
            retained.register_origins.insert(lr.get_id().0, origin);
        }
        let pc = ctx.register("pc")?;
        ctx.write_register(&pc, &BigUint::from(address(&row["nextRecordedPc"])?), false)?;
        state
            .borrow_mut()
            .reconciliations
            .insert("opaqueCall".into());
        if link || !settings.targets.is_empty() {
            if let Some(observer) = state.borrow().observer.clone() {
                prepare_capture(ctx, state, row, settings)?;
                return observer
                    .borrow_mut()
                    .record_with_branch_destination(ctx, &instruction, row, destination)
                    .map(Some);
            }
            return evidence(
                ctx,
                &state.borrow(),
                row,
                &instruction,
                &before,
                &before_memory,
            );
        }
        return Ok(None);
    }
    let rollback = ctx.execution_rollback()?;
    let mut candidate = ctx.fork_execution()?;
    let mut staged = state.borrow().clone();
    staged.observer = staged
        .observer
        .as_ref()
        .map(|observer| Rc::new(RefCell::new(observer.borrow().clone())));
    let staged = Rc::new(RefCell::new(staged));
    install_callbacks(&mut candidate, &staged);
    let mut candidate_summary = summary.clone();
    let result = execute_native(
        &mut candidate,
        &staged,
        record,
        settings,
        &mut candidate_summary,
        control,
    );
    candidate.clear_callbacks();
    match result {
        Ok(evidence) => {
            commit_candidate(ctx, state, candidate, &staged);
            *summary = candidate_summary;
            Ok(evidence)
        }
        Err(error)
            if error.starts_with("cancelled:")
                || error.starts_with("deadline:")
                || error.starts_with("slice_budget:") =>
        {
            rollback()?;
            Err(error)
        }
        Err(error) => {
            let recovered = if staged.borrow().native_completed
                && error.starts_with("register_after_mismatch:")
                && u32::from_le_bytes(code.try_into().unwrap()) & !31 == 0xd50b7420
            {
                // DC ZVA's address, controls and memory evidence were validated before
                // comparing the recorded registers. An unrelated register mismatch
                // cannot make its completed zero stores unknown.
                let native = staged.borrow().native_instruction.clone().unwrap();
                commit_candidate(ctx, state, candidate, &staged);
                state
                    .borrow_mut()
                    .reconciliations
                    .insert("deterministicDcZva".into());
                Some(native)
            } else {
                // Roll back speculative effects, then invalidate their possible outputs.
                rollback()?;
                ctx.clear_callbacks();
                *ctx = ctx.fork_execution()?;
                install_callbacks(ctx, state);
                invalidate_failed(ctx, state, &mut candidate, &staged.borrow(), row, code)?;
                None
            };
            summary.as_object_mut().unwrap().remove("pendingDiagnostic");
            let evidence = apply_recorded(
                ctx,
                state,
                record,
                settings,
                summary,
                &error,
                recovered.as_ref(),
            )?;
            summary["gaps"].as_array_mut().unwrap().push(json!({"executionId":row["executionId"],"sourceLine":row["sourceLine"],"reason":error}));
            Ok(evidence)
        }
    }
}

/// Commit one candidate's context and observer while retaining callback ownership.
fn commit_candidate(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    candidate: ArmContext,
    staged: &Rc<RefCell<ReplayState>>,
) {
    ctx.clear_callbacks();
    *ctx = candidate;
    let original_observer = state.borrow().observer.clone();
    if let (Some(original), Some(candidate)) = (&original_observer, &staged.borrow().observer) {
        original.swap(candidate);
    }
    let mut committed = staged.borrow().clone();
    committed.observer = original_observer;
    *state.borrow_mut() = committed;
    install_callbacks(ctx, state);
}

fn invalidate_failed(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    candidate: &mut ArmContext,
    staged: &ReplayState,
    row: &Value,
    code: &[u8],
) -> Result<(), String> {
    let mut instruction = Instruction::at(address(&row["absoluteAddress"])?, code)?;
    let decoded = ctx.disassemble(&mut instruction).is_ok();
    let mnemonic = instruction
        .disassembly()
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_owned();
    let mut written = HashSet::new();
    let old = ctx.symbolic_registers()?;
    for (id, expression) in candidate.symbolic_registers()? {
        // Learning an MRS input changes its symbolic owner, but is not a write
        // by the rejected instruction. Its original model state survives rollback.
        if decoded
            && instruction.instruction_type() == 209
            && instruction.operands().get(1).is_some_and(|operand| {
                operand.kind() == OperandType::Register
                    && ctx
                        .parent_register(operand.register())
                        .is_ok_and(|parent| parent.get_id() == id)
            })
        {
            continue;
        }
        if old
            .get(&id)
            .is_none_or(|prior| prior.id() != expression.id())
        {
            written.insert(id.0);
        }
    }
    // The destination may not have been published when a missing input interrupted dispatch.
    // Include decoded register operands conservatively when no completed effect identifies it.
    if written.is_empty() && decoded && !instruction.is_control_flow() {
        for operand in instruction.operands() {
            if operand.kind() == OperandType::Memory {
                break;
            }
            if operand.kind() == OperandType::Register {
                written.insert(ctx.parent_register(operand.register())?.get_id().0);
            }
        }
    }
    if decoded && mnemonic == "at" {
        // AT writes PAR implicitly even though no register destination is decoded.
        written.insert(ctx.register("par_el1")?.get_id().0);
    }
    let unbounded_system = !decoded || matches!(mnemonic.as_str(), "sys" | "sysl");
    if unbounded_system {
        state.borrow_mut().system_defaults_valid = false;
        written.extend(state.borrow().known_registers.iter().copied().filter(|id| {
            ctx.register_by_id(RegisterId(*id))
                .is_ok_and(|r| is_defaulted_system_register(&r))
        }));
        written.extend(
            ctx.parent_registers()?
                .iter()
                .filter(|r| is_defaulted_system_register(r))
                .map(|r| r.get_id().0),
        );
    }
    if !decoded {
        written.extend(state.borrow().known_registers.iter().copied());
        written.extend(
            ctx.parent_registers()?
                .iter()
                .filter(|r| r.is_mutable())
                .map(|r| r.get_id().0),
        );
    }
    for id in written {
        let reg = ctx.register_by_id(RegisterId(id))?;
        if reg.get_name() == "pc" {
            continue;
        }
        ctx.concretize_register(&reg)?;
        state.borrow_mut().known_registers.remove(&id);
        state.borrow_mut().partial_registers.remove(&id);
        if is_defaulted_system_register(&reg) {
            state.borrow_mut().unknown_system_registers.insert(id);
        }
    }
    let mut possible_writes = staged.attempted_writes.clone();
    let mut unbounded_memory = !decoded || matches!(mnemonic.as_str(), "sys" | "sysl");
    if !staged.native_completed && decoded {
        let native = staged
            .native_instruction
            .as_ref()
            .map(|native| native.borrow());
        let native = native.as_deref().unwrap_or(&instruction);
        let kind = instruction.instruction_type();
        let memory = native
            .operands()
            .iter()
            .find(|op| op.kind() == OperandType::Memory);
        if (348..=372).contains(&kind) {
            // Scalar stores resolve the address before reading their data. A failed
            // source read must invalidate that range even when no store was published.
            let controls_known = ["tcr_el1", "sctlr_el1"].iter().all(|name| {
                ctx.register(name)
                    .is_ok_and(|r| state.borrow().system_available(r.get_id().0))
            });
            if let Some(memory) = memory.filter(|m| m.memory().lea().is_some() && controls_known) {
                let pair = matches!(kind, 354 | 358 | 359 | 369);
                let size = if pair {
                    let first = usize::from(matches!(kind, 354..=357 | 369..=372));
                    (native.operands()[first].bit_size() + native.operands()[first + 1].bit_size())
                        / 8
                } else {
                    memory.memory().size()
                };
                possible_writes.push((memory.memory().address(), size));
            } else {
                unbounded_memory = true;
            }
        } else if memory.is_some() && !(159..=199).contains(&kind)
            || mnemonic == "dc"
                && native.operands().first().is_some_and(|op| {
                    op.kind() == OperandType::Immediate
                        && matches!(op.immediate().get_value(), 198 | 199 | 206)
                })
        {
            // Other families can scatter, resize or derive additional destinations.
            // Without completed semantics their footprint is not bounded by one operand.
            unbounded_memory = true;
        }
    }
    let mut origin = identity(row);
    origin["kind"] = json!("unmodeledInstruction");
    origin["reason"] = json!("unknownMemoryEffect");
    for (start, size) in possible_writes {
        for offset in 0..size {
            let location = start.wrapping_add(u64::from(offset));
            ctx.concretize_memory(&MemoryAccess::new(location, 1)?)?;
            ctx.set_address_taint(location, true)?;
            let mut retained = state.borrow_mut();
            retained.known_memory.remove(&location);
            retained.stale_memory.insert(location);
            retained.memory_gaps.insert(location, origin.clone());
        }
    }
    if unbounded_memory
        || row["memoryEvents"].as_array().is_some_and(|events| {
            events
                .iter()
                .any(|e| e["direction"] == "Write" && e["address"].is_null())
        })
    {
        let known = state.borrow().known_memory.clone();
        state.borrow_mut().stale_memory.extend(known);
        state.borrow_mut().memory_invalidation = Some(origin);
    }
    Ok(())
}

fn prepare_capture(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    row: &Value,
    settings: &RunSettings,
) -> Result<(), String> {
    let observer = state.borrow().observer.clone();
    let Some(observer) = observer else {
        return Ok(());
    };
    let mut observer = observer.borrow_mut();
    if settings.targets.is_empty() {
        if row["executionId"] == settings.end_execution_id {
            prepare_output(ctx, &state.borrow(), row, settings, &mut observer, false)?;
        }
    } else {
        let schedule = observer.schedule.clone();
        if let Some(outputs) = schedule.get(row["executionId"].as_str().unwrap()) {
            for (_, output) in outputs {
                prepare_output(ctx, &state.borrow(), row, output, &mut observer, true)?;
            }
        }
    }
    Ok(())
}

fn prepare_output(
    ctx: &mut ArmContext,
    state: &ReplayState,
    row: &Value,
    settings: &RunSettings,
    observer: &mut SymbolicObserver,
    batch: bool,
) -> Result<(), String> {
    if let Some(range) = &settings.target_memory {
        let (start, size) = range.bounds()?;
        for offset in 0..size {
            let location = start + offset as u64;
            observer.memory_availability(location, state.memory_available(location));
            if !batch && state.stale_memory.contains(&location) {
                ctx.concretize_memory(&MemoryAccess::new(location, 1)?)?;
            }
        }
    } else if let Some(name) = &settings.target_register {
        for (alias, _) in register_values(ctx, name, &json!("0"))? {
            let register = ctx.parent_register(&alias)?;
            let id = register.get_id().0;
            if !state.known_registers.contains(&id)
                && register.is_mutable()
                && (!is_defaulted_system_register(&register) || !state.system_available(id))
                && (!state.partial_registers.contains_key(&id)
                    || ctx.symbolic_register(&register)?.is_none())
            {
                if batch {
                    observer.missing_output(&register, row)?;
                } else {
                    observer.unobserved_register(ctx, &register, row)?;
                }
            }
        }
    }
    Ok(())
}

fn execute_native(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    record: ReplayInstruction<'_>,
    settings: &RunSettings,
    summary: &mut Value,
    control: ReplayControl<'_>,
) -> Result<Option<Value>, String> {
    let ReplayInstruction {
        row,
        transitions,
        code,
        next,
    } = record;
    let opcode = u32::from_le_bytes(
        code.try_into()
            .map_err(|_| failure("instruction_bytes", "expected four bytes"))?,
    );
    let following = next;
    let instruction = Rc::new(RefCell::new(Instruction::at(
        address(&row["absoluteAddress"])?,
        code,
    )?));
    ctx.disassemble(&mut instruction.borrow_mut())
        .map_err(|e| failure("native_execution_error", e))?;
    state.borrow_mut().native_instruction = Some(instruction.clone());
    if opcode & !31 == 0xd50b7420
        && ctx
            .read_register(&ctx.register("dczid_el0")?, false)?
            .bit(4)
    {
        return Err(failure(
            "unsupported_instruction",
            "DC ZVA is prohibited by DCZID_EL0.DZP",
        ));
    }
    observe_system_read(ctx, state, &instruction.borrow(), transitions, row)?;
    let before = tainted_registers(ctx)?;
    let before_memory = ctx.tainted_memory()?.clone();
    let mut pre_values = HashMap::new();
    for id in state.borrow().known_registers.iter().copied() {
        pre_values.insert(
            id,
            ctx.read_register(&ctx.register_by_id(RegisterId(id))?, false)?,
        );
    }
    let processed = ctx.build_semantics(&instruction);
    state.borrow_mut().native_completed = matches!(&processed, Ok(ExecutionFault::NoFault));
    if let Some(error) = state.borrow_mut().callback_failure.take() {
        return Err(error);
    }
    match processed {
        Ok(ExecutionFault::NoFault) => {}
        Ok(_) => {
            return Err(failure(
                "unsupported_instruction",
                "native instruction returned a fault",
            ));
        }
        Err(error) => return Err(failure("native_execution_error", error)),
    }
    check_stop(control.cancelled, control.deadline)?;
    for entry in instruction.borrow().reads().entries_by_address() {
        let parent = ctx.parent_register(entry.value())?;
        if is_defaulted_system_register(&parent) {
            state.borrow_mut().known_registers.insert(parent.get_id().0);
        }
    }
    if !state.borrow().pending.is_empty() {
        return Err(failure(
            "memory_access_mismatch",
            "recorded memory access was not executed",
        ));
    }
    for (read, accesses) in [
        (true, instruction.borrow().loads().clone()),
        (false, instruction.borrow().stores().clone()),
    ] {
        let native: BTreeSet<_> = accesses
            .entries_by_address()
            .iter()
            .flat_map(|entry| {
                (0..entry.value().size())
                    .map(|offset| entry.value().address().wrapping_add(u64::from(offset)))
            })
            .collect();
        let mut recorded = BTreeSet::new();
        for event in &state.borrow().events {
            if (event["direction"] == "Read") == read {
                // An event without an address carries no coverage constraint;
                // the native operation remains responsible for its own address.
                if event["address"].is_null() {
                    continue;
                }
                let start = address(&event["address"])?;
                for offset in 0..event["declaredSize"].as_u64().unwrap_or(0) {
                    recorded.insert(start + offset);
                }
            }
        }
        // Evidence may be sparse, but a recorded range must still be executed
        // by the native instruction. Unrecorded native bytes use virtual memory.
        if !recorded.is_subset(&native) {
            return Err(failure(
                "memory_access_mismatch",
                "recorded memory coverage is not executed natively",
            ));
        }
    }
    let mut covered = HashSet::new();
    for transition in transitions {
        let parent = ctx.parent_register(&transition.register)?;
        covered.insert(parent.get_id().0);
        if ctx.read_register(&transition.register, false)? != transition.after {
            return Err(failure(
                "register_after_mismatch",
                format!("{} differs after execution", transition.register.get_name()),
            ));
        }
        state.borrow_mut().known_registers.insert(parent.get_id().0);
    }
    if !row["nextRecordedPc"].is_null()
        && following["type"] != "boundary"
        && row.get("nextBoundary").is_none()
        && ctx.read_register(&ctx.register("pc")?, false)?
            != BigUint::from(address(&row["nextRecordedPc"])?)
    {
        return Err(pc_failure(
            ctx,
            &state.borrow(),
            row,
            summary,
            &pre_values,
            opcode,
        )?);
    }
    for entry in instruction.borrow().writes().entries_by_address() {
        let parent = ctx.parent_register(entry.value())?;
        let id = parent.get_id().0;
        if !parent.is_mutable() || parent.get_name() == "pc" {
            continue;
        }
        let flag = matches!(parent.get_name().as_str(), "n" | "z" | "c" | "v");
        if !flag
            && !is_defaulted_system_register(&parent)
            && pre_values.get(&id).is_some_and(|value| {
                ctx.read_register(&parent, false)
                    .is_ok_and(|after| after != *value)
            })
            && !covered.contains(&id)
        {
            return Err(failure(
                "missing_post_state",
                format!(
                    "changed register {} lacks recorded post-state",
                    parent.get_name()
                ),
            ));
        }
        let mut retained = state.borrow_mut();
        retained.known_registers.insert(id);
        retained.unknown_system_registers.remove(&id);
        retained.unknown_flags.remove(&id);
        retained.opaque_registers.remove(&id);
        let mut writer = identity(row);
        writer["kind"] = json!("nativeExecution");
        retained.register_origins.insert(id, writer);
    }
    let observer = state.borrow().observer.clone();
    if let Some(observer) = observer {
        prepare_capture(ctx, state, row, settings)?;
        state.borrow_mut().applying = true;
        let result = observer
            .borrow_mut()
            .record(ctx, &instruction, row)
            .map(Some);
        state.borrow_mut().applying = false;
        return result;
    }
    evidence(
        ctx,
        &state.borrow(),
        row,
        &instruction,
        &before,
        &before_memory,
    )
}

fn apply_recorded(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    record: ReplayInstruction<'_>,
    settings: &RunSettings,
    summary: &mut Value,
    reason: &str,
    recovered: Option<&InstructionHandle>,
) -> Result<Option<Value>, String> {
    let ReplayInstruction {
        row, transitions, ..
    } = record;
    let policy = "unknownEffect";
    state
        .borrow_mut()
        .reconciliations
        .insert("unknownInstruction".into());
    let before = tainted_registers(ctx)?;
    let before_memory = ctx.tainted_memory()?.clone();
    // An engine failure leaves the read set unknown, so recorded effects carry conservative taint.
    let mut effects = Vec::new();
    let mut writes = Vec::new();
    let mut memory_writes = Vec::new();
    state.borrow_mut().applying = true;
    let result = (|| {
        let events = state.borrow().events.clone();
        for event in &events {
            if recovered.is_some() && event["direction"] == "Write" {
                // The recovered native stores already validated these observations.
                continue;
            }
            if event["address"].is_null() {
                continue;
            }
            let start = address(&event["address"])?;
            let values = if event["observedBytes"].is_null() {
                Vec::new()
            } else {
                bytes(&event["observedBytes"])?
            };
            if event["direction"] == "Write" {
                for offset in values.len() as u64..event["declaredSize"].as_u64().unwrap_or(0) {
                    let location = start + offset;
                    ctx.concretize_memory(&MemoryAccess::new(location, 1)?)?;
                    state.borrow_mut().known_memory.remove(&location);
                    let mut provenance = identity(row);
                    provenance["kind"] = json!("unmodeledInstruction");
                    provenance["reason"] = json!(reason);
                    state.borrow_mut().memory_gaps.insert(location, provenance);
                    ctx.set_address_taint(location, true)?;
                }
            }
            if event["direction"] == "Write" {
                memory_writes.push(json!({"address":event["address"],"size":values.len()}));
            }
            for (offset, value) in values.into_iter().enumerate() {
                let location = start + offset as u64;
                if event["direction"] == "Read"
                    && state.borrow().known_memory.contains(&location)
                    && !state.borrow().stale_memory.contains(&location)
                    && ctx.read_byte(location, false)? == value
                {
                    // Failed instruction execution does not erase an established byte
                    // definition merely because the recording observes it again.
                    continue;
                }
                ctx.write_byte(location, value, false)?;
                state.borrow_mut().known_memory.insert(location);
                if event["direction"] == "Write" {
                    state.borrow_mut().memory_gaps.remove(&location);
                }
                {
                    state.borrow_mut().stale_memory.remove(&location);
                    ctx.set_address_taint(location, true)?;
                    let mut effect = json!({"kind":"memory","address":format!("0x{location:x}"),"size":1,"bitWidth":8,"value":format!("0x{value:x}"),"variableId":null,"expressionId":null,"sourceId":format!("unknown:{}:memory:0x{location:x}",row["executionId"].as_str().unwrap_or("")),"policy":policy});
                    if event["direction"] == "Read" {
                        effect["timing"] = json!("beforeExecution");
                        if let Some(provenance) = state.borrow_mut().memory_gaps.remove(&location) {
                            effect["provenance"] = provenance;
                        }
                    }
                    if state.borrow().observer.is_some() {
                        let variable = ctx.symbolize_memory_without_callbacks(
                            &MemoryAccess::new(location, 1)?,
                            format!("unknown_{location:x}"),
                        )?;
                        effect["variableId"] = json!(variable.borrow().get_id());
                        effect["expressionId"] = json!(
                            ctx.symbolic_memory_byte(location)?
                                .map(|expression| expression.id())
                        );
                    }
                    effects.push(effect);
                }
            }
        }
        for transition in transitions {
            let parent = ctx.parent_register(&transition.register)?;
            ctx.concretize_register(&parent)?;
            ctx.write_register(&transition.register, &transition.after, false)?;
            state.borrow_mut().known_registers.insert(parent.get_id().0);
            state
                .borrow_mut()
                .unknown_system_registers
                .remove(&parent.get_id().0);
            let mut origin = identity(row);
            origin["kind"] = json!("recordedContinuation");
            origin["policy"] = json!(policy);
            state
                .borrow_mut()
                .register_origins
                .insert(parent.get_id().0, origin);
            if parent.is_mutable() && parent.get_name() != "pc" {
                ctx.set_register_taint(&parent, true)?;
                let mut effect = json!({"kind":"register","register":parent.get_name(),"bitWidth":parent.get_bit_size(),"value":format!("0x{:x}",transition.after),"variableId":null,"expressionId":null,"sourceId":format!("unknown:{}:{}",row["executionId"].as_str().unwrap_or(""),parent.get_name()),"policy":policy});
                if state.borrow().observer.is_some() {
                    let variable = ctx.symbolize_register_without_callbacks(
                        &parent,
                        format!("unknown_{}", parent.get_name()),
                    )?;
                    effect["variableId"] = json!(variable.borrow().get_id());
                    effect["expressionId"] = json!(
                        ctx.symbolic_register(&parent)?
                            .map(|expression| expression.id())
                    );
                }
                effects.push(effect);
            }
            writes.push(json!({"register":transition.register.get_name(),"parent":parent.get_name(),"postTainted":ctx.is_register_tainted(&parent)?}));
        }
        if !row["nextRecordedPc"].is_null() {
            let pc = ctx.register("pc")?;
            ctx.write_register(&pc, &BigUint::from(address(&row["nextRecordedPc"])?), false)?;
        }
        Ok::<(), String>(())
    })();
    state.borrow_mut().applying = false;
    result?;
    state.borrow_mut().pending.clear();
    increment(summary, "unknownInstructions");
    if settings.unknown_audit {
        let audit = summary["unknownAudit"].as_array_mut().unwrap();
        if audit.len() < 1024 {
            let mut item = identity(row);
            for key in ["instructionBytes", "disassembly"] {
                item[key] = row[key].clone();
            }
            item["code"] = json!(reason);
            item["policy"] = json!(policy);
            item["effectModel"] = json!(if recovered.is_some() {
                "deterministicMemoryAndRecordedRegisters"
            } else {
                "recordedEffectsOnly"
            });
            item["registers"] = json!(
                transitions
                    .iter()
                    .filter(|item| item.register.get_name() != "pc")
                    .map(|item| item.register.get_name())
                    .collect::<Vec<_>>()
            );
            item["memoryWrites"] = json!(memory_writes);
            item["taintPropagated"] = json!(true);
            item["nativeFailure"] = Value::Null;
            audit.push(item);
        } else {
            summary["unknownAuditTruncated"] = json!(true);
        }
    }
    summary["taintPassedThroughUnknown"] = json!(true);
    summary["targetDependsOnUnknown"] = json!(true);
    let observer = state.borrow().observer.clone();
    if let Some(observer) = observer {
        prepare_capture(ctx, state, row, settings)?;
        state.borrow_mut().applying = true;
        let result = observer
            .borrow_mut()
            .unknown_instruction(ctx, row, effects, recovered)
            .map(Some);
        state.borrow_mut().applying = false;
        return result;
    }
    let after = tainted_registers(ctx)?;
    let after_memory = ctx.tainted_memory()?;
    let added: Vec<_> = after
        .iter()
        .filter(|(id, _)| !before.contains_key(id))
        .map(|(_, name)| name)
        .collect();
    let cleared: Vec<_> = before
        .iter()
        .filter(|(id, _)| !after.contains_key(id))
        .map(|(_, name)| name)
        .collect();
    let mut result = identity(row);
    result["type"] = json!("evidence");
    result["unknownInstruction"] = json!(true);
    result["unknownPolicy"] = json!(policy);
    result["taintedInputs"] = json!(
        before
            .values()
            .map(|name| json!({"register":name,"parent":name}))
            .collect::<Vec<_>>()
    );
    result["nativeInstructionTainted"] = json!(false);
    result["registerWrites"] = json!(writes);
    result["taintDelta"] = json!({"added":added,"cleared":cleared});
    result["memoryAccesses"] = json!(memory_accesses(ctx, &state.borrow())?);
    result["memoryTaintDelta"] = json!({"added":ranges(after_memory.difference(&before_memory).copied()),"cleared":ranges(before_memory.difference(after_memory).copied())});
    let relevant = result["taintedInputs"]
        .as_array()
        .is_some_and(|items| !items.is_empty())
        || ["added", "cleared"].iter().any(|key| {
            result["taintDelta"][key]
                .as_array()
                .is_some_and(|items| !items.is_empty())
                || result["memoryTaintDelta"][key]
                    .as_array()
                    .is_some_and(|items| !items.is_empty())
        })
        || result["memoryAccesses"].as_array().is_some_and(|events| {
            events.iter().any(|event| {
                event["preTainted"]
                    .as_array()
                    .is_some_and(|items| !items.is_empty())
            })
        });
    if !relevant {
        return Ok(None);
    }
    Ok(Some(result))
}

fn group_call(
    summary: &mut Value,
    key: &str,
    boundary: &Value,
    preceding: Option<&Value>,
    effect: Option<&Value>,
    reason: &str,
) {
    let mut occurrence = json!({"occurrenceId":boundary["occurrenceId"],"sourceLine":boundary["sourceLine"],"nextExecutionId":boundary["nextExecutionId"],"precedingExecutionId":preceding});
    if let Some(effect) = effect {
        occurrence["effects"] = effect.clone();
    } else {
        occurrence["reason"] = json!(reason);
    }
    let groups = summary[key].as_array_mut().unwrap();
    if let Some(group) = groups.iter_mut().find(|group| {
        group["category"] == boundary["category"] && group["name"] == boundary["name"]
    }) {
        group["count"] = json!(group["count"].as_u64().unwrap_or(0) + 1);
        group["occurrences"]
            .as_array_mut()
            .unwrap()
            .push(occurrence);
    } else {
        groups.push(json!({"category":boundary["category"],"name":boundary["name"],"count":1,"occurrences":[occurrence]}));
    }
}

fn cross_boundary(
    ctx: &mut ArmContext,
    state: &Rc<RefCell<ReplayState>>,
    boundary: &Value,
    following: &Value,
    call: Option<&models::CallState>,
    summary: &mut Value,
    control: ReplayControl<'_>,
) -> Result<(), String> {
    check_stop(control.cancelled, control.deadline)?;
    if following["type"] != "instruction" && following["type"] != "boundary" {
        return Err(failure(
            "record_order",
            "external boundary lacks continuation",
        ));
    }
    let continuation = if following["type"] == "instruction" {
        &following["executionId"]
    } else {
        &following["nextExecutionId"]
    };
    if boundary["nextExecutionId"] != *continuation {
        return Err(failure(
            "record_order",
            "boundary continuation differs from adjacent record",
        ));
    }
    let preceding = call.map(|call| &call.preceding["executionId"]);
    group_call(
        summary,
        "skippedCalls",
        boundary,
        preceding,
        None,
        "opaqueCall",
    );
    summary["opaqueCalls"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"OpaqueCall","event":boundary,"precedingExecutionId":preceding}));
    let observer = state.borrow().observer.clone();
    if boundary["effectsComplete"] != true {
        let mut retained = state.borrow_mut();
        retained.memory_invalidation = Some(boundary.clone());
        retained.memory_gaps.clear();
        let known = retained.known_memory.clone();
        retained.stale_memory.extend(known);
        retained
            .stale_memory
            .extend(ctx.symbolic_memory()?.keys().copied());
        for name in (0..19)
            .map(|i| format!("x{i}"))
            .chain((0..32).map(|i| format!("q{i}")))
            .chain(["n", "z", "c", "v"].map(str::to_owned))
        {
            let register = ctx.register(&name)?;
            retained.known_registers.remove(&register.get_id().0);
            retained.partial_registers.remove(&register.get_id().0);
            retained
                .opaque_registers
                .insert(register.get_id().0, boundary.clone());
        }
    }
    let mut observed = transitions(
        ctx,
        boundary.get("registerTransitions").unwrap_or(&json!([])),
    )?;
    if !observed.iter().any(|t| {
        ctx.parent_register(&t.register)
            .is_ok_and(|p| p.get_name() == "x0")
    }) && let Some(value) = models::return_value(&boundary["result"])
    {
        let register = ctx.register("x0")?;
        observed.push(Transition {
            before: ctx.read_register(&register, false)?,
            register,
            after: value,
        });
    }
    for transition in observed {
        let parent = ctx.parent_register(&transition.register)?;
        let id = parent.get_id().0;
        let whole = parent.get_id() == transition.register.get_id();
        let known = state.borrow().known_registers.contains(&id);
        if whole {
            ctx.concretize_register(&parent)?;
        } else if !known && !state.borrow().partial_registers.contains_key(&id) {
            // A narrow observation cannot reuse the pre-call parent as its unwritten bits.
            if let Some(observer) = &observer {
                observer
                    .borrow_mut()
                    .unobserved_register(ctx, &parent, following)?;
            } else {
                ctx.concretize_register(&parent)?;
            }
        }
        ctx.write_register(&transition.register, &transition.after, false)?;
        if whole {
            let mut retained = state.borrow_mut();
            retained.known_registers.insert(id);
            retained.partial_registers.remove(&id);
            retained.opaque_registers.remove(&id);
        } else if !known {
            state
                .borrow_mut()
                .partial_registers
                .entry(id)
                .and_modify(|bits| *bits = (*bits).max(transition.register.get_bit_size()))
                .or_insert(transition.register.get_bit_size());
        }
        if let Some(observer) = &observer {
            observer.borrow_mut().recorded_register(
                ctx,
                &transition.register,
                following,
                "beforeExecution",
                json!({"kind":"OpaqueCall","boundary":boundary,"policy":"frozen"}),
            )?;
        }
    }
    if let Some(events) = boundary.get("memoryEvents") {
        validate_events(events)?;
        for event in events.as_array().ok_or("invalid opaque memory events")? {
            if event["direction"] != "Write" {
                continue;
            }
            if event["address"].is_null() {
                state.borrow_mut().memory_invalidation = Some(boundary.clone());
                let known = state.borrow().known_memory.clone();
                state.borrow_mut().stale_memory.extend(known);
                continue;
            }
            let start = address(&event["address"])?;
            let values = if event["observedBytes"].is_null() {
                vec![]
            } else {
                bytes(&event["observedBytes"])?
            };
            for offset in 0..event["declaredSize"].as_u64().unwrap_or(0) {
                let location = start + offset;
                state.borrow_mut().memory_gaps.remove(&location);
                ctx.concretize_memory(&MemoryAccess::new(location, 1)?)?;
                if let Some(value) = values.get(offset as usize) {
                    ctx.write_byte(location, *value, false)?;
                    state.borrow_mut().known_memory.insert(location);
                    state.borrow_mut().stale_memory.remove(&location);
                    if let Some(observer) = &observer {
                        observer
                            .borrow_mut()
                            .opaque_write(ctx, location, *value, following, boundary)?;
                    }
                } else {
                    state.borrow_mut().known_memory.remove(&location);
                    state.borrow_mut().stale_memory.insert(location);
                }
            }
        }
    }
    if following["type"] == "instruction" {
        let pc = ctx.register("pc")?;
        ctx.write_register(
            &pc,
            &BigUint::from(address(&following["absoluteAddress"])?),
            false,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Cursor, time::Duration};

    #[test]
    fn recorded_start_memory_target_does_not_compare_an_invented_zero() {
        let settings = RunSettings {
            source_execution_id: "64".into(),
            end_execution_id: "64".into(),
            analysis_kind: Some("pathFormula".into()),
            target_id: Some("output:64".into()),
            target_memory: Some(crate::MemoryRange {
                address: "0x2001".into(),
                size: "1".into(),
            }),
            target_bytes: Some(vec![Some("aa".into())]),
            ..Default::default()
        };
        let header = json!({"type":"header","format":"nggtui2-analysis-input","schemaVersion":1,
            "architecture":"aarch64","byteOrder":"little","traceId":"test","scopeId":"test",
            "entryExecutionId":"64","endExecutionId":"64","entryRegisters":{"pc":"0x1000"},
            "startingState":{"mode":"recorded-pre-state","memory":"recorded-reads",
                "exclusiveMonitor":"unknown","flags":"native-from-interval","unknownFlags":[],
                "globalPosition":64,"originalEntryExecutionId":"0"}});
        let instruction = json!({"type":"instruction","sequence":0,"executionId":"64","sourceLine":66,
            "absoluteAddress":"0x1000","traceOffset":"0x1000","instructionBytes":"1f2003d5",
            "disassembly":"nop","registerTransitions":[],"memoryEvents":[],"diagnostics":[],
            "nextRecordedPc":"0x1004"});
        let mut input = Vec::new();
        for row in [header, instruction] {
            serde_json::to_writer(&mut input, &row).unwrap();
            input.push(b'\n');
        }
        let seal = json!({"type":"summary","recordCount":1,"instructionCount":1,
            "lastExecutionId":"64","sha256":format!("{:x}",Sha256::digest(&input))});
        serde_json::to_writer(&mut input, &seal).unwrap();
        input.push(b'\n');
        let mut output = Vec::new();
        run_stream(
            &mut Cursor::new(input),
            &mut output,
            &settings,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(15),
            &json!({}),
            &|_| {},
        )
        .unwrap();
        let summary: Value = serde_json::from_slice(
            output
                .split(|byte| *byte == b'\n')
                .rfind(|line| !line.is_empty())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(summary["status"], "completed", "{summary}");
        assert!(summary["formula"]["value"].is_null(), "{summary}");
        assert_eq!(summary["formula"]["closure"], "unresolved");
    }

    #[test]
    fn run_records_matches_run_stream_output_and_digest() {
        let settings = RunSettings {
            source_execution_id: "64".into(),
            end_execution_id: "64".into(),
            analysis_kind: Some("pathFormula".into()),
            target_id: Some("output:64".into()),
            target_memory: Some(crate::MemoryRange {
                address: "0x2001".into(),
                size: "1".into(),
            }),
            target_bytes: Some(vec![Some("aa".into())]),
            ..Default::default()
        };
        let header = json!({"type":"header","format":"nggtui2-analysis-input","schemaVersion":1,
            "architecture":"aarch64","byteOrder":"little","traceId":"test","scopeId":"test",
            "entryExecutionId":"64","endExecutionId":"64","entryRegisters":{"pc":"0x1000"},
            "startingState":{"mode":"recorded-pre-state","memory":"recorded-reads",
                "exclusiveMonitor":"unknown","flags":"native-from-interval","unknownFlags":[],
                "globalPosition":64,"originalEntryExecutionId":"0"}});
        let instruction = json!({"type":"instruction","sequence":0,"executionId":"64","sourceLine":66,
            "absoluteAddress":"0x1000","traceOffset":"0x1000","instructionBytes":"1f2003d5",
            "disassembly":"nop","registerTransitions":[],"memoryEvents":[],"diagnostics":[],
            "nextRecordedPc":"0x1004"});
        let mut ndjson = Vec::new();
        for row in [&header, &instruction] {
            serde_json::to_writer(&mut ndjson, row).unwrap();
            ndjson.push(b'\n');
        }
        let expected_sha = format!("{:x}", Sha256::digest(&ndjson));
        let seal = json!({"type":"summary","recordCount":1,"instructionCount":1,
            "lastExecutionId":"64","sha256":expected_sha});
        serde_json::to_writer(&mut ndjson, &seal).unwrap();
        ndjson.push(b'\n');

        let deadline = Instant::now() + Duration::from_secs(15);
        let cancelled = AtomicBool::new(false);
        let mut stream_out = Vec::new();
        run_stream(
            &mut Cursor::new(ndjson),
            &mut stream_out,
            &settings,
            &cancelled,
            deadline,
            &json!({}),
            &|_| {},
        )
        .unwrap();

        let mut rows = vec![instruction].into_iter();
        let mut direct_out = Vec::new();
        let digest = run_records_to_writer(
            header,
            &mut || Ok(rows.next()),
            &mut direct_out,
            &settings,
            &cancelled,
            deadline,
            &json!({}),
            &|_| {},
        )
        .unwrap();
        assert_eq!(digest.as_deref(), Some(expected_sha.as_str()));
        assert_eq!(direct_out, stream_out);
    }
}
