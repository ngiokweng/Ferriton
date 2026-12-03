//! Architecture values, register metadata and memory interfaces.
#![forbid(unsafe_code)]

use ferriton_arm_operands_core::ArmOperandProperties;
use num_bigint::BigUint;
use std::{
    fmt,
    ops::{Deref, DerefMut},
};

/// Range metadata, distinct from the numeric BitVector value type.
#[derive(Clone, Debug, Default)]
pub struct BitsVector {
    high: u32,
    low: u32,
}
impl BitsVector {
    pub fn new(high: u32, low: u32) -> Result<Self, String> {
        let mut value = Self::default();
        value.set_bits(high, low)?;
        Ok(value)
    }
    pub fn get_high(&self) -> u32 {
        self.high
    }
    pub fn get_low(&self) -> u32 {
        self.low
    }
    pub fn get_vector_size(&self) -> u32 {
        self.high.wrapping_sub(self.low).wrapping_add(1)
    }
    pub fn get_max_value(&self) -> BigUint {
        let width = self.get_vector_size();
        // Malformed wrapping ranges retain zero masks; valid ranges also cover SME ZA.
        if width == 0 || width > 524288 {
            BigUint::from(0u32)
        } else {
            (BigUint::from(1u32) << width) - 1u32
        }
    }
    pub fn set_high(&mut self, value: u32) -> Result<(), String> {
        self.high = value;
        if value >= 524288 {
            return Err("BitsVector::setHigh(): The highest bit cannot be greater than triton::bitsize::max_supported.".into());
        }
        Ok(())
    }
    pub fn set_low(&mut self, value: u32) -> Result<(), String> {
        self.low = value;
        if value > self.high {
            return Err(
                "BitsVector::setLow(): The lower bit cannot be greater than highest.".into(),
            );
        }
        Ok(())
    }
    pub fn set_bits(&mut self, high: u32, low: u32) -> Result<(), String> {
        self.high = high;
        self.low = low;
        if high >= 524288 {
            return Err("BitsVector::setBits(): The highest bit cannot be greater than triton::bitsize::max_supported.".into());
        }
        if low > high {
            return Err(
                "BitsVector::setBits(): The lower bit cannot be greater than highest.".into(),
            );
        }
        Ok(())
    }
}
impl fmt::Display for BitsVector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bv[{}..{}]", self.high, self.low)
    }
}

/// Global native register identity, not a backing-storage index or CPU handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RegisterId(pub u32);
impl RegisterId {
    pub const INVALID: Self = Self(0);
}

/// Number of global identities, including AArch64 vectors and encoded system-register cells.
pub const REGISTER_ID_COUNT: usize = 2048 + 32768;

/// The native CpuInterface constructor requests metadata through this interface.
pub trait RegisterSource {
    fn get_register(&self, id: RegisterId) -> Result<Register, String>;

    /// Describe a composite view as complete canonical registers and their low bit offsets.
    /// An empty list selects ordinary parent projection; gaps in a composite view read as zero.
    fn register_fragments(&self, _id: RegisterId) -> Vec<(RegisterId, u32)> {
        Vec::new()
    }
}

/// Graph-free memory operand produced by the existing ARM instruction converters.
#[derive(Clone, Debug)]
pub struct DecodedMemoryOperand {
    pub bits: u32,
    pub pc_relative: u64,
    pub base: Register,
    pub index: Register,
    pub segment: Register,
    pub displacement: Immediate,
    pub scale: Immediate,
}

/// A decoded payload before the Context attaches its shared instruction/graph types.
#[derive(Clone, Debug)]
pub enum DecodedOperandValue {
    Register(Register),
    Immediate(Immediate),
    Memory(Box<DecodedMemoryOperand>),
}

/// Metadata written before fallible IT and operand conversion; absent fields are retained.
#[derive(Clone, Debug)]
pub struct DecodedHeader {
    pub architecture: u32,
    pub instruction_type: u32,
    pub size: u32,
    pub disassembly: String,
    pub condition: u32,
    pub write_back: bool,
    pub update_flags: bool,
    pub thumb: Option<bool>,
    pub opcode: Option<Vec<u8>>,
}

/// Ordered in-place writes from a CPU converter, including writes preceding an error.
#[derive(Clone, Debug)]
pub enum InstructionUpdate {
    Header(Box<DecodedHeader>),
    Condition(u32),
    UpdateFlags(bool),
    Operand(Box<DecodedOperandValue>),
    DuplicateFirstOperand,
    Branch,
    ControlFlow,
}

