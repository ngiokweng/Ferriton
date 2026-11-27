//! Native BitsVector range metadata, Register and Immediate value semantics.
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
        // The native unsigned shift count wraps when width > 512, yielding zero.
        if width == 0 || width > 512 {
            BigUint::from(0u32)
        } else {
            (BigUint::from(1u32) << width) - 1u32
        }
    }
    pub fn set_high(&mut self, value: u32) -> Result<(), String> {
        self.high = value;
        if value >= 512 {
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
        if high >= 512 {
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

/// Number of entries in Triton's global `register_e` table at the pinned source revision.
pub const REGISTER_ID_COUNT: usize = 1436;

/// The native CpuInterface constructor requests metadata through this interface.
pub trait RegisterSource {
    fn get_register(&self, id: RegisterId) -> Result<Register, String>;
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

#[cfg(feature = "verification")]
pub use verification::scenario;

#[cfg(feature = "verification")]
mod verification {
    use super::*;
    use pyo3::{
        prelude::*,
        types::{PyBool, PyInt, PyList},
    };
    use serde_json::{Value, json};

    #[derive(Clone, Copy)]
    enum Kind {
        Range,
        Register,
        Immediate,
    }
    #[derive(Clone)]
    enum State {
        Range(BitsVector),
        Register(Register),
        Immediate(Immediate),
    }
    impl State {
        fn new(kind: Kind) -> Self {
            match kind {
                Kind::Range => Self::Range(BitsVector::default()),
                Kind::Register => Self::Register(Register::default()),
                Kind::Immediate => Self::Immediate(Immediate::default()),
            }
        }
        fn bits(&self) -> &BitsVector {
            match self {
                Self::Range(v) => v,
                Self::Register(v) => v,
                Self::Immediate(v) => v,
            }
        }
        fn bits_mut(&mut self) -> &mut BitsVector {
            match self {
                Self::Range(v) => v,
                Self::Register(v) => v,
                Self::Immediate(v) => v,
            }
        }
        fn properties_mut(&mut self) -> Option<&mut ArmOperandProperties> {
            match self {
                Self::Range(_) => None,
                Self::Register(v) => Some(v.properties_mut()),
                Self::Immediate(v) => Some(v.properties_mut()),
            }
        }
        fn snapshot(&self) -> Value {
            let bits = self.bits();
            let text = match self {
                Self::Range(v) => v.to_string(),
                Self::Register(v) => v.to_string(),
                Self::Immediate(v) => v.to_string(),
            };
            let mut row = json!({"high":bits.get_high(),"low":bits.get_low(),"bits":bits.get_vector_size(),"max":bits.get_max_value().to_string(),"text":text,"pointer_text":text});
            let properties = match self {
                Self::Range(_) => return row,
                Self::Register(v) => {
                    row["id"] = json!(v.id.0);
                    row["parent"] = json!(v.parent.0);
                    row["name"] = json!(v.get_name());
                    row["mutable"] = json!(v.mutable);
                    row["type"] = json!(v.get_type());
                    v.properties()
                }
                Self::Immediate(v) => {
                    row["value"] = json!(v.value);
                    row["type"] = json!(v.get_type());
                    v.properties()
                }
            };
            row["size"] = json!(bits.get_vector_size() / 8);
            row["properties"] = json!({"shift":properties.get_shift_type(),"shift_immediate":properties.get_shift_immediate(),"shift_register":properties.get_shift_register(),"extend":properties.get_extend_type(),"extend_size":properties.get_extend_size(),"vas":properties.get_vas_type(),"vas_name":properties.get_vas_name(),"vas_size":properties.get_vas_size(),"vector_index":properties.get_vector_index(),"subtracted":properties.is_subtracted()});
            row
        }
    }

    enum Operation {
        Snapshot,
        Reset,
        Save,
        Restore,
        SelfAssign,
        Cpu(u32, RegisterId),
        Float(u64, u32, Endianness),
        SetValue(u64, u32),
        NewRange(u32, u32),
        NewRegister(RegisterId, String, RegisterId, u32, u32, bool),
        NewImmediate(u64, u32),
        High(u32),
        Low(u32),
        Bits(u32, u32),
        Property(String, u32),
        VectorIndex(i32),
        Subtracted(bool),
    }
    fn invalid() -> PyErr {
        pyo3::exceptions::PyValueError::new_err("invalid request")
    }
    fn unsigned(op: &Bound<'_, PyAny>, field: &str) -> PyResult<u64> {
        let value = op.get_item(field)?;
        if value.is_instance_of::<PyBool>() {
            return Err(invalid());
        }
        value.cast::<PyInt>()?.extract()
    }
    fn u32_field(op: &Bound<'_, PyAny>, field: &str) -> PyResult<u32> {
        u32::try_from(unsigned(op, field)?).map_err(|_| invalid())
    }
    fn identifier(op: &Bound<'_, PyAny>, field: &str) -> PyResult<RegisterId> {
        let id = u32_field(op, field)?;
        if id != 0 && !(288..=1305).contains(&id) {
            return Err(invalid());
        }
        Ok(RegisterId(id))
    }
    // Only the characterization parser uses Python. It imports stdlib JSON, never an oracle.
    fn parse_operations(request: &str) -> Option<(Kind, Vec<Operation>)> {
        Python::initialize();
        Python::attach(|py| -> PyResult<_> {
            let root = py.import("json")?.call_method1("loads", (request,))?;
            let kind = match root.get_item("kind")?.extract::<String>()?.as_str() {
                "range" => Kind::Range,
                "register" => Kind::Register,
                "immediate" => Kind::Immediate,
                _ => return Err(invalid()),
            };
            let mut operations = Vec::new();
            for op in root.get_item("ops")?.cast::<PyList>()?.iter() {
                let name = op.get_item("op")?.extract::<String>()?;
                operations.push(match name.as_str() {
                    "snapshot" => Operation::Snapshot,
                    "reset" => Operation::Reset,
                    "save" => Operation::Save,
                    "restore" => Operation::Restore,
                    "self_assign" => Operation::SelfAssign,
                    "high" => Operation::High(u32_field(&op, "value")?),
                    "low" => Operation::Low(u32_field(&op, "value")?),
                    "bits" => Operation::Bits(u32_field(&op, "high")?, u32_field(&op, "low")?),
                    "new" => match kind {
                        Kind::Range => {
                            Operation::NewRange(u32_field(&op, "high")?, u32_field(&op, "low")?)
                        }
                        Kind::Register => Operation::NewRegister(
                            identifier(&op, "id")?,
                            op.get_item("name")?.extract()?,
                            identifier(&op, "parent")?,
                            u32_field(&op, "high")?,
                            u32_field(&op, "low")?,
                            op.get_item("mutable")?.cast::<PyBool>()?.extract()?,
                        ),
                        Kind::Immediate => Operation::NewImmediate(
                            unsigned(&op, "value")?,
                            u32_field(&op, "size")?,
                        ),
                    },
                    "cpu" if matches!(kind, Kind::Register) => {
                        let arch = u32_field(&op, "arch")?;
                        if !matches!(arch, 32 | 64) {
                            return Err(invalid());
                        }
                        Operation::Cpu(arch, identifier(&op, "id")?)
                    }
                    "float" if matches!(kind, Kind::Immediate) => Operation::Float(
                        unsigned(&op, "bits")?,
                        u32_field(&op, "size")?,
                        match u32_field(&op, "endian")? {
                            0 => Endianness::Little,
                            1 => Endianness::Big,
                            _ => return Err(invalid()),
                        },
                    ),
                    "set_value" if matches!(kind, Kind::Immediate) => {
                        Operation::SetValue(unsigned(&op, "value")?, u32_field(&op, "size")?)
                    }
                    "subtracted" if !matches!(kind, Kind::Range) => {
                        Operation::Subtracted(op.get_item("value")?.cast::<PyBool>()?.extract()?)
                    }
                    "vector_index" if !matches!(kind, Kind::Range) => {
                        let value = op.get_item("value")?;
                        if value.is_instance_of::<PyBool>() {
                            return Err(invalid());
                        }
                        Operation::VectorIndex(value.cast::<PyInt>()?.extract()?)
                    }
                    "shift" | "shift_immediate" | "shift_register" | "extend" | "extend_size"
                    | "vas"
                        if !matches!(kind, Kind::Range) =>
                    {
                        let value = if name == "shift_register" {
                            identifier(&op, "value")?.0
                        } else {
                            u32_field(&op, "value")?
                        };
                        if matches!(name.as_str(), "shift" | "extend" | "vas") && value > 15 {
                            return Err(invalid());
                        }
                        Operation::Property(name, value)
                    }
                    _ => return Err(invalid()),
                });
            }
            Ok((kind, operations))
        })
        .ok()
    }

    // Verification-only CPU resolver. The public RegisterSource trait adds no CPU/AST dependency.
    struct Bank {
        registers: Vec<Register>,
        architecture: u32,
    }
    impl Bank {
        fn new(architecture: u32) -> Result<Self, String> {
            let registers = if architecture == 64 {
                ferriton_aarch64_core::Aarch64Cpu::new()
                    .all_registers()
                    .into_iter()
                    .map(|v| {
                        Register::new(
                            RegisterId(v.id()),
                            v.name(),
                            RegisterId(v.parent_id()),
                            v.bit_size() - 1,
                            0,
                            v.is_mutable(),
                        )
                    })
                    .collect::<Result<_, _>>()?
            } else {
                ferriton_arm32_core::Arm32Cpu::new()
                    .all_registers()
                    .into_iter()
                    .map(|v| {
                        Register::new(
                            RegisterId(v.id()),
                            v.name(),
                            RegisterId(v.parent_id()),
                            v.bit_size() - 1,
                            0,
                            v.is_mutable(),
                        )
                    })
                    .collect::<Result<_, _>>()?
            };
            Ok(Self {
                registers,
                architecture,
            })
        }
    }
    impl RegisterSource for Bank {
        fn get_register(&self, id: RegisterId) -> Result<Register, String> {
            self.registers
                .iter()
                .find(|v| v.id == id)
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "{}Cpu::getRegister(): Invalid register for this architecture.",
                        if self.architecture == 64 {
                            "AArch64"
                        } else {
                            "Arm32"
                        }
                    )
                })
        }
    }

    /// Temporary verification API; native type methods above do not call Python.
    pub fn scenario(request: String) -> Result<String, String> {
        let Some((kind, operations)) = parse_operations(&request) else {
            return Ok("\"invalid request\"".into());
        };
        let (mut current, mut saved) = (State::new(kind), State::new(kind));
        let (mut a64, mut arm32) = (None, None);
        let mut rows = Vec::with_capacity(operations.len());
        for operation in operations {
            let result: Result<(), String> = (|| {
                match operation {
                    Operation::Snapshot | Operation::SelfAssign => {}
                    Operation::Reset => current = State::new(kind),
                    Operation::Save => saved = current.clone(),
                    Operation::Restore => current.clone_from(&saved),
                    Operation::High(n) => current.bits_mut().set_high(n)?,
                    Operation::Low(n) => current.bits_mut().set_low(n)?,
                    Operation::Bits(h, l) => current.bits_mut().set_bits(h, l)?,
                    Operation::NewRange(h, l) => current = State::Range(BitsVector::new(h, l)?),
                    Operation::NewRegister(id, name, parent, h, l, m) => {
                        current = State::Register(Register::new(id, name, parent, h, l, m)?)
                    }
                    Operation::NewImmediate(v, s) => {
                        current = State::Immediate(Immediate::new(v, s)?)
                    }
                    Operation::Float(bits, s, e) => {
                        current =
                            State::Immediate(Immediate::from_float(f64::from_bits(bits), s, e)?)
                    }
                    Operation::SetValue(v, s) => {
                        if let State::Immediate(value) = &mut current {
                            value.set_value(v, s)?;
                        }
                    }
                    Operation::Cpu(architecture, id) => {
                        let slot = if architecture == 64 {
                            &mut a64
                        } else {
                            &mut arm32
                        };
                        if slot.is_none() {
                            *slot = Some(Bank::new(architecture)?);
                        }
                        if let Some(bank) = slot {
                            current = State::Register(Register::from_cpu(bank, id)?);
                        }
                    }
                    Operation::Property(name, n) => {
                        if let Some(p) = current.properties_mut() {
                            match name.as_str() {
                                "shift" => p.set_shift_type(n)?,
                                "shift_immediate" => p.set_shift_immediate(n),
                                "shift_register" => p.set_shift_register(n),
                                "extend" => p.set_extend_type(n)?,
                                "extend_size" => p.set_extended_size(n)?,
                                "vas" => p.set_vas_type(n)?,
                                _ => {}
                            }
                        }
                    }
                    Operation::VectorIndex(n) => {
                        if let Some(p) = current.properties_mut() {
                            p.set_vector_index(n);
                        }
                    }
                    Operation::Subtracted(n) => {
                        if let Some(p) = current.properties_mut() {
                            p.set_subtracted(n);
                        }
                    }
                }
                Ok(())
            })();
            let mut row = json!({"state":current.snapshot(),"saved":saved.snapshot()});
            if let Err(error) = result {
                row["error"] = json!(error);
            }
            match (&current, &saved) {
                (State::Register(a), State::Register(b)) => {
                    row["equal"] = json!(a == b);
                    row["not_equal"] = json!(a != b);
                    row["less"] = json!(a.is_less_than(b));
                    row["reverse_less"] = json!(b.is_less_than(a));
                    row["overlap"] = json!(a.is_overlap_with(b));
                    row["reverse_overlap"] = json!(b.is_overlap_with(a));
                }
                (State::Immediate(a), State::Immediate(b)) => {
                    row["equal"] = json!(a == b);
                    row["not_equal"] = json!(a != b);
                    row["less"] = json!(a.is_less_than(b));
                    row["reverse_less"] = json!(b.is_less_than(a));
                }
                _ => {}
            }
            rows.push(row);
        }
        serde_json::to_string(&rows).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failing_range_setters_leave_native_state_and_wrapping_width() {
        let mut v = BitsVector::new(7, 0).unwrap();
        assert!(v.set_low(8).is_err());
        assert_eq!(v.get_vector_size(), 0);
        assert_eq!(v.get_max_value(), BigUint::from(0u32));
        assert!(v.set_bits(0, 511).is_err());
        assert_eq!(v.get_vector_size(), u32::MAX - 509);
        assert!(v.set_high(512).is_err());
        assert_eq!((v.get_high(), v.get_low()), (512, 511));
        assert_eq!(v.get_max_value(), BigUint::from(3u32));
    }
    #[test]
    fn identity_overlap_and_copies_are_independent() {
        let a = Register::new(
            RegisterId(288),
            "x\0??".into(),
            RegisterId(288),
            63,
            0,
            true,
        )
        .unwrap();
        let mut b = a.clone();
        b.bits.set_bits(15, 8).unwrap();
        b.name = "other".into();
        b.properties.set_vas_type(1).unwrap();
        assert_eq!(a, b);
        assert!(a.is_overlap_with(&b));
        assert!(!a.is_less_than(&b));
        assert_eq!(a.get_name(), "x\0??");
        assert_eq!(b.get_name(), "other.16B");
    }
    #[test]
    fn immediate_inference_mutation_and_native_float_rules() {
        let mut v = Immediate::new(256, 0).unwrap();
        assert_eq!((v.get_value(), v.get_size()), (256, 2));
        v.properties.set_shift_immediate(3);
        assert!(v.set_value(9, 3).is_err());
        assert_eq!(v.get_value(), 256);
        v.set_value(256, 1).unwrap();
        assert_eq!(v.get_value(), 0);
        assert_eq!(v.properties.get_shift_immediate(), 3);
        assert_eq!(Immediate::default().get_bit_size(), 1);
        assert_eq!(
            Immediate::from_float(1.0009, 2, Endianness::Little)
                .unwrap()
                .get_value(),
            0x3c00
        );
        assert_eq!(
            Immediate::from_float(1.0, 2, Endianness::Big)
                .unwrap()
                .get_value(),
            0x003c
        );
    }
    #[test]
    fn invalid_cpu_id_bypasses_the_metadata_resolver() {
        struct Source;
        impl RegisterSource for Source {
            fn get_register(&self, _: RegisterId) -> Result<Register, String> {
                Err("native lookup error".into())
            }
        }
        assert_eq!(
            Register::from_cpu(&Source, RegisterId::INVALID)
                .unwrap()
                .get_name(),
            "unknown"
        );
        assert_eq!(
            Register::from_cpu(&Source, RegisterId(288)).unwrap_err(),
            "native lookup error"
        );
    }
    #[test]
    #[cfg(feature = "verification")]
    fn complete_recorded_characterization_corpus_matches() {
        use serde_json::Value;
        for (index, line) in include_str!("../cases.jsonl").lines().enumerate() {
            let case: Value = serde_json::from_str(line).unwrap();
            let expected: Value = serde_json::from_str(case["ok"].as_str().unwrap()).unwrap();
            let actual: Value =
                serde_json::from_str(&scenario(case["args"][0].as_str().unwrap().into()).unwrap())
                    .unwrap();
            assert_eq!(actual, expected, "recorded case {index}");
        }
    }
}
