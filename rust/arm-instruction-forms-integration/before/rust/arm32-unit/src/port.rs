//! ARM32 CPU state, register model and disassembly bridge.
//!
//! Numeric IDs, widths, parent links and instruction IDs are generated from the checked-in
//! Triton source snapshot (`rust/arm32-unit/data/mapping.rs`). Runtime behavior lives here.

use capstone::arch::arm::{ArmCC, ArmInsn, ArmOperandType, ArmShift};
use capstone::prelude::*;
use ferriton_architecture_values_core::{
    DecodedHeader, DecodedMemoryOperand, DecodedOperandValue, Immediate as SharedImmediate,
    InstructionUpdate, Register as SharedRegister, RegisterId,
};
use ferriton_arm_operands_core::ArmOperandProperties;
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[path = "../data/mapping.rs"]
mod generated;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RegKind {
    Full,
    Flag,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Reg {
    id: u32,
    parent: u32,
    bits: u32,
    size: u32,
    mutable: bool,
    kind: RegKind,
}

impl Reg {
    fn name(self) -> &'static str {
        generated::REGISTER_ROWS
            .iter()
            .find(|r| r.0 == self.id)
            .map_or("unknown", |r| r.1)
    }
}

fn register_named(name: &str) -> Option<Reg> {
    let name = name.to_ascii_lowercase();
    let row = generated::REGISTER_ROWS.iter().find(|r| r.1 == name)?;
    Some(Reg {
        id: row.0,
        parent: row.2,
        bits: row.3,
        size: row.3 / 8,
        mutable: row.4,
        kind: if row.3 == 1 {
            RegKind::Flag
        } else {
            RegKind::Full
        },
    })
}

fn invalid_register() -> Reg {
    Reg {
        id: 0,
        parent: 0,
        bits: 1,
        size: 0,
        mutable: true,
        kind: RegKind::Full,
    }
}

fn flag_shift(r: Reg) -> u32 {
    match r.name() {
        "n" => 31,
        "z" => 30,
        "c" => 29,
        _ => 28,
    }
}

fn register_json(r: Reg) -> Value {
    register_with_properties(r, &ArmOperandProperties::new())
}

fn register_with_properties(r: Reg, properties: &ArmOperandProperties) -> Value {
    json!({"id":r.id,"name":r.name(),"parent":r.parent,"bits":r.bits,"size":r.size,
    "high":r.bits-1,"low":0,"mutable":r.mutable,"shift":properties.get_shift_type(),
    "shift_value":properties.get_shift_immediate(),"shift_register":properties.get_shift_register(),
    "extend":properties.get_extend_type(),"extend_size":properties.get_extend_size(),"vas":properties.get_vas_type(),"vector_index":properties.get_vector_index(),"subtracted":properties.is_subtracted()})
}

#[derive(Default)]
struct Cpu {
    registers: BTreeMap<u32, u128>,
    memory: BTreeMap<u64, u8>,
    exclusive: BTreeMap<u64, ()>,
    thumb: bool,
    it: Vec<bool>,
    it_index: usize,
    it_condition: u32,
    arm_decoder: Option<Capstone>,
    thumb_decoder: Option<Capstone>,
    callbacks: usize,
    events: Vec<Value>,
}

impl Cpu {
    fn record_callback(&mut self, event: Value) {
        for _ in 0..self.callbacks {
            self.events.push(event.clone());
        }
    }

    fn read_register(&mut self, r: Reg) -> u128 {
        self.record_callback(json!(["read_reg", r.id]));
        self.read_register_unobserved(r)
    }
    fn read_register_unobserved(&self, r: Reg) -> u128 {
        if r.kind == RegKind::Flag {
            (self.registers.get(&1301).copied().unwrap_or(0) >> flag_shift(r)) & 1
        } else {
            self.registers.get(&r.id).copied().unwrap_or(0)
        }
    }
    fn write_register(&mut self, r: Reg, value: u128) {
        self.record_callback(json!(["write_reg", r.id, format!("0x{value:x}")]));
        self.write_register_unobserved(r, value);
    }
    fn write_register_unobserved(&mut self, r: Reg, value: u128) {
        if r.kind == RegKind::Flag {
            let old = self.registers.get(&1301).copied().unwrap_or(0);
            let mask = 1u128 << flag_shift(r);
            self.registers
                .insert(1301, if value == 0 { old & !mask } else { old | mask });
        } else if r.id == 1300 {
            if value & 1 != 0 {
                self.thumb = true;
            }
            self.registers.insert(r.id, value & !1);
        } else {
            self.registers.insert(r.id, value);
        }
    }
    fn read_area(&mut self, address: u64, size: usize) -> Vec<u8> {
        (0..size)
            .map(|i| {
                let a = address.wrapping_add(i as u64);
                self.record_callback(json!(["read_mem", format!("0x{a:x}"), 1]));
                self.read_byte_unobserved(a)
            })
            .collect()
    }
    fn write_area(&mut self, address: u64, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            let a = address.wrapping_add(i as u64);
            self.record_callback(json!([
                "write_mem",
                format!("0x{a:x}"),
                1,
                format!("0x{b:x}")
            ]));
            self.memory.insert(a, *b);
        }
    }
    fn read_value(&mut self, address: u64, size: usize) -> Result<BigUint, String> {
        if size == 0 || size > 64 {
            return Err("Cpu:Arm32Cpu::getConcreteMemoryValue(): Invalid size memory.".into());
        }
        self.record_callback(json!(["read_mem", format!("0x{address:x}"), size]));
        Ok(self.read_value_unobserved(address, size))
    }
    fn read_byte_unobserved(&self, address: u64) -> u8 {
        self.memory.get(&address).copied().unwrap_or(0)
    }
    fn read_value_unobserved(&self, address: u64, size: usize) -> BigUint {
        let mut bytes = [0; 64];
        for (offset, byte) in bytes[..size].iter_mut().enumerate() {
            *byte = self.read_byte_unobserved(address.wrapping_add(offset as u64));
        }
        BigUint::from_bytes_le(&bytes[..size])
    }
    fn validate_write_value(size: usize, value: &BigUint) -> Result<(), String> {
        if size == 0 || size > 64 {
            return Err("Cpu:Arm32Cpu::setConcreteMemoryValue(): Invalid size memory.".into());
        }
        if value.bits() > size as u64 * 8 {
            return Err("Register:Arm32Cpu::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access.".into());
        }
        Ok(())
    }
    fn write_value(&mut self, address: u64, size: usize, value: &BigUint) -> Result<(), String> {
        Self::validate_write_value(size, value)?;
        self.record_callback(json!([
            "write_mem",
            format!("0x{address:x}"),
            size,
            format!("0x{value:x}")
        ]));
        self.write_value_unobserved(address, size, value);
        Ok(())
    }
    fn write_value_unobserved(&mut self, address: u64, size: usize, value: &BigUint) {
        let mut bytes = value.to_bytes_le();
        bytes.resize(size, 0);
        self.write_area_unobserved(address, &bytes);
    }
    fn write_area_unobserved(&mut self, address: u64, bytes: &[u8]) {
        for (i, &byte) in bytes.iter().enumerate() {
            self.memory.insert(address.wrapping_add(i as u64), byte);
        }
    }
    fn clear(&mut self) {
        self.registers.clear();
        self.memory.clear();
        self.callbacks = 0;
    }
}

