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
#[cfg(feature = "verification")]
fn number(value: &Value, key: &str) -> Result<u64, String> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("TypeError:{key} must be an integer"))
}
#[cfg(feature = "verification")]
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("TypeError:{key} must be a string"))
}
#[cfg(feature = "verification")]
fn big(value: &Value) -> Result<BigUint, String> {
    BigUint::parse_bytes(
        text(value, "value")?
            .strip_prefix("0x")
            .unwrap_or_default()
            .as_bytes(),
        16,
    )
    .ok_or_else(|| "ValueError: invalid integer".into())
}
#[cfg(feature = "verification")]
fn bytes(value: &Value, key: &str) -> Result<Vec<u8>, String> {
    hex::decode(text(value, key)?).map_err(|_| format!("ValueError: invalid {key}"))
}

#[cfg(feature = "verification")]
fn execute(cpu: &mut Cpu, op: &Value) -> Result<Value, String> {
    let action = text(op, "op")?;
    match action {
        "info" => Ok(cpu.info()),
        "id" => Ok(json!(cpu.name_id(text(op, "name")?).map_err(Cpu::error)?)),
        "reg" => Ok(snapshot(&cpu.register(number(op, "id")? as u32)?)),
        "read" => Ok(json!(format!(
            "0x{:x}",
            cpu.read(number(op, "id")? as u32)?
        ))),
        "write" => {
            cpu.write(number(op, "id")? as u32, &big(op)?)?;
            Ok(Value::Null)
        }
        "thumb" => {
            let v = op
                .get("value")
                .and_then(Value::as_bool)
                .ok_or("TypeError:value must be bool")?;
            cpu.set_thumb(v);
            Ok(json!(cpu.thumb()))
        }
        "mem_read" => Ok(json!(hex::encode(
            cpu.memory_read(number(op, "address")?, number(op, "size")? as usize)?
        ))),
        "mem_write" => {
            cpu.memory_write(number(op, "address")?, &bytes(op, "data")?);
            Ok(Value::Null)
        }
        "mem_value" => Ok(json!(format!(
            "0x{:x}",
            cpu.memory_value(number(op, "address")?, number(op, "size")? as usize)?
        ))),
        "mem_value_write" => {
            cpu.memory_value_write(
                number(op, "address")?,
                number(op, "size")? as usize,
                &big(op)?,
            )?;
            Ok(Value::Null)
        }
        "mem_defined" => Ok(json!(
            cpu.memory_defined(number(op, "address")?, number(op, "size")? as usize)
        )),
        "mem_clear" => {
            cpu.memory_clear(number(op, "address")?, number(op, "size")? as usize);
            Ok(Value::Null)
        }
        "exclusive" => {
            cpu.exclusive(
                number(op, "address")?,
                number(op, "size")? as usize,
                op.get("tag").and_then(Value::as_bool).unwrap_or(true),
            )?;
            Ok(Value::Null)
        }
        "is_exclusive" => Ok(json!(
            cpu.is_exclusive(number(op, "address")?, number(op, "size")? as usize)?
        )),
        "clear" => {
            cpu.clear();
            Ok(Value::Null)
        }
        "decode" => Ok(serde_json::to_value(
            cpu.decode(&bytes(op, "code")?, number(op, "address")?)?,
        )
        .map_err(|e| e.to_string())?),
        _ => Ok(json!("unknown operation")),
    }
}

#[cfg(feature = "verification")]
fn snapshot(register: &Register) -> Value {
    let p = register.properties();
    json!({"id":register.get_id().0,"name":register.get_name(),"parent":register.get_parent().0,
        "bits":register.get_bit_size(),"size":register.get_size(),"high":register.get_high(),"low":register.get_low(),
        "mutable":register.is_mutable(),"shift":p.get_shift_type(),"shift_value":p.get_shift_immediate(),
        "shift_register":p.get_shift_register(),"extend":p.get_extend_type(),"extend_size":p.get_extend_size(),
        "vas":p.get_vas_type(),"vector_index":p.get_vector_index(),"subtracted":p.is_subtracted()})
}

// serde_json does not know the private shared Register representation; this adapter is the typed snapshot boundary.
#[cfg(feature = "verification")]
fn execute_typed(cpu: &mut Cpu, op: &Value) -> Result<Value, String> {
    if text(op, "op")? == "reg" {
        return Ok(snapshot(&cpu.register(number(op, "id")? as u32)?));
    }
    execute(cpu, op)
}

/// Characterization and verification transport; production uses the same public facade from Rust.
#[cfg(feature = "verification")]
pub fn scenario(request: String) -> Result<String, String> {
    let Ok(input) = serde_json::from_str::<Value>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let Some(arch) = input
        .get("arch")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
    else {
        return Ok("\"invalid request\"".into());
    };
    let Some(ops) = input.get("ops").and_then(Value::as_array) else {
        return Ok("\"invalid request\"".into());
    };
    let Ok(mut cpu) = Cpu::new(arch) else {
        return Ok("\"invalid request\"".into());
    };
    let mut output = Vec::with_capacity(ops.len());
    for op in ops {
        output.push(match execute_typed(&mut cpu, op) {
            Ok(value) => value,
            Err(error) => json!({"error": Cpu::error(error)}),
        });
    }
    serde_json::to_string(&output).map_err(|e| e.to_string())
}

#[cfg(test)]
#[cfg(feature = "verification")]
mod tests {
    use super::*;
    #[test]
    fn typed_register_and_memory_boundary() {
        let mut cpu = Cpu::new(64).unwrap();
        assert_eq!(
            execute_typed(&mut cpu, &json!({"op":"reg","id":288})).unwrap()["bits"],
            64
        );
        execute_typed(
            &mut cpu,
            &json!({"op":"mem_write","address":u64::MAX,"data":"aabb"}),
        )
        .unwrap();
        assert_eq!(
            execute_typed(
                &mut cpu,
                &json!({"op":"mem_read","address":u64::MAX,"size":2})
            )
            .unwrap(),
            "aabb"
        );
        assert!(execute_typed(&mut cpu, &json!({"op":"mem_value","address":0,"size":3})).is_err());
    }
    #[test]
    fn retained_cpu_state_and_mode_are_separate_from_metadata() {
        let mut cpu = Cpu::new(32).unwrap();
        execute_typed(&mut cpu, &json!({"op":"thumb","value":true})).unwrap();
        execute_typed(&mut cpu, &json!({"op":"write","id":1285,"value":"0x1001"})).unwrap();
        assert_eq!(
            execute_typed(&mut cpu, &json!({"op":"read","id":1285})).unwrap(),
            "0x1001"
        );
        assert_eq!(
            execute_typed(&mut cpu, &json!({"op":"info"})).unwrap()["thumb"],
            true
        );
    }
}
