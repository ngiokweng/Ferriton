//! AArch64 CPU state, register model and disassembly bridge.
//!
//! Numeric IDs, widths, parent links and instruction IDs are generated from the checked-in
//! Triton source snapshot (`rust/aarch64-unit/data/mapping.rs`). Runtime behavior lives here.

use capstone::arch::arm64::{Arm64CC, Arm64Extender, Arm64OperandType, Arm64Shift, Arm64Vas};
use capstone::prelude::*;
use ferriton_architecture_values_core::{
    DecodedHeader, DecodedMemoryOperand, DecodedOperandValue, Immediate as SharedImmediate,
    InstructionUpdate, Register as SharedRegister, RegisterId,
};
use ferriton_arm_operands_core::ArmOperandProperties;
use num_bigint::BigUint;
use num_traits::ToPrimitive;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[path = "../data/mapping.rs"]
mod generated;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RegKind {
    Full,
    W,
    VectorFull,
    VectorPart,
    Flag,
    Zero,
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
            .find(|row| row.0 == self.id)
            .map_or("unknown", |row| row.1)
    }
    fn invalid(mut self) -> Self {
        self.id = 0;
        self.parent = 0;
        self.bits = 1;
        self.size = 0;
        self.mutable = true;
        self.kind = RegKind::Full;
        self
    }
}

fn register_named(name: &str) -> Option<Reg> {
    let name = name.to_ascii_lowercase();
    let row = generated::REGISTER_ROWS.iter().find(|r| r.1 == name)?;
    let kind = if matches!(name.as_str(), "n" | "z" | "c" | "v") {
        RegKind::Flag
    } else if matches!(name.as_str(), "xzr" | "wzr") {
        RegKind::Zero
    } else if name.starts_with('w') {
        RegKind::W
    } else if name.starts_with('v') {
        RegKind::VectorFull
    } else if name.starts_with('d')
        || name.starts_with('s')
        || name.starts_with('h')
        || name.starts_with('b')
    {
        RegKind::VectorPart
    } else {
        RegKind::Full
    };
    Some(Reg {
        id: row.0,
        parent: row.2,
        bits: row.3,
        size: row.3 / 8,
        mutable: row.4,
        kind,
    })
}

fn register_json(r: Reg) -> Value {
    register_with_properties(r, &ArmOperandProperties::new())
}

fn register_with_properties(r: Reg, properties: &ArmOperandProperties) -> Value {
    let name = if properties.get_vas_type() == 0 {
        r.name().to_string()
    } else {
        format!("{}.{}", r.name(), properties.get_vas_name())
    };
    json!({"id":r.id,"name":name,"parent":r.parent,"bits":r.bits,"size":r.size,
    "high":r.bits-1,"low":0,"mutable":r.mutable,"shift":properties.get_shift_type(),
    "shift_value":properties.get_shift_immediate(),"shift_register":properties.get_shift_register(),
    "extend":properties.get_extend_type(),"extend_size":properties.get_extend_size(),"vas":properties.get_vas_type(),"vector_index":properties.get_vector_index(),"subtracted":properties.is_subtracted()})
}