/// A register in the ARM32 architecture model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Register(Reg);

impl Register {
    pub fn id(self) -> u32 {
        self.0.id
    }

    pub fn name(self) -> String {
        self.0.name().to_string()
    }

    pub fn parent_id(self) -> u32 {
        self.0.parent
    }

    pub fn bit_size(self) -> u32 {
        self.0.bits
    }

    pub fn size(self) -> u32 {
        self.0.size
    }

    pub fn is_mutable(self) -> bool {
        self.0.mutable
    }

    pub fn overlaps(self, other: Self) -> bool {
        let low = |r: Reg| match r.kind {
            RegKind::Flag => match r.name() {
                "n" => 31,
                "z" => 30,
                "c" => 29,
                _ => 28,
            },
            _ => 0,
        };
        let high = |r: Reg| {
            if r.kind == RegKind::Flag {
                low(r)
            } else {
                r.bits - 1
            }
        };
        self.0.parent == other.0.parent
            && low(self.0) <= high(other.0)
            && low(other.0) <= high(self.0)
    }
}

/// Concrete ARM32 register, memory, exclusive-tag, and instruction-decoding state.
#[derive(Default)]
pub struct Arm32Cpu {
    cpu: Cpu,
}

impl Arm32Cpu {
    /// Copy `source` physical registers, sparse bytes and tags, retaining this CPU's Thumb/IT state.
    pub fn assign_concrete_state(&mut self, source: &Self) {
        self.cpu.registers.clone_from(&source.cpu.registers);
        self.cpu.memory.clone_from(&source.cpu.memory);
        self.cpu.exclusive.clone_from(&source.cpu.exclusive);
    }

    /// Borrow every defined physical byte, including explicitly stored zeros.
    pub fn concrete_memory(&self) -> &BTreeMap<u64, u8> {
        &self.cpu.memory
    }

    /// Snapshot physical registers, memory and exclusive tags, with fresh ARM decoder state.
    /// Native CPU assignment omits Thumb and IT state; copying them changes block simplification.
    pub fn concrete_snapshot(&self) -> Self {
        Self {
            cpu: Cpu {
                registers: self.cpu.registers.clone(),
                memory: self.cpu.memory.clone(),
                exclusive: self.cpu.exclusive.clone(),
                ..Cpu::default()
            },
        }
    }
}

impl ferriton_architecture_values_core::RegisterSource for Arm32Cpu {
    fn get_register(
        &self,
        id: ferriton_architecture_values_core::RegisterId,
    ) -> Result<ferriton_architecture_values_core::Register, String> {
        let row = generated::REGISTER_ROWS
            .iter()
            .find(|row| row.0 == id.0)
            .ok_or("Arm32Cpu::getRegister(): Invalid register for this architecture.")?;
        ferriton_architecture_values_core::Register::new(
            id,
            row.1.into(),
            ferriton_architecture_values_core::RegisterId(row.2),
            row.3 - 1,
            0,
            row.4,
        )
    }
}

impl ferriton_architecture_values_core::MemoryState for Arm32Cpu {
    fn gpr_bit_size(&self) -> u32 {
        Arm32Cpu::gpr_bit_size(self)
    }

    fn read_concrete_memory_value(&self, address: u64, size: usize) -> Result<BigUint, String> {
        validate_memory_access_size(size)?;
        Ok(self.cpu.read_value_unobserved(address, size))
    }

    fn write_concrete_memory_value(
        &mut self,
        address: u64,
        size: usize,
        value: &BigUint,
    ) -> Result<(), String> {
        validate_memory_access_size(size)?;
        Cpu::validate_write_value(size, value)?;
        self.cpu.write_value_unobserved(address, size, value);
        Ok(())
    }

    fn write_concrete_memory_operand(
        &mut self,
        address: u64,
        size: usize,
        bits: u32,
        value: &BigUint,
    ) -> Result<(), String> {
        Self::validate_concrete_memory_operand(size, bits, value)?;
        let mut bytes = value.to_bytes_le();
        bytes.resize(size, 0);
        self.cpu.write_area_unobserved(address, &bytes);
        Ok(())
    }

    fn read_concrete_memory_area(&self, address: u64, size: usize) -> Vec<u8> {
        (0..size)
            .map(|i| {
                self.cpu
                    .read_byte_unobserved(address.wrapping_add(i as u64))
            })
            .collect()
    }

    fn write_concrete_memory_area(&mut self, address: u64, bytes: &[u8]) {
        self.cpu.write_area_unobserved(address, bytes);
    }

    fn is_concrete_memory_defined(&self, address: u64, size: usize) -> bool {
        self.is_concrete_memory_value_defined(address, size)
    }

    fn clear_concrete_memory(&mut self, address: u64, size: usize) {
        self.clear_concrete_memory_value(address, size);
    }
}

impl ferriton_architecture_values_core::RegisterState for Arm32Cpu {
    fn register_count(&self) -> usize {
        ferriton_architecture_values_core::REGISTER_ID_COUNT
    }

    fn read_concrete_register_value(
        &mut self,
        id: ferriton_architecture_values_core::RegisterId,
    ) -> Result<BigUint, String> {
        let register = generated::REGISTER_ROWS
            .iter()
            .find(|row| row.0 == id.0)
            .and_then(|row| register_named(row.1))
            .ok_or("Arm32Cpu::getRegister(): Invalid register for this architecture.")?;
        Ok(BigUint::from(self.cpu.read_register_unobserved(register)))
    }

    fn write_concrete_register_value(
        &mut self,
        id: ferriton_architecture_values_core::RegisterId,
        value: &BigUint,
    ) -> Result<(), String> {
        let register = generated::REGISTER_ROWS
            .iter()
            .find(|row| row.0 == id.0)
            .and_then(|row| register_named(row.1))
            .ok_or("Arm32Cpu::getRegister(): Invalid register for this architecture.")?;
        Self::validate_concrete_register_write(register.bits, value)?;
        let value = value
            .to_u128()
            .ok_or_else(|| "ValueError: invalid register value".to_string())?;
        self.cpu.write_register_unobserved(register, value);
        Ok(())
    }
}

