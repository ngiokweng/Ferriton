//! Common typed concrete CPU facade over the verified ARM32/AArch64 targets.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::{Aarch64Cpu, Register as A64Register};
use ferriton_architecture_values_core::{Register, RegisterId, RegisterSource};
use ferriton_arm32_core::{Arm32Cpu, Register as Arm32Register};
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

enum Cpu {
    Aarch64(Aarch64Cpu),
    Arm32(Arm32Cpu),
}

/// Architecture-neutral concrete CPU state. Register handles remain architecture-specific
/// inside the existing CPU targets; this facade uses shared RegisterId values at its boundary.
pub struct ConcreteCpu {
    inner: Cpu,
}

/// Typed instruction metadata returned by the shared concrete decoder facade.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct DecodedInstruction {
    pub address: String,
    pub next: String,
    pub code: String,
    pub size: usize,
    pub disassembly: String,
    #[serde(rename = "type")]
    pub instruction_type: u32,
    pub condition: u32,
    #[serde(default)]
    pub writeback: bool,
    #[serde(default)]
    pub update_flags: bool,
    #[serde(default)]
    pub branch: bool,
    #[serde(default)]
    pub control_flow: bool,
    #[serde(default)]
    pub thumb: bool,
    pub operands: Vec<DecodedOperand>,
}

/// Architecture-specific decoded operand, with native ARM properties retained.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum DecodedOperand {
    Register { reg: DecodedRegister },
    Immediate { imm: DecodedImmediate },
    Memory { mem: Box<DecodedMemory> },
    Other { barrier: bool },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct DecodedRegister {
    pub id: u32,
    pub name: String,
    pub parent: u32,
    pub bits: u32,
    pub size: u32,
    pub high: u32,
    pub low: u32,
    pub mutable: bool,
    pub shift: u32,
    pub shift_value: u32,
    pub shift_register: u32,
    pub extend: u32,
    pub extend_size: u32,
    pub vas: u32,
    #[serde(default = "default_vector_index")]
    pub vector_index: i32,
    #[serde(default)]
    pub subtracted: bool,
}