/// Callback-free access to the concrete state represented by an architecture register.
///
/// The register identifier is architecture metadata, so consumers do not need to retain a
/// borrow of a CPU object in their own state. Implementations must bypass any registered
/// architecture callbacks.
pub trait RegisterState: RegisterSource {
    fn register_count(&self) -> usize;

    /// Snapshot a composite view without callbacks when building a symbolic owner for that view.
    /// CPUs exposing register fragments must supply this value; ordinary CPUs may return `None`.
    fn composite_register_value(&self, _id: RegisterId) -> Option<BigUint> {
        None
    }
    fn read_concrete_register_value(&mut self, id: RegisterId) -> Result<BigUint, String>;
    fn write_concrete_register_value(
        &mut self,
        id: RegisterId,
        value: &BigUint,
    ) -> Result<(), String>;
}

/// Callback-free access to the CPU's concrete byte storage.
///
/// Scalar accesses use one of the architecture's supported sizes. Area operations
/// visit consecutive bytes, wrapping at the end of the u64 address space.
pub trait MemoryState {
    /// Width used by the architecture's symbolic memory-array indexes.
    fn gpr_bit_size(&self) -> u32;
    fn read_concrete_memory_value(&self, address: u64, size: usize) -> Result<BigUint, String>;
    fn write_concrete_memory_value(
        &mut self,
        address: u64,
        size: usize,
        value: &BigUint,
    ) -> Result<(), String>;
    /// Write `size` physical bytes after checking the operand's independent `bits` width.
    /// CPUs supporting custom public ranges override this callback-free boundary.
    fn write_concrete_memory_operand(
        &mut self,
        address: u64,
        size: usize,
        bits: u32,
        value: &BigUint,
    ) -> Result<(), String> {
        if size.checked_mul(8) != Some(bits as usize) {
            return Err(
                "Custom memory bit widths are unsupported by this CPU implementation.".into(),
            );
        }
        self.write_concrete_memory_value(address, size, value)
    }
    fn read_concrete_memory_area(&self, address: u64, size: usize) -> Vec<u8>;
    fn write_concrete_memory_area(&mut self, address: u64, bytes: &[u8]);
    fn is_concrete_memory_defined(&self, address: u64, size: usize) -> bool;
    fn clear_concrete_memory(&mut self, address: u64, size: usize);
}