impl Arm32Cpu {
    /// Check the operand width before a concrete register write.
    pub fn validate_concrete_register_write(bits: u32, value: &BigUint) -> Result<(), String> {
        if value.bits() > u64::from(bits) {
            return Err("Register:Arm32Cpu::setConcreteRegisterValue(): You cannot set this concrete value (too big) to this register.".into());
        }
        Ok(())
    }

    /// Check a scalar access before dispatching a concrete memory write.
    pub fn validate_concrete_memory_write(size: usize, value: &BigUint) -> Result<(), String> {
        Cpu::validate_write_value(size, value)
    }

    /// Validate operand `bits` before byte `size`, preserving native memory error precedence.
    pub fn validate_concrete_memory_operand(
        size: usize,
        bits: u32,
        value: &BigUint,
    ) -> Result<(), String> {
        if value.bits() > u64::from(bits) {
            return Err("Register:Arm32Cpu::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access.".into());
        }
        if size == 0 || size > 64 {
            return Err("Cpu:Arm32Cpu::setConcreteMemoryValue(): Invalid size memory.".into());
        }
        Ok(())
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, name: &str) -> Result<Register, String> {
        register_named(name).map(Register).ok_or_else(|| {
            "Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture.".into()
        })
    }

    pub fn all_registers(&self) -> Vec<Register> {
        generated::REGISTER_ROWS
            .iter()
            .filter_map(|row| register_named(row.1).map(Register))
            .collect()
    }

    pub fn parent_registers(&self) -> Vec<Register> {
        generated::REGISTER_ROWS
            .iter()
            .filter(|row| row.0 == row.2)
            .filter_map(|row| register_named(row.1).map(Register))
            .collect()
    }

    pub fn program_counter(&self) -> Register {
        Register(register_named("pc").unwrap())
    }

    pub fn stack_pointer(&self) -> Register {
        Register(register_named("sp").unwrap())
    }

    pub fn gpr_bit_size(&self) -> u32 {
        32
    }

    pub fn gpr_size(&self) -> u32 {
        4
    }

    pub fn is_thumb(&self) -> bool {
        self.cpu.thumb
    }

    pub fn set_thumb(&mut self, thumb: bool) {
        self.cpu.thumb = thumb;
    }

    pub fn get_concrete_register_value(&mut self, register: Register) -> BigUint {
        BigUint::from(self.cpu.read_register(register.0))
    }

    pub fn set_concrete_register_value(
        &mut self,
        register: Register,
        value: &BigUint,
    ) -> Result<(), String> {
        Self::validate_concrete_register_write(register.0.bits, value)?;
        let value = value
            .to_u128()
            .ok_or_else(|| "ValueError: invalid register value".to_string())?;
        self.cpu.write_register(register.0, value);
        Ok(())
    }

    pub fn get_concrete_memory_value(
        &mut self,
        address: u64,
        size: usize,
    ) -> Result<BigUint, String> {
        validate_memory_access_size(size)?;
        self.cpu.read_value(address, size)
    }

    pub fn set_concrete_memory_value(
        &mut self,
        address: u64,
        size: usize,
        value: &BigUint,
    ) -> Result<(), String> {
        validate_memory_access_size(size)?;
        self.cpu.write_value(address, size, value)
    }

    pub fn get_concrete_memory_area_value(&mut self, address: u64, size: usize) -> Vec<u8> {
        self.cpu.read_area(address, size)
    }

    pub fn set_concrete_memory_area_value(&mut self, address: u64, bytes: &[u8]) {
        self.cpu.write_area(address, bytes);
    }

    pub fn is_concrete_memory_value_defined(&self, address: u64, size: usize) -> bool {
        (0..size).all(|i| {
            self.cpu
                .memory
                .contains_key(&address.wrapping_add(i as u64))
        })
    }

    pub fn clear_concrete_memory_value(&mut self, address: u64, size: usize) {
        for i in 0..size {
            self.cpu.memory.remove(&address.wrapping_add(i as u64));
        }
    }

    pub fn set_memory_exclusive_tag(&mut self, address: u64, size: usize, tagged: bool) {
        for i in 0..size {
            let byte = address.wrapping_add(i as u64);
            if tagged {
                self.cpu.exclusive.insert(byte, ());
            } else {
                self.cpu.exclusive.remove(&byte);
            }
        }
    }

    pub fn is_memory_exclusive(&self, address: u64, size: usize) -> bool {
        (0..size).any(|i| {
            self.cpu
                .exclusive
                .contains_key(&address.wrapping_add(i as u64))
        })
    }

    pub fn clear(&mut self) {
        self.cpu.clear();
    }

    /// Decode at resolved `address` with the handle selected before caller callbacks.
    /// Emit each instruction write, retaining live Thumb/IT state when a later stage fails.
    pub fn disassemble_updates(
        &mut self,
        code: &[u8],
        address: u64,
        selected_thumb: bool,
        mut emit: impl FnMut(InstructionUpdate) -> Result<(), String>,
    ) -> Result<(), String> {
        if code.is_empty() {
            return Err("Arm32Cpu::disassembly(): Opcode and opcodeSize must be definied.".into());
        }
        decode_resolved(&mut self.cpu, code, address, selected_thumb, &mut emit)
            .map(|_| ())
            .map_err(|error| {
                error
                    .strip_prefix("Disassembly:")
                    .unwrap_or(&error)
                    .to_owned()
            })
    }

    pub fn disassemble(&mut self, code: &[u8], address: Option<u64>) -> Result<Value, String> {
        let mut value = self.disassemble_with_properties(code, address)?;
        legacy_visible(&mut value);
        Ok(value)
    }

    pub fn disassemble_with_properties(
        &mut self,
        code: &[u8],
        address: Option<u64>,
    ) -> Result<Value, String> {
        let mut op = json!({"op":"decode", "code":hex::encode(code)});
        if let Some(address) = address {
            op["address"] = json!(format!("0x{address:x}"));
        }
        decode(&mut self.cpu, &op)
    }
}

fn number(v: &Value, field: &str) -> Result<u64, String> {
    let s = v
        .as_str()
        .ok_or_else(|| format!("TypeError:{field} must be a string"))?;
    parse_unsigned(s).map_err(|_| format!("ValueError:invalid {field}"))
}
fn big(v: &Value) -> Result<BigUint, String> {
    let s = v.as_str().ok_or("TypeError: value must be a string")?;
    let value = parse_big_unsigned(s).ok_or("ValueError: invalid integer")?;
    if value.bits() > 512 {
        return Err("OverflowError:triton::bindings::python::PyLong_AsUint512(): long int too large to convert.".into());
    }
    Ok(value)
}
fn parse_unsigned(value: &str) -> Result<u64, ()> {
    let (digits, radix) = if let Some(s) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        (s, 16)
    } else if let Some(s) = value
        .strip_prefix("0o")
        .or_else(|| value.strip_prefix("0O"))
    {
        (s, 8)
    } else if let Some(s) = value
        .strip_prefix("0b")
        .or_else(|| value.strip_prefix("0B"))
    {
        (s, 2)
    } else {
        (value, 10)
    };
    u64::from_str_radix(digits, radix).map_err(|_| ())
}
fn parse_big_unsigned(value: &str) -> Option<BigUint> {
    let (digits, radix) = if let Some(s) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        (s, 16)
    } else if let Some(s) = value
        .strip_prefix("0o")
        .or_else(|| value.strip_prefix("0O"))
    {
        (s, 8)
    } else if let Some(s) = value
        .strip_prefix("0b")
        .or_else(|| value.strip_prefix("0B"))
    {
        (s, 2)
    } else {
        (value, 10)
    };
    BigUint::parse_bytes(digits.as_bytes(), radix)
}

