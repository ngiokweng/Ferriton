//! AArch64 registers, concrete state and instruction decoding.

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

mod generated;
mod metadata;
mod scalable;

pub use scalable::{
    FFR_REGISTER_ID, P_REGISTER_BASE, SVCR_REGISTER_ID, ZA_REGISTER_ID, ZA_ROW_REGISTER_BASE,
    ZA_TILE_REGISTER_BASE, Z_REGISTER_BASE,
};

pub use metadata::{
    aarch64_instruction_by_capstone_id, aarch64_instruction_by_name, aarch64_instructions,
    Aarch64Instruction,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RegKind {
    Full,
    W,
    VectorFull,
    VectorPart,
    Flag,
    Zero,
    Scalable,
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
            .map(|row| row.1)
            .or_else(|| {
                scalable::NAMES
                    .iter()
                    .find(|row| row.0 == self.id)
                    .map(|row| row.1)
            })
            .unwrap_or("unknown")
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

fn register_by_id(id: u32, vl: u32, svl: u32) -> Option<Reg> {
    if let Some(row) = generated::REGISTER_ROWS.iter().find(|row| row.0 == id) {
        let mut register = register_named(row.1)?;
        if vl > 128 {
            if let Some(index) = scalable::vector_index(id) {
                register.parent = Z_REGISTER_BASE + index;
            }
        }
        return Some(register);
    }
    let (bits, parent) = match id {
        Z_REGISTER_BASE..=1531 => (
            vl,
            if vl == 128 {
                360 + id - Z_REGISTER_BASE
            } else {
                id
            },
        ),
        P_REGISTER_BASE..=1547 | FFR_REGISTER_ID => (vl / 8, id),
        ZA_REGISTER_ID => (svl * svl / 8, id),
        SVCR_REGISTER_ID => (64, id),
        ZA_ROW_REGISTER_BASE..=1855 if id - ZA_ROW_REGISTER_BASE < svl / 8 => (svl, id),
        _ => {
            let (_, bytes) = scalable::tile(id)?;
            (svl * svl / (8 * bytes), id)
        }
    };
    Some(Reg {
        id,
        parent,
        bits,
        size: bits / 8,
        mutable: true,
        kind: RegKind::Scalable,
    })
}

fn register_with_lengths(name: &str, vl: u32, svl: u32) -> Option<Reg> {
    let name = name.to_ascii_lowercase();
    let id = generated::REGISTER_ROWS
        .iter()
        .find(|row| row.1 == name)
        .map(|row| row.0)
        .or_else(|| {
            scalable::NAMES
                .iter()
                .find(|row| row.1 == name)
                .map(|row| row.0)
        })?;
    register_by_id(id, vl, svl)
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
    allocation_tags: BTreeMap<u64, u8>,
    exclusive: BTreeMap<u64, ()>,
    scalable: scalable::ScalableState,
}

impl Cpu {
    fn read_register_unobserved(&self, r: Reg) -> u128 {
        if r.name() == "nzcv" {
            return self.registers.get(&350).copied().unwrap_or(0) & 0xf000_0000;
        }
        // These implementation-defined sizes must stay valid after reset as well.
        if matches!(r.name(), "gmid_el1" | "dczid_el0") {
            return self.registers.get(&r.id).copied().unwrap_or(4);
        }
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
    fn write_register_unobserved(&mut self, r: Reg, value: u128) {
        if r.name() == "nzcv" {
            let old = self.registers.get(&350).copied().unwrap_or(0);
            self.registers
                .insert(350, (old & !0xf000_0000) | (value & 0xf000_0000));
            return;
        }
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
    fn register_by_id(&self, id: u32) -> Option<Reg> {
        register_by_id(id, self.scalable.active_length(), self.scalable.svl)
    }
    fn register_named(&self, name: &str) -> Option<Reg> {
        register_with_lengths(name, self.scalable.active_length(), self.scalable.svl)
    }
    fn read_register_big(&self, r: Reg) -> BigUint {
        if let Some(index) = scalable::vector_index(r.id) {
            return self.scalable.read(Z_REGISTER_BASE + index) & scalable::mask(r.bits);
        }
        if r.kind == RegKind::Scalable {
            return self.scalable.read(r.id) & scalable::mask(r.bits);
        }
        BigUint::from(self.read_register_unobserved(r))
    }
    fn write_register_big(&mut self, r: Reg, value: &BigUint) {
        if let Some(index) = scalable::vector_index(r.id) {
            let id = Z_REGISTER_BASE + index;
            let bits = self.scalable.active_length();
            let view_mask = scalable::mask(r.bits.min(bits));
            let old = self.scalable.read(id);
            let result = (old & (scalable::mask(bits) ^ &view_mask)) | (value & &view_mask);
            self.scalable.write(id, &result);
            self.registers.insert(
                360 + index,
                (&result & scalable::mask(128)).to_u128().unwrap_or(0),
            );
        } else if r.kind == RegKind::Scalable {
            self.scalable.write(r.id, value);
            self.sync_vector_aliases();
        } else {
            self.write_register_unobserved(r, value.to_u128().unwrap_or(0));
        }
    }
    fn sync_vector_aliases(&mut self) {
        for index in 0..32 {
            let value = self.scalable.read(Z_REGISTER_BASE + index) & scalable::mask(128);
            self.registers
                .insert(360 + index, value.to_u128().unwrap_or(0));
        }
    }
    fn read_area(&mut self, address: u64, size: usize) -> Vec<u8> {
        (0..size)
            .map(|i| {
                let a = address.wrapping_add(i as u64);

                self.read_byte_unobserved(a)
            })
            .collect()
    }
    fn write_area(&mut self, address: u64, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            let a = address.wrapping_add(i as u64);

            self.memory.insert(a, *b);
        }
    }
    fn read_value(&mut self, address: u64, size: usize) -> Result<BigUint, String> {
        if size == 0 || size > 64 {
            return Err("Cpu:AArch64Cpu::getConcreteMemoryValue(): Invalid size memory.".into());
        }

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
        self.allocation_tags.clear();
        self.scalable.clear();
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
        self.cpu
            .allocation_tags
            .clone_from(&source.cpu.allocation_tags);
        self.cpu.exclusive.clone_from(&source.cpu.exclusive);
        self.cpu.scalable.clone_from(&source.cpu.scalable);
    }

    /// Borrow every defined physical byte, including explicitly stored zeros.
    pub fn concrete_memory(&self) -> &BTreeMap<u64, u8> {
        &self.cpu.memory
    }

    /// Read the four-bit allocation tag for the 16-byte granule containing `address`.
    /// Addresses name the flat memory image; absent granules have tag zero.
    pub fn allocation_tag(&self, address: u64) -> u8 {
        self.cpu
            .allocation_tags
            .get(&(address & !15))
            .copied()
            .unwrap_or(0)
    }

    /// Set a granule's allocation tag, rejecting values wider than four bits.
    /// This independent tag plane does not modify data bytes or exclusive tags.
    pub fn set_allocation_tag(&mut self, address: u64, tag: u8) -> Result<(), String> {
        if tag > 15 {
            return Err("AArch64Cpu::setAllocationTag(): Tag must fit four bits.".into());
        }
        self.cpu.allocation_tags.insert(address & !15, tag);
        Ok(())
    }

    /// Borrow defined allocation tags keyed by aligned addresses in the flat memory image.
    pub fn allocation_tags(&self) -> &BTreeMap<u64, u8> {
        &self.cpu.allocation_tags
    }

    /// Snapshot physical registers, sparse memory and exclusive tags into a fresh CPU.
    pub fn concrete_snapshot(&self) -> Self {
        Self {
            cpu: Cpu {
                registers: self.cpu.registers.clone(),
                memory: self.cpu.memory.clone(),
                allocation_tags: self.cpu.allocation_tags.clone(),
                exclusive: self.cpu.exclusive.clone(),
                scalable: self.cpu.scalable.clone(),
            },
        }
    }
}

impl ferriton_architecture_values_core::RegisterSource for Aarch64Cpu {
    fn register_fragments(&self, id: RegisterId) -> Vec<(RegisterId, u32)> {
        let svl = self.cpu.scalable.svl;
        if id.0 == 910 {
            return vec![
                (RegisterId(358), 28),
                (RegisterId(356), 29),
                (RegisterId(359), 30),
                (RegisterId(357), 31),
            ];
        }
        let (tile, stride) = if id.0 == ZA_REGISTER_ID {
            (0, 1)
        } else if let Some(layout) = scalable::tile(id.0) {
            layout
        } else {
            return Vec::new();
        };
        (0..svl / (8 * stride))
            .map(|row| {
                (
                    RegisterId(ZA_ROW_REGISTER_BASE + tile + row * stride),
                    row * svl,
                )
            })
            .collect()
    }

    fn get_register(
        &self,
        id: ferriton_architecture_values_core::RegisterId,
    ) -> Result<ferriton_architecture_values_core::Register, String> {
        let register = self
            .cpu
            .register_by_id(id.0)
            .ok_or("AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
        decoded_register(register, &ArmOperandProperties::new())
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
    fn composite_register_value(&self, id: RegisterId) -> Option<BigUint> {
        self.cpu
            .register_by_id(id.0)
            .map(|register| self.cpu.read_register_big(register))
    }
    fn register_count(&self) -> usize {
        ferriton_architecture_values_core::REGISTER_ID_COUNT
    }

    fn read_concrete_register_value(
        &mut self,
        id: ferriton_architecture_values_core::RegisterId,
    ) -> Result<BigUint, String> {
        let register = self
            .cpu
            .register_by_id(id.0)
            .ok_or("AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
        Ok(self.cpu.read_register_big(register))
    }

    fn write_concrete_register_value(
        &mut self,
        id: ferriton_architecture_values_core::RegisterId,
        value: &BigUint,
    ) -> Result<(), String> {
        let register = self
            .cpu
            .register_by_id(id.0)
            .ok_or("AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
        Self::validate_concrete_register_write(register.bits, value)?;
        self.cpu.write_register_big(register, value);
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
        self.cpu.register_named(name).map(Register).ok_or_else(|| {
            "Cpu:AArch64Cpu::getRegister(): Invalid register for this architecture.".into()
        })
    }

    pub fn all_registers(&self) -> Vec<Register> {
        generated::REGISTER_ROWS
            .iter()
            .map(|row| row.0)
            .chain(scalable::NAMES.iter().map(|row| row.0))
            .filter_map(|id| self.cpu.register_by_id(id).map(Register))
            .collect()
    }

    pub fn parent_registers(&self) -> Vec<Register> {
        self.all_registers()
            .into_iter()
            .filter(|r| {
                r.id() == r.parent_id()
                    && !(520..=551).contains(&r.id())
                    && r.id() != ZA_REGISTER_ID
            })
            .collect()
    }

    /// Return the configured non-streaming SVE vector length in bits.
    pub fn sve_vector_length(&self) -> u32 {
        self.cpu.scalable.vl
    }

    /// Set VL in bits, preserving low state bits and rejecting nonarchitectural lengths.
    pub fn set_sve_vector_length(&mut self, bits: u32) -> Result<(), String> {
        scalable::validate_length(bits)?;
        self.cpu.scalable.vl = bits;
        self.cpu.scalable.resize();
        self.cpu.sync_vector_aliases();
        Ok(())
    }

    /// Return the configured SME streaming vector length in bits.
    pub fn sme_vector_length(&self) -> u32 {
        self.cpu.scalable.svl
    }

    /// Set SVL in bits, resizing streaming vectors and the SME accumulator byte rows.
    pub fn set_sme_vector_length(&mut self, bits: u32) -> Result<(), String> {
        scalable::validate_length(bits)?;
        self.cpu.scalable.svl = bits;
        self.cpu.scalable.resize();
        self.cpu.sync_vector_aliases();
        Ok(())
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
        self.cpu
            .read_register_big(self.cpu.register_by_id(register.0.id).unwrap_or(register.0))
    }

    pub fn set_concrete_register_value(
        &mut self,
        register: Register,
        value: &BigUint,
    ) -> Result<(), String> {
        let register = self
            .cpu
            .register_by_id(register.0.id)
            .ok_or("AArch64Cpu::getRegister(): Invalid register for this architecture.")?;
        Self::validate_concrete_register_write(register.bits, value)?;
        self.cpu.write_register_big(register, value);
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

    /// Clear every local exclusive reservation, as required by CLREX.
    pub fn clear_exclusive_tags(&mut self) {
        self.cpu.exclusive.clear();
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
        decode_resolved(
            code,
            address,
            self.cpu.scalable.active_length(),
            self.cpu.scalable.svl,
            &mut emit,
        )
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

fn capstone_register(id: u32, vl: u32, svl: u32) -> Reg {
    let id = match id {
        1 => FFR_REGISTER_ID,
        10 => ZA_REGISTER_ID,
        0xda12 => SVCR_REGISTER_ID,
        107..=122 => P_REGISTER_BASE + id - 107,
        247..=278 => Z_REGISTER_BASE + id - 247,
        279..=309 => ZA_TILE_REGISTER_BASE + id - 279,
        _ => generated::capstone_register_id(id),
    };
    register_by_id(id, vl, svl).unwrap_or_else(invalid_register)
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
    vl: u32,
    svl: u32,
) -> Result<(Value, Option<DecodedOperandValue>), String> {
    let mut properties = shifted_properties(raw.shift)?;
    match raw.op_type {
        Arm64OperandType::Reg(id) => {
            let r = capstone_register(u32::from(id.0), vl, svl);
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
                let register = capstone_register(u32::from(id.0), vl, svl);
                (register.id != 0).then_some(register)
            };
            let base = to_reg(m.base());
            let index = to_reg(m.index());
            let basej = base
                .map(register_json)
                .unwrap_or_else(|| register_json(register_named("xzr").unwrap().invalid()));
            extend_properties(&mut properties, raw.ext, base.map_or(64, |r| r.bits))?;
            let indexj =
                register_with_properties(index.unwrap_or_else(invalid_register), &properties);
            let imm_size = base.or(index).map_or(8, |r| r.size.min(8)) as usize;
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
            let bits = if size == 2 {
                // FP immediates are VFPExpandImm constants or zero, exactly representable in FP16.
                let raw = v.to_bits();
                let sign = (raw >> 48) & 0x8000;
                let magnitude = raw & 0x7fffffffffffffff;
                if magnitude == 0 {
                    sign as i64
                } else {
                    let exponent = (raw >> 52) & 0x7ff;
                    if !(1009..=1038).contains(&exponent) || raw & ((1u64 << 42) - 1) != 0 {
                        return Err("Disassembly:Aarch64Cpu::disassembly(): Cannot correctly decode FP operand".into());
                    }
                    (sign | ((exponent - 1008) << 10) | ((raw >> 42) & 0x3ff)) as i64
                }
            } else if size <= 4 {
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
                json!({"reg":register_json(capstone_register(id, vl, svl))}),
                Some(DecodedOperandValue::Register(decoded_register(
                    capstone_register(id, vl, svl),
                    &ArmOperandProperties::new(),
                )?)),
            ))
        }
        Arm64OperandType::Barrier(_) => Ok((json!({"barrier":true}), None)),
        Arm64OperandType::Invalid => {
            Err("Disassembly:AArch64Cpu::disassembly(): Invalid operand.".into())
        }
        Arm64OperandType::Cimm(v) => Ok((
            json!({"imm":imm(v,8,&properties)}),
            Some(DecodedOperandValue::Immediate(decoded_immediate(
                v,
                8,
                &properties,
            )?)),
        )),
        Arm64OperandType::Prefetch(v) => {
            let value = v as i64 - 1;
            Ok((
                json!({"imm":imm(value,8,&properties)}),
                Some(DecodedOperandValue::Immediate(decoded_immediate(
                    value,
                    8,
                    &properties,
                )?)),
            ))
        }
        Arm64OperandType::SVCR(mode) => Ok((
            json!({"imm":imm(mode as i64,8,&properties)}),
            Some(DecodedOperandValue::Immediate(decoded_immediate(
                mode as i64,
                8,
                &properties,
            )?)),
        )),
        Arm64OperandType::SMEIndex(index) => {
            let register = capstone_register(u32::from(index.reg().0), vl, svl);
            let base = capstone_register(u32::from(index.base().0), vl, svl);
            properties.set_vector_index(index.disp());
            properties.set_shift_register(base.id);
            Ok((
                json!({"reg":register_with_properties(register,&properties),"sme_base":base.id,"sme_displacement":index.disp()}),
                Some(DecodedOperandValue::Register(decoded_register(
                    register,
                    &properties,
                )?)),
            ))
        }
        Arm64OperandType::Pstate(field) => {
            let name = match field as u32 {
                3 => "uao",
                4 => "pan",
                5 => "spsel",
                26 => "dit",
                30 | 31 => "daif",
                _ => {
                    return Err(
                        "Disassembly:AArch64Cpu::disassembly(): Invalid PSTATE field.".into(),
                    )
                }
            };
            let register = register_with_lengths(name, vl, svl).ok_or("Unknown PSTATE register")?;
            Ok((
                json!({"reg":register_json(register)}),
                Some(DecodedOperandValue::Register(decoded_register(
                    register,
                    &properties,
                )?)),
            ))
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
    decode_resolved(
        &bytes,
        address,
        cpu.scalable.active_length(),
        cpu.scalable.svl,
        &mut |_| Ok(()),
    )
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
    vl: u32,
    svl: u32,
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
        | "sttrb" | "sturb" | "stxrb" | "ldlarb" | "stllrb" => 1,
        "ldarh" | "ldaprh" | "ldaxrh" | "ldrh" | "ldrsh" | "ldtrh" | "ldtrsh" | "ldurh"
        | "ldursh" | "ldapurh" | "ldapursh" | "ldxrh" | "stlrh" | "stlurh" | "stlxrh" | "strh"
        | "sttrh" | "sturh" | "stxrh" | "ldlarh" | "stllrh" => 2,
        "ldrsw" | "ldtrsw" | "ldursw" | "ldapursw" => 4,
        "ld64b" | "st64b" | "st64bv" | "st64bv0" => 64,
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
    let mut raw_operands: Vec<_> = arm.operands().collect();
    let mops_copy = insn
        .mnemonic()
        .unwrap_or_default()
        .strip_prefix("cpyf")
        .or_else(|| insn.mnemonic().unwrap_or_default().strip_prefix("cpy"))
        .is_some_and(|suffix| suffix.starts_with(['p', 'm', 'e']));
    let mops_set = insn
        .mnemonic()
        .unwrap_or_default()
        .strip_prefix("setg")
        .or_else(|| insn.mnemonic().unwrap_or_default().strip_prefix("set"))
        .is_some_and(|suffix| suffix.starts_with(['p', 'm', 'e']));
    if mops_copy || mops_set {
        // Capstone 5 exposes invalid placeholders for MOPS writeback operands.
        // All three scalar owners are encoded directly, so retain their identity
        // independently of the printed brackets and exclamation marks.
        let word = u32::from_le_bytes(
            insn.bytes()
                .try_into()
                .map_err(|_| "Invalid MOPS opcode size")?,
        );
        let d = word & 31;
        let s = (word >> 16) & 31;
        let n = (word >> 5) & 31;
        for index in if mops_copy { [d, s, n] } else { [d, n, s] } {
            let register = register_with_lengths(
                if index == 31 {
                    "xzr".into()
                } else {
                    format!("x{index}")
                }
                .as_str(),
                vl,
                svl,
            )
            .ok_or("Invalid MOPS register")?;
            emit_operand(
                (
                    json!({"reg":register_json(register)}),
                    Some(DecodedOperandValue::Register(decoded_register(
                        register,
                        &ArmOperandProperties::new(),
                    )?)),
                ),
                &mut operands,
                emit,
            )?;
        }
        raw_operands.clear();
    }
    if matches!(
        insn.mnemonic(),
        Some("ld64b" | "st64b" | "st64bv" | "st64bv0")
    ) {
        // Capstone 5 omits Rt from LS64 detail, even when it exposes Rs.
        // Reconstruct the scalar operands in architectural order from the encoding.
        let word = u32::from_le_bytes(insn.bytes().try_into().map_err(|_| "Invalid LS64 opcode")?);
        let status = matches!(insn.mnemonic(), Some("st64bv" | "st64bv0"));
        let registers = if status {
            vec![(word >> 16) & 31, word & 31]
        } else {
            vec![word & 31]
        };
        for index in registers {
            let name = if index == 31 {
                "xzr".into()
            } else {
                format!("x{index}")
            };
            let register = register_with_lengths(&name, vl, svl).ok_or("Invalid LS64 register")?;
            emit_operand(
                (
                    json!({"reg":register_json(register)}),
                    Some(DecodedOperandValue::Register(decoded_register(
                        register,
                        &ArmOperandProperties::new(),
                    )?)),
                ),
                &mut operands,
                emit,
            )?;
        }
        raw_operands.retain(|operand| matches!(operand.op_type, Arm64OperandType::Mem(_)));
        size = 8;
    }
    let scalable_operands = raw_operands.iter().any(|operand| match operand.op_type {
        Arm64OperandType::Reg(register) => {
            matches!(u32::from(register.0), 1 | 10 | 107..=122 | 247..=309)
        }
        Arm64OperandType::SMEIndex(_) => true,
        _ => false,
    });
    if matches!(id, 236 | 237)
        && !raw_operands.first().is_some_and(|op| {
            matches!(
                op.op_type,
                Arm64OperandType::Imm(_) | Arm64OperandType::Prefetch(_)
            )
        })
    {
        // Capstone's prefetch printer omits the hint operand from its detail
        // record. PRFM/PRFUM encode prfop directly in bits [4:0].
        let hint = i64::from(insn.bytes()[0] & 31);
        let properties = ArmOperandProperties::new();
        emit_operand(
            (
                json!({"imm":imm(hint,8,&properties)}),
                Some(DecodedOperandValue::Immediate(decoded_immediate(
                    hint,
                    8,
                    &properties,
                )?)),
            ),
            &mut operands,
            emit,
        )?;
    }
    if matches!(id, 151..=158 | 344..=347) {
        // Capstone attaches a structure-list lane selector only to its last
        // register. Every register in the list accesses that same element.
        let lane = raw_operands.iter().filter_map(|op| op.vector_index).next();
        if let Some(lane) = lane {
            for op in &mut raw_operands {
                if matches!(op.op_type, Arm64OperandType::Mem(_)) {
                    break;
                }
                if matches!(op.op_type, Arm64OperandType::Reg(_)) {
                    op.vector_index = Some(lane);
                }
            }
        }
    }
    for raw in raw_operands {
        match raw.op_type {
            Arm64OperandType::Imm(mut v) => {
                if operands
                    .last()
                    .is_some_and(|o: &Value| o.get("mem").is_some())
                {
                    size = 8;
                }
                let properties = if let Arm64Shift::Msl(shift) = raw.shift {
                    // MSL fills the vacated low bits with ones, unlike LSL.
                    v = (((v as u64) << shift) | ((1u64 << shift) - 1)) as i64;
                    ArmOperandProperties::new()
                } else {
                    shifted_properties(raw.shift)?
                };
                let immediate_size = if size == 0 || size > 16 { 8 } else { size };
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
            Arm64OperandType::Sys(id) if insn.mnemonic() == Some("dc") => {
                let properties = ArmOperandProperties::new();
                emit_operand(
                    (
                        json!({"imm":imm(i64::from(id),8,&properties)}),
                        Some(DecodedOperandValue::Immediate(decoded_immediate(
                            i64::from(id),
                            8,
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
                    if capstone_register(*raw_id, vl, svl).id == 0
                        && is_raw_system_register_name(system_name)
                    {
                        return Err(
                            "Disassembly:AArch64Cpu::disassembly(): Invalid operand.".into()
                        );
                    }
                }
                let j = operand(raw, size, vl, svl)?;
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
                // A scalable access can exceed the scalar MemoryAccess limit.
                // The SVE executor visits active lanes using the encoded element
                // size; this descriptor denotes the first addressable byte.
                let mut j = operand(raw, if scalable_operands { 1 } else { size }, vl, svl)?;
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
            Arm64OperandType::Fp(_) => {
                // A predicate or an entire Z register does not describe the FP element width.
                let destination = insn
                    .op_str()
                    .unwrap_or_default()
                    .split(',')
                    .next()
                    .unwrap_or_default()
                    .trim();
                let element = destination
                    .rsplit_once('.')
                    .and_then(|(_, arrangement)| arrangement.chars().last())
                    .or_else(|| destination.chars().next());
                let fp_size = match element {
                    Some('h') => 2,
                    Some('s') => 4,
                    Some('d') => 8,
                    _ => size.min(8),
                };
                emit_operand(operand(raw, fp_size, vl, svl)?, &mut operands, emit)?;
            }
            Arm64OperandType::Invalid
                if scalable_operands && insn.op_str().unwrap_or_default().contains("[z") =>
            {
                // Capstone 5 emits an invalid placeholder for vector-address
                // displacements. Preserve the encoded printer value for the SVE
                // gather/scatter executor instead of rejecting a valid opcode.
                let text = insn.op_str().unwrap_or_default();
                let displacement = text
                    .rsplit_once('#')
                    .and_then(|(_, value)| value.split([']', ',']).next())
                    .and_then(|value| {
                        let value = value.trim();
                        let (negative, digits) = value
                            .strip_prefix('-')
                            .map_or((false, value), |v| (true, v));
                        parse_unsigned(digits).ok().map(|v| {
                            if negative {
                                (v as i64).wrapping_neg()
                            } else {
                                v as i64
                            }
                        })
                    })
                    .unwrap_or(0);
                let properties = ArmOperandProperties::new();
                emit_operand(
                    (
                        json!({"imm":imm(displacement,8,&properties)}),
                        Some(DecodedOperandValue::Immediate(decoded_immediate(
                            displacement,
                            8,
                            &properties,
                        )?)),
                    ),
                    &mut operands,
                    emit,
                )?;
            }
            _ => emit_operand(operand(raw, size, vl, svl)?, &mut operands, emit)?,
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