#[derive(Clone, Debug)]
pub struct Register {
    bits: BitsVector,
    properties: ArmOperandProperties,
    id: RegisterId,
    name: String,
    parent: RegisterId,
    mutable: bool,
}
impl Default for Register {
    fn default() -> Self {
        Self {
            bits: BitsVector::default(),
            properties: ArmOperandProperties::new(),
            id: RegisterId::INVALID,
            name: "unknown".into(),
            parent: RegisterId::INVALID,
            mutable: true,
        }
    }
}
impl Register {
    pub fn new(
        id: RegisterId,
        name: String,
        parent: RegisterId,
        high: u32,
        low: u32,
        mutable: bool,
    ) -> Result<Self, String> {
        Ok(Self {
            bits: BitsVector::new(high, low)?,
            properties: ArmOperandProperties::new(),
            id,
            name,
            parent,
            mutable,
        })
    }
    pub fn from_cpu(cpu: &impl RegisterSource, id: RegisterId) -> Result<Self, String> {
        if id == RegisterId::INVALID {
            Ok(Self::default())
        } else {
            cpu.get_register(id)
        }
    }
    pub fn get_id(&self) -> RegisterId {
        self.id
    }
    pub fn get_parent(&self) -> RegisterId {
        self.parent
    }
    pub fn get_bit_size(&self) -> u32 {
        self.get_vector_size()
    }
    pub fn get_size(&self) -> u32 {
        self.get_vector_size() / 8
    }
    pub fn get_name(&self) -> String {
        if self.properties.get_vas_type() == 0 {
            self.name.clone()
        } else {
            format!("{}.{}", self.name, self.properties.get_vas_name())
        }
    }
    pub fn get_type(&self) -> u32 {
        3
    }
    pub fn is_mutable(&self) -> bool {
        self.mutable
    }
    pub fn properties(&self) -> &ArmOperandProperties {
        &self.properties
    }
    pub fn properties_mut(&mut self) -> &mut ArmOperandProperties {
        &mut self.properties
    }
    pub fn is_overlap_with(&self, other: &Self) -> bool {
        self.parent == other.parent
            && ((self.get_low() <= other.get_low() && other.get_low() <= self.get_high())
                || (other.get_low() <= self.get_low() && self.get_low() <= other.get_high()))
    }
    pub fn is_less_than(&self, other: &Self) -> bool {
        self.id < other.id
    }
}
impl Deref for Register {
    type Target = BitsVector;
    fn deref(&self) -> &BitsVector {
        &self.bits
    }
}
impl DerefMut for Register {
    fn deref_mut(&mut self) -> &mut BitsVector {
        &mut self.bits
    }
}
impl PartialEq for Register {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Register {}
impl fmt::Display for Register {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{} {}",
            self.get_name(),
            self.get_bit_size(),
            self.bits
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Endianness {
    Little,
    Big,
}

#[derive(Clone, Debug, Default)]
pub struct Immediate {
    bits: BitsVector,
    properties: ArmOperandProperties,
    value: u64,
}
impl Immediate {
    pub fn new(value: u64, size: u32) -> Result<Self, String> {
        let mut immediate = Self::default();
        immediate.set_value(value, size)?;
        Ok(immediate)
    }
    pub fn from_float(value: f64, size: u32, endian: Endianness) -> Result<Self, String> {
        let swap = matches!(endian, Endianness::Big) != cfg!(target_endian = "big");
        let integer = match size {
            8 => {
                let n = value.to_bits();
                if swap { n.swap_bytes() } else { n }
            }
            4 => {
                let n = (value as f32).to_bits();
                u64::from(if swap { n.swap_bytes() } else { n })
            }
            2 => {
                let n = native_half(value as f32);
                u64::from(if swap { n.swap_bytes() } else { n })
            }
            _ => return Err("Immediate::Immediate(double): Invalid encoding size.".into()),
        };
        Self::new(integer, size)
    }
    pub fn set_value(&mut self, value: u64, size: u32) -> Result<(), String> {
        let size = if size != 0 {
            size
        } else if value <= 0xff {
            1
        } else if value <= 0xffff {
            2
        } else if value <= 0xffff_ffff {
            4
        } else {
            8
        };
        if !matches!(size, 1 | 2 | 4 | 8 | 10 | 16 | 32 | 64) {
            return Err("Immediate::setValue(): size must be aligned.".into());
        }
        self.value = match size {
            1 => value & 0xff,
            2 => value & 0xffff,
            4 => value & 0xffff_ffff,
            _ => value,
        };
        self.bits.set_bits(size * 8 - 1, 0)
    }
    pub fn get_value(&self) -> u64 {
        self.value
    }
    pub fn get_bit_size(&self) -> u32 {
        self.get_vector_size()
    }
    pub fn get_size(&self) -> u32 {
        self.get_vector_size() / 8
    }
    pub fn get_type(&self) -> u32 {
        1
    }
    pub fn properties(&self) -> &ArmOperandProperties {
        &self.properties
    }
    pub fn properties_mut(&mut self) -> &mut ArmOperandProperties {
        &mut self.properties
    }
    fn ordering_key(&self) -> u64 {
        let mut seed = 0u64;
        for value in [self.value, u64::from(self.get_size())] {
            seed ^= value
                .wrapping_add(0x9e37_79b9_7f4a_7c13)
                .wrapping_add(seed << 6)
                .wrapping_add(seed >> 2);
        }
        seed
    }
    /// Native hash ordering; collisions need not agree with value equality.
    pub fn is_less_than(&self, other: &Self) -> bool {
        self.ordering_key() < other.ordering_key()
    }
}
impl Deref for Immediate {
    type Target = BitsVector;
    fn deref(&self) -> &BitsVector {
        &self.bits
    }
}
impl DerefMut for Immediate {
    fn deref_mut(&mut self) -> &mut BitsVector {
        &mut self.bits
    }
}
impl PartialEq for Immediate {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.get_size() == other.get_size()
    }
}
impl Eq for Immediate {}
impl fmt::Display for Immediate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "0x{:x}:{} {}",
            self.value,
            self.get_bit_size(),
            self.bits
        )
    }
}

// Faithful port of utils/softfloat.cpp, including truncation and NaN quirks.
fn native_half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = ((bits >> 13) & 0x3ff) as u16;
    if exponent <= 0 {
        if exponent < -10 {
            sign
        } else {
            sign | ((mantissa | 0x400) >> (1 - exponent))
        }
    } else if exponent == 143 {
        sign | if mantissa != 0 { 0x7fff } else { 0x7c00 }
    } else if exponent > 30 {
        sign | 0x7c00
    } else {
        sign | ((exponent as u16) << 10) | mantissa
    }
}