fn decode_from_hex(value: &str) -> Result<Vec<u8>, String> {
    let mut output = Vec::with_capacity(value.len() / 2);
    let mut high = None;
    for (position, ch) in value.chars().enumerate() {
        if ch.is_ascii_whitespace() {
            if high.is_some() {
                return Err(format!(
                    "ValueError:non-hexadecimal number found in fromhex() arg at position {position}"
                ));
            }
            continue;
        }
        let digit = ch.to_digit(16).filter(|_| ch.is_ascii()).ok_or_else(|| {
            format!(
                "ValueError:non-hexadecimal number found in fromhex() arg at position {position}"
            )
        })? as u8;
        if let Some(hi) = high.take() {
            output.push((hi << 4) | digit);
        } else {
            high = Some(digit);
        }
    }
    if high.is_some() {
        return Err(
            "ValueError:fromhex() arg must contain an even number of hexadecimal digits".into(),
        );
    }
    Ok(output)
}

fn validate_memory_access_size(size: usize) -> Result<(), String> {
    if size == 0 {
        return Err("MemoryAccess:MemoryAccess::MemoryAccess(): size cannot be zero.".into());
    }
    if !matches!(size, 1 | 2 | 4 | 8 | 10 | 16 | 32 | 64) {
        return Err("MemoryAccess:MemoryAccess::MemoryAccess(): size must be aligned.".into());
    }
    Ok(())
}
fn imm(value: i64, size: usize) -> Value {
    let properties = ArmOperandProperties::new();
    let bits = if size == 0 { 1 } else { size * 8 };
    let n = if bits >= 64 {
        value as u64
    } else {
        (value as u64) & ((1u64 << bits) - 1)
    };
    json!({"value":format!("0x{n:x}"),"size":size,"bits":bits,"shift":properties.get_shift_type(),
    "shift_value":properties.get_shift_immediate(),"shift_register":properties.get_shift_register()})
}
fn shifted_properties(shift: ArmShift, subtracted: bool) -> Result<ArmOperandProperties, String> {
    let (kind, immediate, register) = match shift {
        ArmShift::Invalid => (0, 0, 0),
        ArmShift::Asr(v) => (1, v, 0),
        ArmShift::Lsl(v) => (2, v, 0),
        ArmShift::Lsr(v) => (3, v, 0),
        ArmShift::Ror(v) => (4, v, 0),
        ArmShift::Rrx(_) => (5, 1, 0),
        ArmShift::AsrReg(v) => (6, 0, generated::capstone_register_id(u32::from(v.0))),
        ArmShift::LslReg(v) => (7, 0, generated::capstone_register_id(u32::from(v.0))),
        ArmShift::LsrReg(v) => (8, 0, generated::capstone_register_id(u32::from(v.0))),
        ArmShift::RorReg(v) => (9, 0, generated::capstone_register_id(u32::from(v.0))),
        ArmShift::RrxReg(_) => {
            return Err("Disassembly:Arm32Cpu::disassembly(): Invalid shift type.".into());
        }
    };
    let mut properties = ArmOperandProperties::new();
    properties
        .set_shift_type(kind)
        .map_err(|error| format!("RuntimeError: {error}"))?;
    properties.set_shift_immediate(immediate);
    properties.set_shift_register(register);
    properties.set_subtracted(subtracted);
    Ok(properties)
}

fn shifted_register(r: Reg, shift: ArmShift, subtracted: bool) -> Result<Value, String> {
    let properties = shifted_properties(shift, subtracted)?;
    let mut out = register_with_properties(r, &properties);
    out["subtracted"] = json!(properties.is_subtracted());
    Ok(out)
}

fn capstone_register(id: capstone::RegId) -> Reg {
    let id = generated::capstone_register_id(u32::from(id.0));
    generated::REGISTER_ROWS
        .iter()
        .find(|r| r.0 == id)
        .and_then(|r| register_named(r.1))
        .unwrap_or_else(invalid_register)
}

fn decoded_register(r: Reg, properties: &ArmOperandProperties) -> Result<SharedRegister, String> {
    let mut value = SharedRegister::new(
        RegisterId(r.id),
        r.name().into(),
        RegisterId(r.parent),
        r.bits - 1,
        0,
        r.mutable,
    )?;
    *value.properties_mut() = *properties;
    Ok(value)
}

fn decoded_immediate(
    value: i64,
    size: usize,
    properties: &ArmOperandProperties,
) -> Result<SharedImmediate, String> {
    let mut result = if size == 0 {
        SharedImmediate::default()
    } else {
        SharedImmediate::new(value as u64, size as u32)?
    };
    *result.properties_mut() = *properties;
    Ok(result)
}

fn emit_operand(
    (json, value): (Value, Option<DecodedOperandValue>),
    operands: &mut Vec<Value>,
    emit: &mut dyn FnMut(InstructionUpdate) -> Result<(), String>,
) -> Result<(), String> {
    if let Some(value) = value {
        emit(InstructionUpdate::Operand(Box::new(value)))?;
    }
    operands.push(json);
    Ok(())
}