fn default_vector_index() -> i32 {
    -1
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct DecodedImmediate {
    pub value: String,
    pub size: usize,
    pub bits: u32,
    pub shift: u32,
    pub shift_value: u32,
    pub shift_register: u32,
    #[serde(default)]
    pub subtracted: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct DecodedMemory {
    pub address: String,
    #[serde(default)]
    pub pc_relative: Option<String>,
    pub bits: u32,
    pub size: usize,
    pub base: DecodedRegister,
    pub index: DecodedRegister,
    pub segment: DecodedRegister,
    pub disp: DecodedImmediate,
    pub scale: DecodedImmediate,
}

impl ConcreteCpu {
    pub fn new(architecture: u32) -> Result<Self, String> {
        Ok(Self {
            inner: Cpu::new(architecture)?,
        })
    }
    pub fn info(&self) -> Value {
        self.inner.info()
    }
    pub fn register(&self, id: RegisterId) -> Result<Register, String> {
        self.inner.register(id.0)
    }
    pub fn register_id(&self, name: &str) -> Result<RegisterId, String> {
        self.inner.name_id(name).map(RegisterId)
    }
    pub fn is_thumb(&self) -> bool {
        self.inner.thumb()
    }
    pub fn set_thumb(&mut self, value: bool) {
        self.inner.set_thumb(value);
    }
    pub fn read_register(&mut self, id: RegisterId) -> Result<BigUint, String> {
        self.inner.read(id.0)
    }
    pub fn write_register(&mut self, id: RegisterId, value: &BigUint) -> Result<(), String> {
        self.inner.write(id.0, value)
    }
    pub fn read_memory(&mut self, address: u64, size: usize) -> Result<Vec<u8>, String> {
        self.inner.memory_read(address, size)
    }
    pub fn write_memory(&mut self, address: u64, bytes: &[u8]) {
        self.inner.memory_write(address, bytes);
    }
    pub fn read_memory_value(&mut self, address: u64, size: usize) -> Result<BigUint, String> {
        self.inner.memory_value(address, size)
    }
    pub fn write_memory_value(
        &mut self,
        address: u64,
        size: usize,
        value: &BigUint,
    ) -> Result<(), String> {
        self.inner.memory_value_write(address, size, value)
    }
    pub fn is_memory_defined(&self, address: u64, size: usize) -> bool {
        self.inner.memory_defined(address, size)
    }
    pub fn clear_memory(&mut self, address: u64, size: usize) {
        self.inner.memory_clear(address, size);
    }
    pub fn set_exclusive(&mut self, address: u64, size: usize, tagged: bool) -> Result<(), String> {
        self.inner.exclusive(address, size, tagged)
    }
    pub fn is_exclusive(&self, address: u64, size: usize) -> Result<bool, String> {
        self.inner.is_exclusive(address, size)
    }
    pub fn clear(&mut self) {
        self.inner.clear();
    }
    pub fn decode(&mut self, code: &[u8], address: u64) -> Result<DecodedInstruction, String> {
        self.inner.decode(code, address)
    }
}

impl Cpu {
    fn new(arch: u32) -> Result<Self, String> {
        match arch {
            64 => Ok(Self::Aarch64(Aarch64Cpu::new())),
            32 => Ok(Self::Arm32(Arm32Cpu::new())),
            _ => Err("invalid request".into()),
        }
    }
    fn error(error: String) -> String {
        if let Some(message) = error.strip_prefix("MemoryAccess:MemoryAccess::") {
            return format!("MemoryAccess::{message}");
        }
        for wrapper in ["Register:", "Cpu:", "Disassembly:"] {
            if let Some(message) = error.strip_prefix(wrapper) {
                return message.to_string();
            }
        }
        if let Some(message) = error.strip_prefix("TypeError: ")
            && (message.starts_with("AArch64Cpu::disassembly()")
                || message.starts_with("Arm32Cpu::disassembly()"))
        {
            return message.to_string();
        }
        if let Some(message) = error.strip_prefix("RuntimeError: ArmOperandProperties::") {
            return format!("ArmOperandProperties::{message}");
        }
        error
    }
    fn register(&self, id: u32) -> Result<Register, String> {
        Register::from_cpu(self, RegisterId(id)).map_err(Self::error)
    }
    fn name_id(&self, name: &str) -> Result<u32, String> {
        match self {
            Self::Aarch64(cpu) => cpu.register(name).map(|r| r.id()).map_err(Self::error),
            Self::Arm32(cpu) => cpu.register(name).map(|r| r.id()).map_err(Self::error),
        }
    }
    fn all_ids(&self) -> Vec<u32> {
        match self {
            Self::Aarch64(cpu) => cpu.all_registers().into_iter().map(|r| r.id()).collect(),
            Self::Arm32(cpu) => cpu.all_registers().into_iter().map(|r| r.id()).collect(),
        }
    }
    fn parent_ids(&self) -> Vec<u32> {
        match self {
            Self::Aarch64(cpu) => cpu.parent_registers().into_iter().map(|r| r.id()).collect(),
            Self::Arm32(cpu) => cpu.parent_registers().into_iter().map(|r| r.id()).collect(),
        }
    }
    fn info(&self) -> Value {
        let arch = if matches!(self, Self::Aarch64(_)) {
            64
        } else {
            32
        };
        json!({"arch":arch,"thumb":self.thumb(),"registers":self.all_ids(),"parents":self.parent_ids(),
               "pc":self.name_id("pc").unwrap_or(0), "sp":self.name_id("sp").unwrap_or(0)})
    }
    fn thumb(&self) -> bool {
        match self {
            Self::Aarch64(cpu) => cpu.is_thumb(),
            Self::Arm32(cpu) => cpu.is_thumb(),
        }
    }
    fn set_thumb(&mut self, value: bool) {
        if let Self::Arm32(cpu) = self {
            cpu.set_thumb(value);
        }
    }
    fn read(&mut self, id: u32) -> Result<BigUint, String> {
        let result = match self {
            Self::Aarch64(cpu) => {
                let r = find_a64(cpu, id)?;
                cpu.get_concrete_register_value(r)
            }
            Self::Arm32(cpu) => {
                let r = find_arm32(cpu, id)?;
                cpu.get_concrete_register_value(r)
            }
        };
        Ok(result)
    }
    fn write(&mut self, id: u32, value: &BigUint) -> Result<(), String> {
        match self {
            Self::Aarch64(cpu) => cpu.set_concrete_register_value(find_a64(cpu, id)?, value),
            Self::Arm32(cpu) => cpu.set_concrete_register_value(find_arm32(cpu, id)?, value),
        }
        .map_err(Self::error)
    }
    fn memory_read(&mut self, address: u64, size: usize) -> Result<Vec<u8>, String> {
        let bytes = match self {
            Self::Aarch64(cpu) => cpu.get_concrete_memory_area_value(address, size),
            Self::Arm32(cpu) => cpu.get_concrete_memory_area_value(address, size),
        };
        Ok(bytes)
    }
    fn memory_write(&mut self, address: u64, bytes: &[u8]) {
        match self {
            Self::Aarch64(cpu) => cpu.set_concrete_memory_area_value(address, bytes),
            Self::Arm32(cpu) => cpu.set_concrete_memory_area_value(address, bytes),
        }
    }
    fn memory_value(&mut self, address: u64, size: usize) -> Result<BigUint, String> {
        let value = match self {
            Self::Aarch64(cpu) => cpu.get_concrete_memory_value(address, size),
            Self::Arm32(cpu) => cpu.get_concrete_memory_value(address, size),
        }
        .map_err(Self::error)?;
        Ok(value)
    }
    fn memory_value_write(
        &mut self,
        address: u64,
        size: usize,
        value: &BigUint,
    ) -> Result<(), String> {
        match self {
            Self::Aarch64(cpu) => cpu.set_concrete_memory_value(address, size, value),
            Self::Arm32(cpu) => cpu.set_concrete_memory_value(address, size, value),
        }
        .map_err(Self::error)
    }
    fn memory_defined(&self, address: u64, size: usize) -> bool {
        match self {
            Self::Aarch64(cpu) => cpu.is_concrete_memory_value_defined(address, size),
            Self::Arm32(cpu) => cpu.is_concrete_memory_value_defined(address, size),
        }
    }
    fn memory_clear(&mut self, address: u64, size: usize) {
        match self {
            Self::Aarch64(cpu) => cpu.clear_concrete_memory_value(address, size),
            Self::Arm32(cpu) => cpu.clear_concrete_memory_value(address, size),
        }
    }
    fn exclusive(&mut self, address: u64, size: usize, tagged: bool) -> Result<(), String> {
        validate_memory_access_size(size)?;
        match self {
            Self::Aarch64(cpu) => cpu.set_memory_exclusive_tag(address, size, tagged),
            Self::Arm32(cpu) => cpu.set_memory_exclusive_tag(address, size, tagged),
        }
        Ok(())
    }
    fn is_exclusive(&self, address: u64, size: usize) -> Result<bool, String> {
        validate_memory_access_size(size)?;
        Ok(match self {
            Self::Aarch64(cpu) => cpu.is_memory_exclusive(address, size),
            Self::Arm32(cpu) => cpu.is_memory_exclusive(address, size),
        })
    }
    fn clear(&mut self) {
        match self {
            Self::Aarch64(cpu) => cpu.clear(),
            Self::Arm32(cpu) => cpu.clear(),
        }
    }
    fn decode(&mut self, code: &[u8], address: u64) -> Result<DecodedInstruction, String> {
        let mut value = match self {
            Self::Aarch64(cpu) => cpu.disassemble_with_properties(code, Some(address)),
            Self::Arm32(cpu) => cpu.disassemble_with_properties(code, Some(address)),
        }
        .map_err(Self::error)?;
        if matches!(self, Self::Aarch64(_)) {
            value["thumb"] = json!(false);
        }
        let mut decoded: DecodedInstruction =
            serde_json::from_value(value).map_err(|e| e.to_string())?;
        for operand in &mut decoded.operands {
            if let DecodedOperand::Memory { mem } = operand
                && mem.pc_relative.is_none()
            {
                mem.pc_relative = Some("0x0".into());
            }
        }
        Ok(decoded)
    }
}

fn validate_memory_access_size(size: usize) -> Result<(), String> {
    match size {
        0 => Err("MemoryAccess::MemoryAccess(): size cannot be zero.".into()),
        1 | 2 | 4 | 8 | 10 | 16 | 32 | 64 => Ok(()),
        _ => Err("MemoryAccess::MemoryAccess(): size must be aligned.".into()),
    }
}

impl RegisterSource for Cpu {
    fn get_register(&self, id: RegisterId) -> Result<Register, String> {
        match self {
            Self::Aarch64(cpu) => cpu.get_register(id),
            Self::Arm32(cpu) => cpu.get_register(id),
        }
    }
}

fn find_a64(cpu: &Aarch64Cpu, id: u32) -> Result<A64Register, String> {
    cpu.all_registers()
        .into_iter()
        .find(|r| r.id() == id)
        .ok_or_else(|| "AArch64Cpu::getRegister(): Invalid register for this architecture.".into())
}
fn find_arm32(cpu: &Arm32Cpu, id: u32) -> Result<Arm32Register, String> {
    cpu.all_registers()
        .into_iter()
        .find(|r| r.id() == id)
        .ok_or_else(|| "Arm32Cpu::getRegister(): Invalid register for this architecture.".into())
}

// serde_json does not know the private shared Register representation; this adapter is the typed snapshot boundary.