#[derive(Clone, Default)]
struct Cpu {
    registers: BTreeMap<u32, u128>,
    memory: BTreeMap<u64, u8>,
    exclusive: BTreeMap<u64, ()>,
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
        let parent = self.registers.get(&r.parent).copied().unwrap_or(0);
        match r.kind {
            RegKind::Zero => 0,
            RegKind::W => parent & u128::from(u32::MAX),
            RegKind::VectorFull => parent,
            RegKind::VectorPart => parent & ((1u128 << r.bits) - 1),
            RegKind::Flag => {
                (self.registers.get(&350).copied().unwrap_or(0)
                    >> match r.name() {
                        "n" => 31,
                        "z" => 30,
                        "c" => 29,
                        _ => 28,
                    })
                    & 1
            }
            _ => self.registers.get(&r.id).copied().unwrap_or(0),
        }
    }
    fn write_register(&mut self, r: Reg, value: u128) {
        self.record_callback(json!(["write_reg", r.id, format!("0x{value:x}")]));
        self.write_register_unobserved(r, value);
    }
    fn write_register_unobserved(&mut self, r: Reg, value: u128) {
        if r.kind == RegKind::Zero {
            return;
        }
        if r.kind == RegKind::W {
            let old = self.registers.get(&r.parent).copied().unwrap_or(0);
            self.registers.insert(
                r.parent,
                (old & !u128::from(u32::MAX)) | (value & u128::from(u32::MAX)),
            );
        } else if r.kind == RegKind::Flag {
            let shift = match r.name() {
                "n" => 31,
                "z" => 30,
                "c" => 29,
                _ => 28,
            };
            let old = self.registers.get(&350).copied().unwrap_or(0);
            let mask = 1u128 << shift;
            self.registers
                .insert(350, if value == 0 { old & !mask } else { old | mask });
        } else if r.kind == RegKind::VectorFull {
            self.registers.insert(r.parent, value);
        } else if r.kind == RegKind::VectorPart {
            let old = self.registers.get(&r.parent).copied().unwrap_or(0);
            let mask = (1u128 << r.bits) - 1;
            self.registers
                .insert(r.parent, (old & !mask) | (value & mask));
        } else {
            let mask = if r.bits >= 128 {
                u128::MAX
            } else {
                (1u128 << r.bits) - 1
            };
            self.registers.insert(r.id, value & mask);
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
            return Err("Cpu:AArch64Cpu::getConcreteMemoryValue(): Invalid size memory.".into());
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
            return Err("Cpu:AArch64Cpu::setConcreteMemoryValue(): Invalid size memory.".into());
        }
        if value.bits() > size as u64 * 8 {
            return Err("Register:AArch64Cpu::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access.".into());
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
        if self.memory.is_empty() {
            // BTreeMap's bulk constructor builds the ordered image in one pass
            // after sorting; wrapping addresses retain the same final byte map.
            self.memory = bytes
                .iter()
                .enumerate()
                .map(|(i, &byte)| (address.wrapping_add(i as u64), byte))
                .collect();
            return;
        }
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

/// A register in the AArch64 architecture model.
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

/// Concrete AArch64 register, memory, exclusive-tag, and instruction-decoding state.
#[derive(Clone, Default)]
pub struct Aarch64Cpu {
    cpu: Cpu,
}

impl Aarch64Cpu {
    /// Copy `source` physical registers, sparse bytes and tags, preserving local decoder state.
    pub fn assign_concrete_state(&mut self, source: &Self) {
        self.cpu.registers.clone_from(&source.cpu.registers);
        self.cpu.memory.clone_from(&source.cpu.memory);
        self.cpu.exclusive.clone_from(&source.cpu.exclusive);
    }

    /// Borrow every defined physical byte, including explicitly stored zeros.
    pub fn concrete_memory(&self) -> &BTreeMap<u64, u8> {
        &self.cpu.memory
    }

    /// Snapshot physical registers, sparse memory and exclusive tags into a fresh CPU.
    /// Verification event sinks are not part of native concrete CPU state.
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

impl ferriton_architecture_values_core::RegisterSource for Aarch64Cpu {
    fn get_register(
        &self,
        id: ferriton_architecture_values_core::RegisterId,
    ) -> Result<ferriton_architecture_values_core::Register, String> {
        let row = generated::REGISTER_ROWS
            .iter()
            .find(|row| row.0 == id.0)
            .ok_or("AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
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

impl ferriton_architecture_values_core::MemoryState for Aarch64Cpu {
    fn gpr_bit_size(&self) -> u32 {
        Aarch64Cpu::gpr_bit_size(self)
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
        let mut bytes = vec![0; size];
        if let Some(last) = size
            .checked_sub(1)
            .and_then(|n| address.checked_add(n as u64))
        {
            for (&at, &byte) in self.cpu.memory.range(address..=last) {
                bytes[(at - address) as usize] = byte;
            }
        } else {
            for (i, byte) in bytes.iter_mut().enumerate() {
                *byte = self
                    .cpu
                    .read_byte_unobserved(address.wrapping_add(i as u64));
            }
        }
        bytes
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

impl ferriton_architecture_values_core::RegisterState for Aarch64Cpu {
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
            .ok_or("AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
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
            .ok_or("AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
        Self::validate_concrete_register_write(register.bits, value)?;
        let value = value
            .to_u128()
            .ok_or_else(|| "ValueError: invalid register value".to_string())?;
        self.cpu.write_register_unobserved(register, value);
        Ok(())
    }
}

impl Aarch64Cpu {
    /// Check the operand width before a concrete register write.
    pub fn validate_concrete_register_write(bits: u32, value: &BigUint) -> Result<(), String> {
        if value.bits() > u64::from(bits) {
            return Err("Register:AArch64Cpu::setConcreteRegisterValue(): You cannot set this concrete value (too big) to this register.".into());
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
            return Err("Register:AArch64Cpu::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access.".into());
        }
        if size == 0 || size > 64 {
            return Err("Cpu:AArch64Cpu::setConcreteMemoryValue(): Invalid size memory.".into());
        }
        Ok(())
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, name: &str) -> Result<Register, String> {
        register_named(name).map(Register).ok_or_else(|| {
            "Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.".into()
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
            .filter(|row| row.0 == row.2 && !(520..=551).contains(&row.0))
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
        64
    }

    pub fn gpr_size(&self) -> u32 {
        8
    }

    pub fn is_thumb(&self) -> bool {
        false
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

    /// Decode `code` at resolved `address`, emitting writes before any later error.
    /// A literal zero address stays zero; callers own PC fallback and callbacks.
    pub fn disassemble_updates(
        &self,
        code: &[u8],
        address: u64,
        mut emit: impl FnMut(InstructionUpdate) -> Result<(), String>,
    ) -> Result<(), String> {
        if code.is_empty() {
            return Err(
                "AArch64Cpu::disassembly(): Opcode and opcodeSize must be definied.".into(),
            );
        }
        decode_resolved(code, address, &mut emit)
            .map(|_| ())
            .map_err(|error| {
                error
                    .strip_prefix("TypeError: ")
                    .or_else(|| error.strip_prefix("Disassembly:"))
                    .unwrap_or(&error)
                    .to_owned()
            })
    }

    pub fn disassemble(&self, code: &[u8], address: Option<u64>) -> Result<Value, String> {
        let mut value = self.disassemble_with_properties(code, address)?;
        legacy_visible(&mut value);
        Ok(value)
    }

    /// Decoder metadata including vector indices, for the shared typed facade.
    pub fn disassemble_with_properties(
        &self,
        code: &[u8],
        address: Option<u64>,
    ) -> Result<Value, String> {
        let mut op = json!({"op":"decode", "code":hex::encode(code)});
        if let Some(address) = address {
            op["address"] = json!(format!("0x{address:x}"));
        }
        decode(&self.cpu, &op)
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
    parse_big_unsigned(s).ok_or_else(|| "ValueError: invalid integer".into())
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
fn imm(value: i64, size: usize, properties: &ArmOperandProperties) -> Value {
    let bits = if size == 0 { 1 } else { size * 8 };
    let n = if bits >= 64 {
        value as u64
    } else {
        (value as u64) & ((1u64 << bits) - 1)
    };
    json!({"value":format!("0x{n:x}"),"size":size,"bits":bits,"shift":properties.get_shift_type(),
    "shift_value":properties.get_shift_immediate(),"shift_register":properties.get_shift_register()})
}
fn property_error(message: String) -> String {
    format!("RuntimeError: {message}")
}

fn shifted_properties(s: Arm64Shift) -> Result<ArmOperandProperties, String> {
    let (kind, value) = match s {
        Arm64Shift::Invalid => (0, 0),
        Arm64Shift::Asr(n) => (1, n),
        Arm64Shift::Lsl(n) => (2, n),
        Arm64Shift::Lsr(n) => (3, n),
        Arm64Shift::Ror(n) => (4, n),
        Arm64Shift::Msl(n) => (0, n),
    };
    let mut properties = ArmOperandProperties::new();
    properties.set_shift_type(kind).map_err(property_error)?;
    properties.set_shift_immediate(value);
    Ok(properties)
}
fn extend(e: Arm64Extender) -> u32 {
    match e {
        Arm64Extender::ARM64_EXT_INVALID => 0,
        Arm64Extender::ARM64_EXT_UXTB => 1,
        Arm64Extender::ARM64_EXT_UXTH => 2,
        Arm64Extender::ARM64_EXT_UXTW => 3,
        Arm64Extender::ARM64_EXT_UXTX => 4,
        Arm64Extender::ARM64_EXT_SXTB => 5,
        Arm64Extender::ARM64_EXT_SXTH => 6,
        Arm64Extender::ARM64_EXT_SXTW => 7,
        Arm64Extender::ARM64_EXT_SXTX => 8,
    }
}
fn vas(v: Arm64Vas) -> u32 {
    match v {
        Arm64Vas::ARM64_VAS_INVALID => 0,
        Arm64Vas::ARM64_VAS_16B => 1,
        Arm64Vas::ARM64_VAS_8B => 2,
        Arm64Vas::ARM64_VAS_4B => 3,
        Arm64Vas::ARM64_VAS_1B => 4,
        Arm64Vas::ARM64_VAS_8H => 5,
        Arm64Vas::ARM64_VAS_4H => 6,
        Arm64Vas::ARM64_VAS_2H => 7,
        Arm64Vas::ARM64_VAS_1H => 8,
        Arm64Vas::ARM64_VAS_4S => 9,
        Arm64Vas::ARM64_VAS_2S => 10,
        Arm64Vas::ARM64_VAS_1S => 11,
        Arm64Vas::ARM64_VAS_2D => 12,
        Arm64Vas::ARM64_VAS_1D => 13,
        Arm64Vas::ARM64_VAS_1Q => 14,
    }
}
fn extend_properties(
    properties: &mut ArmOperandProperties,
    kind: Arm64Extender,
    destination_bits: u32,
) -> Result<(), String> {
    properties
        .set_extend_type(extend(kind))
        .map_err(property_error)?;
    if properties.get_extend_type() != 0 {
        properties
            .set_extended_size(destination_bits)
            .map_err(property_error)?;
    }
    Ok(())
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

fn capstone_register(id: u32) -> Reg {
    let triton_id = generated::capstone_register_id(id);
    generated::REGISTER_ROWS
        .iter()
        .find(|row| row.0 == triton_id)
        .and_then(|row| register_named(row.1))
        .unwrap_or_else(invalid_register)
}

fn is_raw_system_register_name(name: &str) -> bool {
    let mut fields = name.split('_');
    let Some(op0) = fields.next() else {
        return false;
    };
    let Some(op1) = fields.next() else {
        return false;
    };
    let Some(crn) = fields.next() else {
        return false;
    };
    let Some(crm) = fields.next() else {
        return false;
    };
    let Some(op2) = fields.next() else {
        return false;
    };
    let numeric = |value: &str| !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    op0.strip_prefix('s').is_some_and(numeric)
        && numeric(op1)
        && crn.strip_prefix('c').is_some_and(numeric)
        && crm.strip_prefix('c').is_some_and(numeric)
        && numeric(op2)
        && fields.next().is_none()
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
    raw: capstone::arch::arm64::Arm64Operand,
    size: usize,
) -> Result<(Value, Option<DecodedOperandValue>), String> {
    let mut properties = shifted_properties(raw.shift)?;
    match raw.op_type {
        Arm64OperandType::Reg(id) => {
            let r = capstone_register(u32::from(id.0));
            extend_properties(&mut properties, raw.ext, (size * 8) as u32)?;
            properties
                .set_vas_type(vas(raw.vas))
                .map_err(property_error)?;
            properties.set_vector_index(raw.vector_index.map_or(-1, |index| index as i32));
            Ok((
                json!({"reg":register_with_properties(r, &properties)}),
                Some(DecodedOperandValue::Register(decoded_register(
                    r,
                    &properties,
                )?)),
            ))
        }
        Arm64OperandType::Imm(v) => Ok((
            json!({"imm":imm(v,8,&properties)}),
            Some(DecodedOperandValue::Immediate(decoded_immediate(
                v,
                8,
                &properties,
            )?)),
        )),
        Arm64OperandType::Mem(m) => {
            let to_reg = |id: capstone::RegId| {
                generated::REGISTER_ROWS
                    .iter()
                    .find(|r| r.0 == generated::capstone_register_id(id.0 as u32))
                    .map(|r| Reg {
                        id: r.0,
                        parent: r.2,
                        bits: r.3,
                        size: r.3 / 8,
                        mutable: r.4,
                        kind: RegKind::Full,
                    })
            };
            let base = to_reg(m.base());
            let index = to_reg(m.index());
            let basej = base
                .map(register_json)
                .unwrap_or_else(|| register_json(register_named("xzr").unwrap().invalid()));
            extend_properties(&mut properties, raw.ext, base.map_or(64, |r| r.bits))?;
            let indexj =
                register_with_properties(index.unwrap_or_else(invalid_register), &properties);
            let imm_size = base.or(index).map_or(8, |r| r.size) as usize;
            let scale = if index.is_some() {
                imm(1, imm_size, &ArmOperandProperties::new())
            } else {
                imm(0, 0, &ArmOperandProperties::new())
            };
            let defaults = ArmOperandProperties::new();
            let typed = DecodedMemoryOperand {
                bits: if size == 0 { 64 } else { (size * 8) as u32 },
                pc_relative: 0,
                base: decoded_register(base.unwrap_or_else(invalid_register), &defaults)?,
                index: decoded_register(index.unwrap_or_else(invalid_register), &properties)?,
                segment: SharedRegister::default(),
                displacement: decoded_immediate(m.disp() as i64, imm_size, &defaults)?,
                scale: decoded_immediate(
                    i64::from(index.is_some()),
                    if index.is_some() { imm_size } else { 0 },
                    &defaults,
                )?,
            };
            Ok((
                json!({"mem":{"address":"0x0","bits":if size==0{64}else{size*8},"size":if size==0{8}else{size},"base":basej,"index":indexj,"segment":register_json(register_named("xzr").unwrap().invalid()),"disp":imm(m.disp() as i64,imm_size,&ArmOperandProperties::new()),"scale":scale}}),
                Some(DecodedOperandValue::Memory(Box::new(typed))),
            ))
        }
        Arm64OperandType::Fp(v) => {
            if size == 0 {
                return Err(
                    "Disassembly:Aarch64Cpu::disassembly(): Cannot correctly decode FP operand"
                        .into(),
                );
            }
            let bits = if size <= 4 {
                i64::from((v as f32).to_bits())
            } else {
                v.to_bits() as i64
            };
            Ok((
                json!({"imm":imm(bits,size,&properties)}),
                Some(DecodedOperandValue::Immediate(decoded_immediate(
                    bits,
                    size,
                    &properties,
                )?)),
            ))
        }
        Arm64OperandType::RegMrs(id) | Arm64OperandType::RegMsr(id) | Arm64OperandType::Sys(id) => {
            Ok((
                json!({"reg":register_json(capstone_register(id))}),
                Some(DecodedOperandValue::Register(decoded_register(
                    capstone_register(id),
                    &ArmOperandProperties::new(),
                )?)),
            ))
        }
        Arm64OperandType::Barrier(_) => Ok((json!({"barrier":true}), None)),
        Arm64OperandType::Invalid => {
            Err("Disassembly:AArch64Cpu::disassembly(): Invalid operand.".into())
        }
        Arm64OperandType::Cimm(_)
        | Arm64OperandType::Pstate(_)
        | Arm64OperandType::Prefetch(_)
        | Arm64OperandType::SVCR(_)
        | Arm64OperandType::SMEIndex(_) => {
            Err("Disassembly:AArch64Cpu::disassembly(): Invalid operand.".into())
        }
    }
}

fn condition(v: Arm64CC) -> u32 {
    match v {
        Arm64CC::ARM64_CC_INVALID => 0,
        Arm64CC::ARM64_CC_AL => 1,
        Arm64CC::ARM64_CC_EQ => 2,
        Arm64CC::ARM64_CC_GE => 3,
        Arm64CC::ARM64_CC_GT => 4,
        Arm64CC::ARM64_CC_HI => 5,
        Arm64CC::ARM64_CC_HS => 6,
        Arm64CC::ARM64_CC_LE => 7,
        Arm64CC::ARM64_CC_LO => 8,
        Arm64CC::ARM64_CC_LS => 9,
        Arm64CC::ARM64_CC_LT => 10,
        Arm64CC::ARM64_CC_MI => 11,
        Arm64CC::ARM64_CC_NE => 12,
        Arm64CC::ARM64_CC_PL => 13,
        Arm64CC::ARM64_CC_VC => 14,
        Arm64CC::ARM64_CC_VS => 15,
        _ => 0,
    }
}

fn decode(cpu: &Cpu, op: &Value) -> Result<Value, String> {
    let code = op
        .get("code")
        .and_then(Value::as_str)
        .ok_or("TypeError: code must be a string")?;
    let bytes = decode_from_hex(code)?;
    if bytes.is_empty() {
        return Err(
            "TypeError: AArch64Cpu::disassembly(): Opcode and opcodeSize must be definied.".into(),
        );
    }
    let requested_address = op
        .get("address")
        .map(|v| number(v, "address"))
        .transpose()?
        .unwrap_or(0);
    let address = if requested_address == 0 {
        cpu.registers.get(&353).copied().unwrap_or(0) as u64
    } else {
        requested_address
    };
    decode_resolved(&bytes, address, &mut |_| Ok(()))
}

fn disassembly_text(mnemonic: &str, operands: &str, immediate: Option<i64>) -> String {
    // Capstone 5.0.7 compares its signed 64-bit printer input to C LONG_MIN.
    // The recorded MSVC oracle uses a 32-bit long; Unix uses a 64-bit long.
    // Keep the recorded MOV spelling on both hosts without changing its value.
    if mnemonic == "mov" {
        if let Some(value) = immediate.filter(|value| *value == i64::from(i32::MIN)) {
            if let Some((destination, _)) = operands.split_once(',') {
                return format!("{mnemonic} {destination}, #-0x{:x}", value as u64);
            }
        }
    }
    let mut text = mnemonic.to_owned();
    if !operands.is_empty() {
        text.push(' ');
        text.push_str(operands);
    }
    text
}

fn decode_resolved(
    bytes: &[u8],
    address: u64,
    emit: &mut dyn FnMut(InstructionUpdate) -> Result<(), String>,
) -> Result<Value, String> {
    let cs = Capstone::new()
        .arm64()
        .mode(arch::arm64::ArchMode::Arm)
        .detail(true)
        .build()
        .map_err(|e| format!("Disassembly:{e}"))?;
    let instructions = cs
        .disasm_count(bytes, address, 1)
        .map_err(|e| format!("Disassembly:{e}"))?;
    let insn = instructions.iter().next().ok_or_else(|| {
        "TypeError: AArch64Cpu::disassembly(): Failed to disassemble the given code.".to_string()
    })?;
    let detail = cs
        .insn_detail(insn)
        .map_err(|e| format!("Disassembly:{e}"))?;
    let arch_detail = detail.arch_detail();
    let arm = arch_detail
        .arm64()
        .ok_or_else(|| "Disassembly: missing ARM64 detail".to_string())?;
    let memsize = match insn.mnemonic().unwrap_or_default() {
        "ldarb" | "ldaprb" | "ldaxrb" | "ldrb" | "ldrsb" | "ldtrb" | "ldtrsb" | "ldurb"
        | "ldursb" | "ldapurb" | "ldapursb" | "ldxrb" | "stlrb" | "stlurb" | "stlxrb" | "strb"
        | "sttrb" | "sturb" | "stxrb" => 1,
        "ldarh" | "ldaprh" | "ldaxrh" | "ldrh" | "ldrsh" | "ldtrh" | "ldtrsh" | "ldurh"
        | "ldursh" | "ldapurh" | "ldapursh" | "ldxrh" | "stlrh" | "stlurh" | "stlxrh" | "strh"
        | "sttrh" | "sturh" | "stxrh" => 2,
        "ldrsw" | "ldtrsw" | "ldursw" | "ldapursw" => 4,
        _ => 0,
    };
    let mut id = generated::instruction_id(insn.id().0);
    if insn.mnemonic() == Some("movn") {
        id = generated::instruction_name_id("MOVN");
    } else if insn.mnemonic() == Some("movz") {
        id = generated::instruction_name_id("MOVZ");
    }
    let branch = detail
        .groups()
        .iter()
        .any(|g| cs.group_name(*g).as_deref() == Some("jump"));
    let control = branch || insn.mnemonic() == Some("ret");
    let text = disassembly_text(
        insn.mnemonic().unwrap_or_default(),
        insn.op_str().unwrap_or_default(),
        arm.operands().find_map(|operand| match operand.op_type {
            Arm64OperandType::Imm(value) => Some(value),
            _ => None,
        }),
    );
    emit(InstructionUpdate::Header(Box::new(DecodedHeader {
        architecture: 1,
        instruction_type: id,
        size: insn.bytes().len() as u32,
        disassembly: text.clone(),
        condition: condition(arm.cc()),
        write_back: arm.writeback(),
        update_flags: arm.update_flags(),
        thumb: None,
        opcode: None,
    })))?;
    let mut size = 0usize;
    let mut operands = Vec::new();
    for raw in arm.operands() {
        match raw.op_type {
            Arm64OperandType::Imm(v) => {
                if operands
                    .last()
                    .is_some_and(|o: &Value| o.get("mem").is_some())
                {
                    size = 8;
                }
                let properties = shifted_properties(raw.shift)?;
                let immediate_size = if size == 0 { 8 } else { size };
                let truncated = if immediate_size >= 8 {
                    v as u64
                } else {
                    (v as u64) & ((1u64 << (immediate_size * 8)) - 1)
                };
                let immediate_size = if (v as u64) > truncated {
                    8
                } else {
                    immediate_size
                };
                emit_operand(
                    (
                        json!({"imm":imm(v,immediate_size,&properties)}),
                        Some(DecodedOperandValue::Immediate(decoded_immediate(
                            v,
                            immediate_size,
                            &properties,
                        )?)),
                    ),
                    &mut operands,
                    emit,
                )?;
            }
            Arm64OperandType::Reg(_)
            | Arm64OperandType::RegMrs(_)
            | Arm64OperandType::RegMsr(_)
            | Arm64OperandType::Sys(_) => {
                if let Arm64OperandType::RegMrs(raw_id)
                | Arm64OperandType::RegMsr(raw_id)
                | Arm64OperandType::Sys(raw_id) = &raw.op_type
                {
                    let op_str = insn.op_str().unwrap_or_default();
                    let system_name = if insn.mnemonic() == Some("msr") {
                        op_str.split(',').next().unwrap_or_default().trim()
                    } else {
                        op_str.rsplit(',').next().unwrap_or_default().trim()
                    };
                    if capstone_register(*raw_id).id == 0
                        && is_raw_system_register_name(system_name)
                    {
                        return Err(
                            "Disassembly:AArch64Cpu::disassembly(): Invalid operand.".into()
                        );
                    }
                }
                let j = operand(raw, size)?;
                size =
                    j.0.get("reg")
                        .and_then(|r| r.get("size"))
                        .and_then(Value::as_u64)
                        .map_or(8, |v| v as usize);
                if memsize > 0 {
                    size = memsize;
                }
                emit_operand(j, &mut operands, emit)?;
            }
            Arm64OperandType::Mem(_) => {
                let mut j = operand(raw, size)?;
                if memsize > 0 {
                    j.0["mem"]["bits"] = json!(memsize * 8);
                    j.0["mem"]["size"] = json!(memsize);
                    if let Some(DecodedOperandValue::Memory(mem)) = &mut j.1 {
                        mem.bits = (memsize * 8) as u32;
                    }
                }
                emit_operand(j, &mut operands, emit)?;
            }
            Arm64OperandType::Barrier(_) => {}
            _ => emit_operand(operand(raw, size)?, &mut operands, emit)?,
        }
    }
    if branch {
        emit(InstructionUpdate::Branch)?;
    }
    if control {
        emit(InstructionUpdate::ControlFlow)?;
    }
    Ok(
        json!({"address":format!("0x{:x}",insn.address()),"next":format!("0x{:x}",insn.address().wrapping_add(insn.bytes().len() as u64)),"code":hex::encode(insn.bytes()),"size":insn.bytes().len(),"disassembly":text,"type":id,"condition":condition(arm.cc()),"writeback":arm.writeback(),"update_flags":arm.update_flags(),"branch":branch,"control_flow":control,"operands":operands}),
    )
}

fn execute(cpu: &mut Cpu, op: &Value) -> Result<Value, String> {
    match op.get("op").and_then(Value::as_str).unwrap_or("") {
        "info" => {
            let registers:Vec<Value>=generated::REGISTER_ROWS.iter().map(|r|json!({"id":r.0,"name":r.1,"parent":r.2,"bits":r.3,"size":r.3 / 8,"high":r.3-1,"low":0,"mutable":r.4,"shift":0,"shift_value":0,"shift_register":0,"extend":0,"extend_size":0,"vas":0})).collect();
            let parents: Vec<u32> = generated::REGISTER_ROWS
                .iter()
                .filter(|r| r.0 == r.2 && !(520..=551).contains(&r.0))
                .map(|r| r.0)
                .collect();
            Ok(
                json!({"gpr_bits":64,"gpr_size":8,"thumb":false,"registers":registers,"parents":parents}),
            )
        }
        "reg" => {
            let n = op
                .get("name")
                .and_then(Value::as_str)
                .ok_or("KeyError:'name'")?;
            Ok(register_json(register_named(n).ok_or(
                "Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.",
            )?))
        }
        "write" => {
            let r = register_named(
                op.get("name")
                    .and_then(Value::as_str)
                    .ok_or("KeyError:'name'")?,
            )
            .ok_or("Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
            let v = big(&op["value"])?;
            if v.bits() > r.bits as u64 {
                return Err("Register:AArch64Cpu::setConcreteRegisterValue(): You cannot set this concrete value (too big) to this register.".into());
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
            .ok_or("Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
            Ok(json!(format!("0x{:x}", cpu.read_register(r))))
        }
        "overlap" => {
            let a = register_named(op.get("a").and_then(Value::as_str).ok_or("KeyError:'a'")?)
                .ok_or("Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
            let b = register_named(op.get("b").and_then(Value::as_str).ok_or("KeyError:'b'")?)
                .ok_or("Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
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
        "decode" => decode(cpu, op),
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
            Ok(json!((0..s).all(|i| cpu
                .memory
                .contains_key(&a.wrapping_add(i as u64)))))
        }
        "mem_clear" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            for i in 0..s {
                cpu.memory.remove(&a.wrapping_add(i as u64));
            }
            Ok(Value::Null)
        }
        "exclusive" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            for i in 0..s {
                let at = a.wrapping_add(i as u64);
                if op.get("tag").and_then(Value::as_bool).unwrap_or(true) {
                    cpu.exclusive.insert(at, ());
                } else {
                    cpu.exclusive.remove(&at);
                }
            }
            Ok(Value::Null)
        }
        "is_exclusive" => {
            let a = number(&op["address"], "address")?;
            let s = op["size"].as_u64().ok_or("TypeError: invalid size")? as usize;
            Ok(json!((0..s).any(|i| cpu
                .exclusive
                .contains_key(&a.wrapping_add(i as u64)))))
        }
        "callbacks" => {
            cpu.callbacks += 1;
            Ok(Value::Null)
        }
        "events" => Ok(json!(cpu.events)),
        "thumb" => Ok(json!(false)),
        "reset" => {
            cpu.clear();
            Ok(Value::Null)
        }
        _ => Ok(json!("unknown operation")),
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
    fn signed_mov_text_keeps_the_recorded_long_width_on_every_host() {
        let value = i64::from(i32::MIN);
        for text in ["w11, #-0x80000000", "w11, #-0xffffffff80000000"] {
            assert_eq!(
                disassembly_text("mov", text, Some(value)),
                format!("mov w11, #-0x{:x}", value as u64)
            );
        }
        assert_eq!(
            disassembly_text("mov", "w0, #-0x7fff0000", Some(value + 0x10000)),
            "mov w0, #-0x7fff0000"
        );
        assert_eq!(disassembly_text("mov", "x0, x1", None), "mov x0, x1");
        assert_eq!(disassembly_text("nop", "", None), "nop");
    }

    #[test]
    fn shared_properties_preserve_shift_storage_and_extension_errors() {
        let mut properties = shifted_properties(Arm64Shift::Lsl(3)).unwrap();
        assert_eq!(properties.get_shift_type(), 2);
        assert_eq!(properties.get_shift_immediate(), 3);
        assert_eq!(properties.get_shift_register(), 0);
        extend_properties(&mut properties, Arm64Extender::ARM64_EXT_SXTW, 64).unwrap();
        assert_eq!(properties.get_extend_type(), 7);
        assert_eq!(properties.get_extend_size(), 32);
        assert_eq!(properties.get_shift_immediate(), 3);
        let error = extend_properties(&mut properties, Arm64Extender::ARM64_EXT_UXTX, 32);
        assert_eq!(error, Err("RuntimeError: ArmOperandProperties::setExtendedSize(): invalid size of extension (integer overflow).".into()));
        assert_eq!(properties.get_extend_size(), u32::MAX - 31);
        let error = extend_properties(&mut properties, Arm64Extender::ARM64_EXT_UXTX, 128);
        assert_eq!(error, Err("RuntimeError: ArmOperandProperties::setExtendedSize(): size must be 8, 16, 32 or 64.".into()));
        assert_eq!(properties.get_extend_size(), 64);
        // Triton maps MSL to INVALID but still writes the immediate shift value.
        let msl = shifted_properties(Arm64Shift::Msl(16)).unwrap();
        assert_eq!((msl.get_shift_type(), msl.get_shift_immediate()), (0, 16));
    }

    #[test]
    fn shared_properties_reach_register_immediate_and_memory_operands() {
        let cpu = Aarch64Cpu::new();
        let disasm = |code: &str| {
            cpu.disassemble(&hex::decode(code).unwrap(), Some(0x1000))
                .unwrap()
        };
        let register = disasm("60c0228b")["operands"][2]["reg"].clone();
        assert_eq!(register["extend"], 7);
        assert_eq!(register["extend_size"], 32);
        assert_eq!(register["bits"], 32);
        let immediate = disasm("8146a2f2")["operands"][1]["imm"].clone();
        assert_eq!(immediate["shift"], 2);
        assert_eq!(immediate["shift_value"], 16);
        let index = disasm("2d486238")["operands"][1]["mem"]["index"].clone();
        // A byte access still extends its index to the 64-bit base width.
        assert_eq!(index["extend"], 3);
        assert_eq!(index["extend_size"], 32);
        let vector = disasm("2040404c")["operands"][0]["reg"].clone();
        assert_eq!(vector["name"], "v0.16B");
        assert_eq!(vector["vas"], 1);
        // A later scalar decode must not retain any previous operand's properties.
        let scalar = disasm("200040f9")["operands"][0]["reg"].clone();
        assert_eq!(scalar["name"], "x0");
        for field in [
            "shift",
            "shift_value",
            "shift_register",
            "extend",
            "extend_size",
            "vas",
        ] {
            assert_eq!(scalar[field], 0, "{field}");
        }
    }

    #[test]
    fn recorded_characterization_corpus_matches() {
        for (index, line) in include_str!("../cases.jsonl").lines().enumerate() {
            let case: Value = serde_json::from_str(line).unwrap();
            let request = case["args"][0].as_str().unwrap().to_owned();
            let expected: Value = serde_json::from_str(case["ok"].as_str().unwrap()).unwrap();
            let actual: Value = serde_json::from_str(&scenario(request).unwrap()).unwrap();
            assert_eq!(actual, expected, "recorded case {index}");
        }
    }

    #[test]
    fn source_ids_match() {
        for (n, id, parent, bits, size) in [
            ("x0", 288, 288, 64, 8),
            ("w0", 319, 288, 32, 4),
            ("sp", 351, 351, 64, 8),
            ("wsp", 352, 351, 32, 4),
            ("spsr", 350, 350, 32, 4),
            ("n", 357, 357, 1, 0),
            ("q0", 360, 360, 128, 16),
            ("d0", 392, 360, 64, 8),
            ("v0", 520, 360, 128, 16),
            ("cntfrq_el0", 629, 629, 64, 8),
        ] {
            let r = register_named(n).unwrap();
            assert_eq!(
                (r.id, r.parent, r.bits, r.size),
                (id, parent, bits, size),
                "{n}"
            );
        }
        assert_eq!(generated::REGISTER_ROWS.len(), 997);
    }
    #[test]
    fn aliases_match_cpu_storage() {
        let mut c = Cpu::default();
        c.write_register(register_named("x0").unwrap(), 0xfeed_face_dead_beef);
        c.write_register(register_named("w0").unwrap(), 0x1234);
        assert_eq!(
            c.read_register(register_named("x0").unwrap()),
            0xfeed_face_0000_1234
        );
        c.write_register(register_named("q0").unwrap(), u128::MAX);
        c.write_register(register_named("s0").unwrap(), 0x89ab_cdef);
        assert_eq!(
            c.read_register(register_named("q0").unwrap()),
            u128::MAX ^ 0xffff_ffff | 0x89ab_cdef
        );
        c.write_register(register_named("n").unwrap(), 1);
        assert_eq!(
            c.read_register(register_named("spsr").unwrap()),
            0x8000_0000
        );
    }
    #[test]
    fn reset_retains_exclusive_tags() {
        let mut c = Cpu::default();
        c.exclusive.insert(0x100, ());
        c.memory.insert(0x100, 1);
        c.clear();
        assert!(c.memory.is_empty());
        assert!(c.exclusive.contains_key(&0x100));
    }
    #[test]
    fn capstone_decodes_aarch64() {
        let out =
            scenario(r#"{"ops":[{"op":"decode","address":"0x1000","code":"0b02008b"}]}"#.into())
                .unwrap();
        assert!(out.contains("add x11, x16, x0"), "{out}");
        assert!(out.contains("\"type\":6"), "{out}");
    }
    #[test]
    fn capstone_decodes_sysreg() {
        let out =
            scenario(r#"{"ops":[{"op":"decode","address":"0x1000","code":"20003bd5"}]}"#.into())
                .unwrap();
        assert!(out.contains("ctr_el0"), "{out}");
    }

    #[test]
    fn public_cpu_api_matches_alias_and_memory_rules() {
        let mut cpu = Aarch64Cpu::new();
        let x0 = cpu.register("x0").unwrap();
        let w0 = cpu.register("W0").unwrap();
        cpu.set_concrete_register_value(x0, &BigUint::from(0x1122_3344_5566_7788_u64))
            .unwrap();
        assert_eq!(
            cpu.get_concrete_register_value(w0),
            BigUint::from(0x5566_7788_u32)
        );
        cpu.set_concrete_register_value(w0, &BigUint::from(0xaabb_ccdd_u32))
            .unwrap();
        assert_eq!(
            cpu.get_concrete_register_value(x0),
            BigUint::from(0x1122_3344_aabb_ccdd_u64)
        );
        cpu.set_concrete_memory_value(0x1000, 8, &BigUint::from(0x1234_u32))
            .unwrap();
        assert_eq!(
            cpu.get_concrete_memory_value(0x1000, 8).unwrap(),
            BigUint::from(0x1234_u32)
        );
        assert!(cpu.get_concrete_memory_value(0x1000, 3).is_err());
    }

    #[test]
    fn public_api_disassembly_and_exclusive_tags() {
        let mut cpu = Aarch64Cpu::new();
        let decoded = cpu
            .disassemble(&hex::decode("200040f9").unwrap(), Some(0x1000))
            .unwrap();
        assert_eq!(decoded["disassembly"], "ldr x0, [x1]");
        cpu.set_memory_exclusive_tag(0x2000, 4, true);
        assert!(cpu.is_memory_exclusive(0x2003, 2));
        cpu.clear();
        assert!(cpu.is_memory_exclusive(0x2000, 4));
        assert_eq!(
            cpu.get_concrete_register_value(cpu.program_counter()),
            BigUint::from(0_u32)
        );
    }
}