fn operand(
    raw: capstone::arch::arm::ArmOperand,
    instruction: ArmInsn,
    thumb: bool,
    address: u64,
) -> Result<(Value, Option<DecodedOperandValue>), String> {
    match raw.op_type {
        ArmOperandType::Reg(id) => {
            let properties = shifted_properties(raw.shift, raw.subtracted)?;
            Ok((
                json!({"reg": shifted_register(capstone_register(id), raw.shift, raw.subtracted)?}),
                Some(DecodedOperandValue::Register(decoded_register(
                    capstone_register(id),
                    &properties,
                )?)),
            ))
        }
        ArmOperandType::Imm(v) => {
            let mut properties = ArmOperandProperties::new();
            properties.set_subtracted(raw.subtracted);
            let mut out = imm(i64::from(v), 4);
            out["subtracted"] = json!(properties.is_subtracted());
            Ok((
                json!({"imm": out}),
                Some(DecodedOperandValue::Immediate(decoded_immediate(
                    i64::from(v),
                    4,
                    &properties,
                )?)),
            ))
        }
        ArmOperandType::Mem(m) => {
            let size = match instruction {
                ArmInsn::ARM_INS_LDRB
                | ArmInsn::ARM_INS_LDRSB
                | ArmInsn::ARM_INS_STRB
                | ArmInsn::ARM_INS_TBB => 1,
                ArmInsn::ARM_INS_LDRH
                | ArmInsn::ARM_INS_LDRSH
                | ArmInsn::ARM_INS_STRH
                | ArmInsn::ARM_INS_TBH => 2,
                _ => 4,
            };
            let base = capstone_register(m.base());
            let index = capstone_register(m.index());
            let scale = if index.id != 0 { imm(1, 4) } else { imm(0, 0) };
            let relative = if base.id == 1300 {
                let pc = address.wrapping_add(if thumb { 4 } else { 8 });
                if matches!(instruction, ArmInsn::ARM_INS_TBB | ArmInsn::ARM_INS_TBH) {
                    pc
                } else {
                    pc & 0xffff_fffc
                }
            } else {
                0
            };
            let defaults = ArmOperandProperties::new();
            let typed = DecodedMemoryOperand {
                bits: size * 8,
                pc_relative: relative,
                base: decoded_register(base, &defaults)?,
                index: decoded_register(index, &shifted_properties(raw.shift, raw.subtracted)?)?,
                segment: SharedRegister::default(),
                displacement: decoded_immediate(i64::from(m.disp()), 4, &defaults)?,
                scale: decoded_immediate(
                    i64::from(index.id != 0),
                    if index.id != 0 { 4 } else { 0 },
                    &defaults,
                )?,
            };
            Ok((
                json!({"mem": {"address":"0x0", "pc_relative":format!("0x{relative:x}"), "bits":size*8,"size":size,
                "base":register_json(base), "index":shifted_register(index, raw.shift, raw.subtracted)?,
                "segment":register_json(invalid_register()), "disp":imm(i64::from(m.disp()),4), "scale":scale}}),
                Some(DecodedOperandValue::Memory(Box::new(typed))),
            ))
        }
        _ => Err("Disassembly:Arm32Cpu::disassembly(): Invalid operand.".into()),
    }
}

fn condition(v: ArmCC) -> u32 {
    match v {
        ArmCC::ARM_CC_INVALID => 0,
        ArmCC::ARM_CC_AL => 1,
        ArmCC::ARM_CC_EQ => 2,
        ArmCC::ARM_CC_GE => 3,
        ArmCC::ARM_CC_GT => 4,
        ArmCC::ARM_CC_HI => 5,
        ArmCC::ARM_CC_HS => 6,
        ArmCC::ARM_CC_LE => 7,
        ArmCC::ARM_CC_LO => 8,
        ArmCC::ARM_CC_LS => 9,
        ArmCC::ARM_CC_LT => 10,
        ArmCC::ARM_CC_MI => 11,
        ArmCC::ARM_CC_NE => 12,
        ArmCC::ARM_CC_PL => 13,
        ArmCC::ARM_CC_VC => 14,
        ArmCC::ARM_CC_VS => 15,
    }
}

fn invert_condition(cc: u32) -> u32 {
    match cc {
        1 => 1,
        2 => 12,
        12 => 2,
        3 => 10,
        10 => 3,
        4 => 7,
        7 => 4,
        5 => 9,
        9 => 5,
        6 => 8,
        8 => 6,
        11 => 13,
        13 => 11,
        14 => 15,
        15 => 14,
        _ => 0,
    }
}

fn decode(cpu: &mut Cpu, op: &Value) -> Result<Value, String> {
    let code = op
        .get("code")
        .and_then(Value::as_str)
        .ok_or("TypeError: code must be a string")?;
    let bytes = decode_from_hex(code)?;
    if bytes.is_empty() {
        return Err(
            "Disassembly:Arm32Cpu::disassembly(): Opcode and opcodeSize must be definied.".into(),
        );
    }
    let requested = op
        .get("address")
        .map(|v| number(v, "address"))
        .transpose()?
        .unwrap_or(0);
    let address = if requested == 0 {
        // Address zero triggers the same PC-read callback as the original CPU.
        cpu.read_register(register_named("pc").ok_or("Cpu:missing program counter")?) as u64
    } else {
        requested
    };
    decode_resolved(cpu, &bytes, address, cpu.thumb, &mut |_| Ok(()))
}

fn decode_resolved(
    cpu: &mut Cpu,
    bytes: &[u8],
    address: u64,
    selected_thumb: bool,
    emit: &mut dyn FnMut(InstructionUpdate) -> Result<(), String>,
) -> Result<Value, String> {
    let thumb = cpu.thumb;
    let decoder = if selected_thumb {
        &mut cpu.thumb_decoder
    } else {
        &mut cpu.arm_decoder
    };
    if decoder.is_none() {
        *decoder = Some(
            Capstone::new()
                .arm()
                .mode(if selected_thumb {
                    arch::arm::ArchMode::Thumb
                } else {
                    arch::arm::ArchMode::Arm
                })
                .detail(true)
                .build()
                .map_err(|e| format!("Disassembly:{e}"))?,
        );
    }
    let cs = decoder.as_ref().ok_or("Disassembly:missing decoder")?;
    // Triton decodes the whole supplied buffer, retaining Capstone IT state, but returns only instruction zero.
    let instructions = cs
        .disasm_all(bytes, address)
        .map_err(|e| format!("Disassembly:{e}"))?;
    let insn = instructions
        .iter()
        .next()
        .ok_or("Disassembly:Arm32Cpu::disassembly(): Failed to disassemble the given code.")?;
    let detail = cs
        .insn_detail(insn)
        .map_err(|e| format!("Disassembly:{e}"))?;
    let arch_detail = detail.arch_detail();
    let arm = arch_detail.arm().ok_or("Disassembly:invalid ARM detail")?;
    let instruction = ArmInsn::from(insn.id().0);
    let mut cc = condition(arm.cc());
    let mut flags = arm.update_flags();
    let mnemonic = insn.mnemonic().unwrap_or_default();
    let mut text = mnemonic.to_string();
    if instruction == ArmInsn::ARM_INS_IT || arm.operands().len() != 0 {
        text.push(' ');
        text.push_str(insn.op_str().unwrap_or_default());
    }
    emit(InstructionUpdate::Header(Box::new(DecodedHeader {
        architecture: 2,
        instruction_type: generated::instruction_id(insn.id().0),
        size: insn.bytes().len() as u32,
        disassembly: text.clone(),
        condition: cc,
        write_back: arm.writeback(),
        update_flags: flags,
        thumb: Some(thumb),
        opcode: Some(insn.bytes().to_vec()),
    })))?;
    if instruction == ArmInsn::ARM_INS_IT {
        if cpu.it_index < cpu.it.len() {
            return Err(
                "Disassembly:Arm32Cpu::disassembly(): Nested IT instructions are not allowed."
                    .into(),
            );
        }
        cpu.it = mnemonic.bytes().skip(1).map(|b| b == b't').collect();
        cpu.it_index = 0;
        cpu.it_condition = cc;
    } else if let Some(t) = cpu.it.get(cpu.it_index) {
        cc = if *t {
            cpu.it_condition
        } else {
            invert_condition(cpu.it_condition)
        };
        if insn.bytes().len() == 2
            && !matches!(
                instruction,
                ArmInsn::ARM_INS_CMP | ArmInsn::ARM_INS_CMN | ArmInsn::ARM_INS_TST
            )
        {
            flags = false;
        }
        cpu.it_index += 1;
    }
    // State above advances even if operand conversion below fails.
    emit(InstructionUpdate::Condition(cc))?;
    emit(InstructionUpdate::UpdateFlags(flags))?;
    let mut operands = Vec::new();
    for raw in arm.operands() {
        emit_operand(
            operand(raw, instruction, thumb, address)?,
            &mut operands,
            emit,
        )?;
    }
    if matches!(
        instruction,
        ArmInsn::ARM_INS_ADC | ArmInsn::ARM_INS_RSC | ArmInsn::ARM_INS_SBC
    ) && text.as_bytes().get(3) != Some(&b's')
    {
        flags = false;
        emit(InstructionUpdate::UpdateFlags(false))?;
    }
    if thumb
        && operands.len() == 2
        && matches!(
            instruction,
            ArmInsn::ARM_INS_ADC
                | ArmInsn::ARM_INS_ADD
                | ArmInsn::ARM_INS_AND
                | ArmInsn::ARM_INS_ASR
                | ArmInsn::ARM_INS_BIC
                | ArmInsn::ARM_INS_EOR
                | ArmInsn::ARM_INS_LSL
                | ArmInsn::ARM_INS_LSR
                | ArmInsn::ARM_INS_ORR
                | ArmInsn::ARM_INS_ROR
                | ArmInsn::ARM_INS_SBC
                | ArmInsn::ARM_INS_SUB
        )
    {
        operands.insert(0, operands[0].clone());
        emit(InstructionUpdate::DuplicateFirstOperand)?;
    }
    let branch = detail
        .groups()
        .iter()
        .any(|g| cs.group_name(*g).as_deref() == Some("jump"));
    let control = branch
        || (instruction == ArmInsn::ARM_INS_POP && operands.iter().any(|o| o["reg"]["id"] == 1300));
    if branch {
        emit(InstructionUpdate::Branch)?;
    }
    if control {
        emit(InstructionUpdate::ControlFlow)?;
    }
    Ok(
        json!({"address":format!("0x{:x}",insn.address()),"next":format!("0x{:x}",insn.address().wrapping_add(insn.bytes().len() as u64)),
        "code":hex::encode(insn.bytes()), "size":insn.bytes().len(), "disassembly":text, "type":generated::instruction_id(insn.id().0),
        "condition":cc,"writeback":arm.writeback(),"update_flags":flags,"branch":branch,"control_flow":control,"thumb":thumb,"operands":operands}),
    )
}

// These native fields have no getter in the pinned Python wrapper. Preserve them in the
// Rust API; characterize Python-observable fields through the temporary scenario transport.
fn python_visible(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("subtracted");
            map.remove("pc_relative");
            for child in map.values_mut() {
                python_visible(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                python_visible(child);
            }
        }
        _ => {}
    }
}

fn legacy_visible(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("vector_index");
            map.remove("subtracted");
            for child in map.values_mut() {
                legacy_visible(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                legacy_visible(child);
            }
        }
        _ => {}
    }
}

fn execute(cpu: &mut Cpu, op: &Value) -> Result<Value, String> {
    match op.get("op").and_then(Value::as_str).unwrap_or("") {
        "info" => {
            let registers:Vec<Value>=generated::REGISTER_ROWS.iter().map(|r|json!({"id":r.0,"name":r.1,"parent":r.2,"bits":r.3,"size":r.3 / 8,"high":r.3-1,"low":0,"mutable":r.4,"shift":0,"shift_value":0,"shift_register":0,"extend":0,"extend_size":0,"vas":0})).collect();
            let parents: Vec<u32> = generated::REGISTER_ROWS
                .iter()
                .filter(|r| r.0 == r.2)
                .map(|r| r.0)
                .collect();
            Ok(
                json!({"gpr_bits":32,"gpr_size":4,"thumb":cpu.thumb,"registers":registers,"parents":parents}),
            )
        }
        "reg" => {
            let n = op
                .get("name")
                .and_then(Value::as_str)
                .ok_or("KeyError:'name'")?;
            Ok(register_json(register_named(n).ok_or(
                "Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture.",
            )?))
        }
        "write" => {
            let r = register_named(
                op.get("name")
                    .and_then(Value::as_str)
                    .ok_or("KeyError:'name'")?,
            )
            .ok_or("Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture.")?;
            let v = big(&op["value"])?;
            if v.bits() > r.bits as u64 {
                return Err("Register:Arm32Cpu::setConcreteRegisterValue(): You cannot set this concrete value (too big) to this register.".into());
            }
            cpu.write_register(r, v.to_u128().unwrap_or(0));
            Ok(Value::Null)
        }
        "read" => {
            let r = register_named(
                op.get("name")
                    .and_then(Value::as_str)
                    .ok_or("KeyError:'name'")?,
            )
            .ok_or("Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture.")?;
            Ok(json!(format!("0x{:x}", cpu.read_register(r))))
        }
        "overlap" => {
            let a = register_named(op.get("a").and_then(Value::as_str).ok_or("KeyError:'a'")?)
                .ok_or("Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture.")?;
            let b = register_named(op.get("b").and_then(Value::as_str).ok_or("KeyError:'b'")?)
                .ok_or("Cpu:Arm32Cpu::getRegister(): Invalid register for this architecture.")?;
            let lo = |r: Reg| {
                if r.kind == RegKind::Flag {
                    match r.name() {
                        "n" => 31,
                        "z" => 30,
                        "c" => 29,
                        _ => 28,
                    }
                } else {
                    0
                }
            };
            let hi = |r: Reg| {
                if r.kind == RegKind::Flag {
                    lo(r)
                } else {
                    r.bits - 1
                }
            };
            Ok(json!(
                a.parent == b.parent && lo(a) <= hi(b) && lo(b) <= hi(a)
            ))
        }
        "decode" => {
            let mut value = decode(cpu, op)?;
            python_visible(&mut value);
            Ok(value)
        }
        "mem_write" => {
            let a = number(&op["address"], "address")?;
            let b = decode_from_hex(op["data"].as_str().ok_or("TypeError: invalid data")?)?;
            cpu.write_area(a, &b);
            Ok(Value::Null)
        }
        "mem_value_write" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            validate_memory_access_size(s)?;
            cpu.write_value(a, s, &big(&op["value"])?)?;
            Ok(Value::Null)
        }
        "mem_read" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            Ok(json!(hex::encode(cpu.read_area(a, s))))
        }
        "mem_value" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            validate_memory_access_size(s)?;
            Ok(json!(format!("0x{:x}", cpu.read_value(a, s)?)))
        }
        "mem_defined" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            Ok(json!((0..s).all(|i| {
                cpu.memory.contains_key(&a.wrapping_add(i as u64))
            })))
        }
        "mem_clear" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            for i in 0..s {
                cpu.memory.remove(&a.wrapping_add(i as u64));
            }
            Ok(Value::Null)
        }
        // These methods exist on the native CPU but are absent from this Python wrapper.
        "exclusive" => Err(
            "AttributeError:'TritonContext' object has no attribute 'setMemoryExclusiveTag'".into(),
        ),
        "is_exclusive" => {
            Err("AttributeError:'TritonContext' object has no attribute 'isMemoryExclusive'".into())
        }
        "callbacks" => {
            cpu.callbacks += 1;
            Ok(Value::Null)
        }
        "events" => Ok(json!(cpu.events)),
        "thumb" => {
            cpu.thumb = op["value"].as_bool().ok_or("TypeError: expected boolean")?;
            Ok(json!(cpu.thumb))
        }
        "reset" => {
            cpu.clear();
            Ok(Value::Null)
        }
        _ => Ok(json!("unknown operation")),
    }
}

pub fn scenario(request: String) -> Result<String, String> {
    let invalid = || serde_json::to_string("invalid request").map_err(|e| e.to_string());
    let input: Value = match serde_json::from_str(&request) {
        Ok(input) => input,
        Err(_) => return invalid(),
    };
    let Some(ops) = input.get("ops").and_then(Value::as_array) else {
        return invalid();
    };
    let mut cpu = Cpu::default();
    let mut output: Vec<Value> = ops
        .iter()
        .map(|op| match execute(&mut cpu, op) {
            Ok(v) => v,
            Err(e) => json!({"error":e.split_once(':').map_or(e.as_str(),|(_,m)|m).trim_start()}),
        })
        .collect();
    for row in &mut output {
        legacy_visible(row);
    }
    serde_json::to_string(&output).map_err(|e| format!("ValueError: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_shift_properties_keep_register_and_immediate_values_separate() {
        let r3 = capstone::RegId(capstone::arch::arm::ArmReg::ARM_REG_R3 as u16);
        for (shift, kind) in [
            (ArmShift::AsrReg(r3), 6),
            (ArmShift::LslReg(r3), 7),
            (ArmShift::LsrReg(r3), 8),
            (ArmShift::RorReg(r3), 9),
        ] {
            let properties = shifted_properties(shift, true).unwrap();
            assert_eq!(properties.get_shift_type(), kind);
            assert_eq!(properties.get_shift_register(), 1288);
            assert_eq!(properties.get_shift_immediate(), 0);
            assert!(properties.is_subtracted());
        }
        for (shift, kind, value) in [
            (ArmShift::Invalid, 0, 0),
            (ArmShift::Asr(31), 1, 31),
            (ArmShift::Lsl(2), 2, 2),
            (ArmShift::Lsr(32), 3, 32),
            (ArmShift::Ror(8), 4, 8),
            (ArmShift::Rrx(99), 5, 1),
        ] {
            let properties = shifted_properties(shift, false).unwrap();
            assert_eq!(properties.get_shift_type(), kind);
            assert_eq!(properties.get_shift_immediate(), value);
            assert_eq!(properties.get_shift_register(), 0);
            assert!(!properties.is_subtracted());
        }
        assert_eq!(
            shifted_properties(ArmShift::RrxReg(r3), false),
            Err("Disassembly:Arm32Cpu::disassembly(): Invalid shift type.".into())
        );
    }

    #[test]
    fn shared_subtraction_properties_preserve_immediate_value_and_defaults() {
        let raw = capstone::arch::arm::ArmOperand {
            op_type: ArmOperandType::Imm(7),
            subtracted: true,
            ..Default::default()
        };
        let (out, _) = operand(raw, ArmInsn::ARM_INS_SUB, false, 0x1000).unwrap();
        assert_eq!(out["imm"]["value"], "0x7");
        assert_eq!(out["imm"]["subtracted"], true);
        assert_eq!(out["imm"]["shift"], 0);
        assert_eq!(out["imm"]["shift_register"], 0);
        let fresh =
            shifted_register(register_named("r0").unwrap(), ArmShift::Invalid, false).unwrap();
        assert_eq!(fresh["subtracted"], false);
        assert_eq!(fresh["shift"], 0);
    }

    fn disasm(cpu: &mut Arm32Cpu, code: &str, address: u64) -> Value {
        cpu.disassemble_with_properties(&hex::decode(code).unwrap(), Some(address))
            .unwrap()
    }

    #[test]
    fn register_metadata_and_flags_share_only_storage() {
        let mut cpu = Arm32Cpu::new();
        assert_eq!(cpu.all_registers().len(), 21);
        assert_eq!(cpu.parent_registers().len(), 21);
        assert_eq!(cpu.register("R0").unwrap().id(), 1285);
        assert_eq!(cpu.register("z").unwrap().id(), 1305);
        for name in ["lr", "r13", "r15", "cpsr"] {
            assert!(cpu.register(name).is_err());
        }
        let apsr = cpu.register("apsr").unwrap();
        cpu.set_concrete_register_value(apsr, &BigUint::from(u32::MAX))
            .unwrap();
        for name in ["n", "z", "c", "v"] {
            let flag = cpu.register(name).unwrap();
            assert!(!flag.overlaps(apsr));
            assert_eq!(cpu.get_concrete_register_value(flag), BigUint::from(1u32));
            cpu.set_concrete_register_value(flag, &BigUint::from(0u32))
                .unwrap();
        }
        assert_eq!(
            cpu.get_concrete_register_value(apsr),
            BigUint::from(0x0fff_ffffu32)
        );
        assert!(
            cpu.set_concrete_register_value(apsr, &(BigUint::from(1u32) << 32))
                .is_err()
        );
    }

    #[test]
    fn pc_mode_transition_and_clear_preserve_thumb() {
        let mut cpu = Arm32Cpu::new();
        let pc = cpu.program_counter();
        cpu.set_concrete_register_value(pc, &BigUint::from(0x1001u32))
            .unwrap();
        assert!(cpu.is_thumb());
        assert_eq!(
            cpu.get_concrete_register_value(pc),
            BigUint::from(0x1000u32)
        );
        cpu.set_concrete_register_value(pc, &BigUint::from(0x2000u32))
            .unwrap();
        assert!(cpu.is_thumb());
        cpu.clear();
        assert!(cpu.is_thumb());
        assert_eq!(cpu.get_concrete_register_value(pc), BigUint::from(0u32));
        cpu.set_thumb(false);
        assert_eq!(
            disasm(&mut cpu, "010080e2", 0x1000)["disassembly"],
            "add r0, r0, #1"
        );
    }

    #[test]
    fn it_state_survives_clear_and_nested_error() {
        let mut cpu = Arm32Cpu::new();
        cpu.set_thumb(true);
        assert_eq!(disasm(&mut cpu, "0cbf", 0x1000)["condition"], 2);
        assert!(cpu.disassemble(&[8, 0xbf], Some(0x1002)).is_err());
        cpu.clear();
        let first = disasm(&mut cpu, "0020", 0x1004);
        assert_eq!(first["condition"], 2);
        assert_eq!(first["update_flags"], false);
        let second = disasm(&mut cpu, "0120", 0x1006);
        assert_eq!(second["condition"], 12);
        assert_eq!(second["update_flags"], false);
        assert_eq!(disasm(&mut cpu, "0020", 0x1008)["update_flags"], true);
    }

    #[test]
    fn thumb_operand_duplication_and_pop_pc_control_flow() {
        let mut cpu = Arm32Cpu::new();
        cpu.set_thumb(true);
        let add = disasm(&mut cpu, "0130", 0x1000);
        assert_eq!(add["operands"].as_array().unwrap().len(), 3);
        assert_eq!(add["operands"][0], add["operands"][1]);
        let pop = disasm(&mut cpu, "00bd", 0x1002);
        assert_eq!(pop["control_flow"], true);
    }

    #[test]
    fn native_pc_relative_subtraction_and_shift_fields() {
        let mut cpu = Arm32Cpu::new();
        let literal = disasm(&mut cpu, "04001fe5", 0x1002);
        assert_eq!(literal["operands"][1]["mem"]["pc_relative"], "0x1008");
        assert_eq!(literal["operands"][1]["mem"]["disp"]["value"], "0xfffffffc");
        let indexed = disasm(&mut cpu, "020011e7", 0x1000);
        assert_eq!(indexed["operands"][1]["mem"]["index"]["subtracted"], true);
        let rrx = disasm(&mut cpu, "610020e0", 0x1000);
        assert_eq!(rrx["operands"][2]["reg"]["shift"], 5);
        assert_eq!(rrx["operands"][2]["reg"]["shift_value"], 1);
    }

    #[test]
    fn memory_wrap_errors_and_exclusive_tags() {
        let mut cpu = Arm32Cpu::new();
        cpu.set_concrete_memory_area_value(u64::MAX, &[0xaa, 0xbb]);
        assert_eq!(
            cpu.get_concrete_memory_area_value(u64::MAX, 3),
            [0xaa, 0xbb, 0]
        );
        assert!(cpu.is_concrete_memory_value_defined(u64::MAX, 2));
        assert!(!cpu.is_concrete_memory_value_defined(u64::MAX, 3));
        for size in [1, 2, 4, 8, 10, 16, 32, 64] {
            let value = (BigUint::from(1u32) << (size * 8)) - 1u32;
            cpu.set_concrete_memory_value(0x1000, size, &value).unwrap();
            assert_eq!(cpu.get_concrete_memory_value(0x1000, size).unwrap(), value);
            assert!(
                cpu.set_concrete_memory_value(0x1000, size, &(value + 1u32))
                    .is_err()
            );
        }
        for size in [0, 3, 65] {
            assert!(cpu.get_concrete_memory_value(0x1000, size).is_err());
        }
        cpu.set_memory_exclusive_tag(0x1000, 4, true);
        cpu.set_memory_exclusive_tag(0x1001, 2, false);
        assert!(!cpu.is_memory_exclusive(0x1001, 2));
        cpu.clear();
        assert!(cpu.is_memory_exclusive(0x1003, 2));
    }

    #[test]
    fn malformed_hex_and_unsupported_operands_return_errors() {
        let mut cpu = Arm32Cpu::new();
        assert!(cpu.disassemble(&[], None).is_err());
        assert!(cpu.disassemble(&[0xff; 4], None).is_err());
        assert!(decode_from_hex("0 0").is_err());
        assert!(decode_from_hex("0").is_err());
        assert_eq!(decode_from_hex(" 00\tff ").unwrap(), [0, 255]);
        assert!(
            operand(
                capstone::arch::arm::ArmOperand {
                    op_type: ArmOperandType::Fp(1.0),
                    ..Default::default()
                },
                ArmInsn::ARM_INS_VMOV,
                false,
                0
            )
            .is_err()
        );
    }

    #[test]
    fn recorded_characterization_corpus_matches() {
        // Compare parsed transport envelopes, including invalid requests and per-operation errors.
        let mut mismatches = Vec::new();
        for (index, line) in include_str!("../cases.jsonl").lines().enumerate() {
            let case: Value = serde_json::from_str(line).unwrap();
            let request = case["args"][0].as_str().unwrap().to_string();
            let expected: Value = serde_json::from_str(case["ok"].as_str().unwrap()).unwrap();
            let actual: Value = serde_json::from_str(&scenario(request).unwrap()).unwrap();
            if actual != expected {
                let difference = actual
                    .as_array()
                    .zip(expected.as_array())
                    .and_then(|(a, b)| a.iter().zip(b).enumerate().find(|(_, (a, b))| a != b));
                mismatches.push(format!("recorded case {index}: {difference:?}"));
            }
        }
        assert!(
            mismatches.is_empty(),
            "{} mismatches: {}",
            mismatches.len(),
            mismatches
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    #[test]
    fn native_recordings_match_fields_missing_from_python() {
        let cases: Vec<Value> = serde_json::from_str(include_str!("../native-cases.json")).unwrap();
        for case in cases {
            let mut cpu = Arm32Cpu::new();
            cpu.set_thumb(case["thumb"].as_bool().unwrap());
            let instruction = disasm(
                &mut cpu,
                case["code"].as_str().unwrap(),
                parse_unsigned(case["address"].as_str().unwrap()).unwrap(),
            );
            let operands: Vec<Value> = instruction["operands"].as_array().unwrap().iter().map(|operand| {
                if let Some(memory) = operand.get("mem") {
                    json!({"mem": {"pc_relative": memory["pc_relative"], "index_subtracted": memory["index"]["subtracted"]}})
                } else if let Some(register) = operand.get("reg") {
                    json!({"reg": {"subtracted": register["subtracted"]}})
                } else {
                    json!({"imm": {"subtracted": operand["imm"]["subtracted"]}})
                }
            }).collect();
            assert_eq!(
                json!({"operands": operands}),
                case["expected"],
                "native case {case}"
            );
        }
    }
}
