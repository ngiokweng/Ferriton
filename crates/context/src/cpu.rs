use super::Architecture;
use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    InstructionUpdate, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_core::MemoryAccess;
use num_bigint::BigUint;

pub(super) enum Cpu {
    Arm32(Arm32Cpu),
    Aarch64(Aarch64Cpu),
}

macro_rules! with_cpu {
    ($cpu:expr, |$variant:ident| $body:expr) => {
        match $cpu {
            Cpu::Arm32($variant) => $body,
            Cpu::Aarch64($variant) => $body,
        }
    };
}

fn native_error(error: String) -> String {
    match error.split_once(':') {
        Some(("Cpu" | "Register", message)) => message.into(),
        _ => error,
    }
}

impl Cpu {
    pub(super) fn all_registers(&self) -> Result<Vec<Register>, String> {
        with_cpu!(self, |cpu| cpu
            .all_registers()
            .into_iter()
            .map(|register| self.get_register(RegisterId(register.id())))
            .collect())
    }

    pub(super) fn parent_registers(&self) -> Result<Vec<Register>, String> {
        with_cpu!(self, |cpu| cpu
            .parent_registers()
            .into_iter()
            .map(|register| self.get_register(RegisterId(register.id())))
            .collect())
    }

    pub(super) fn assign_concrete_state(&mut self, source: &Self) -> Result<(), String> {
        match (self, source) {
            (Self::Arm32(destination), Self::Arm32(source)) => {
                destination.assign_concrete_state(source)
            }
            (Self::Aarch64(destination), Self::Aarch64(source)) => {
                destination.assign_concrete_state(source)
            }
            _ => return Err("Context::setConcreteState(): Not the same architecture.".into()),
        }
        Ok(())
    }

    pub(super) fn concrete_memory(&self) -> &std::collections::BTreeMap<u64, u8> {
        with_cpu!(self, |cpu| cpu.concrete_memory())
    }

    pub(super) fn concrete_snapshot(&self) -> Self {
        match self {
            Self::Arm32(cpu) => Self::Arm32(cpu.concrete_snapshot()),
            Self::Aarch64(cpu) => Self::Aarch64(cpu.concrete_snapshot()),
        }
    }

    pub(super) fn disassemble_updates(
        &mut self,
        code: &[u8],
        address: u64,
        selected_thumb: bool,
        emit: impl FnMut(InstructionUpdate) -> Result<(), String>,
    ) -> Result<(), String> {
        match self {
            Self::Arm32(cpu) => cpu.disassemble_updates(code, address, selected_thumb, emit),
            Self::Aarch64(cpu) => cpu.disassemble_updates(code, address, emit),
        }
    }

    pub(super) fn new(arch: Architecture) -> Self {
        match arch {
            Architecture::Arm32 => Self::Arm32(Arm32Cpu::new()),
            Architecture::Aarch64 => Self::Aarch64(Aarch64Cpu::new()),
        }
    }

    pub(super) fn architecture(&self) -> Architecture {
        match self {
            Self::Arm32(_) => Architecture::Arm32,
            Self::Aarch64(_) => Architecture::Aarch64,
        }
    }

    pub(super) fn clear(&mut self) {
        with_cpu!(self, |cpu| cpu.clear());
    }

    pub(super) fn is_thumb(&self) -> bool {
        with_cpu!(self, |cpu| cpu.is_thumb())
    }

    pub(super) fn set_thumb(&mut self, thumb: bool) {
        if let Self::Arm32(cpu) = self {
            cpu.set_thumb(thumb);
        }
    }

    pub(super) fn register(&self, name: &str) -> Result<Register, String> {
        let id =
            with_cpu!(self, |cpu| cpu.register(name).map(|reg| reg.id())).map_err(native_error)?;
        self.get_register(RegisterId(id))
    }

    pub(super) fn validate_register_write(&self, bits: u32, value: &BigUint) -> Result<(), String> {
        match self {
            Self::Arm32(_) => Arm32Cpu::validate_concrete_register_write(bits, value),
            Self::Aarch64(_) => Aarch64Cpu::validate_concrete_register_write(bits, value),
        }
        .map_err(native_error)
    }

    pub(super) fn validate_memory_write(
        &self,
        memory: &MemoryAccess,
        value: &BigUint,
    ) -> Result<(), String> {
        let (size, bits) = (memory.size() as usize, memory.bit_size());
        match self {
            Self::Arm32(_) => Arm32Cpu::validate_concrete_memory_operand(size, bits, value),
            Self::Aarch64(_) => Aarch64Cpu::validate_concrete_memory_operand(size, bits, value),
        }
        .map_err(native_error)
    }

    pub(super) fn read_memory(&self, memory: &MemoryAccess) -> Result<BigUint, String> {
        let size = memory.size() as usize;
        let address = memory.address();
        match size {
            0 | 65.. => Err(match self {
                Self::Arm32(_) => "Arm32Cpu::getConcreteMemoryValue(): Invalid size memory.",
                Self::Aarch64(_) => "AArch64Cpu::getConcreteMemoryValue(): Invalid size memory.",
            }
            .into()),
            1 | 2 | 4 | 8 | 10 | 16 | 32 | 64 => self.read_concrete_memory_value(address, size),
            // A caller can set a nonstandard width on an existing MemoryAccess.
            _ => Ok(BigUint::from_bytes_le(
                &self.read_concrete_memory_area(address, size),
            )),
        }
    }

    pub(super) fn write_memory(
        &mut self,
        memory: &MemoryAccess,
        value: &BigUint,
    ) -> Result<(), String> {
        self.write_concrete_memory_operand(
            memory.address(),
            memory.size() as usize,
            memory.bit_size(),
            value,
        )
    }

    /// Return whether any byte of `memory` carries the native exclusive tag.
    pub(super) fn is_memory_exclusive(&self, memory: &MemoryAccess) -> bool {
        with_cpu!(self, |cpu| cpu
            .is_memory_exclusive(memory.address(), memory.size() as usize))
    }

    /// Set or clear the existing CPU's byte tags over `memory`, including wrapping ranges.
    pub(super) fn set_memory_exclusive_tag(&mut self, memory: &MemoryAccess, tagged: bool) {
        with_cpu!(self, |cpu| cpu.set_memory_exclusive_tag(
            memory.address(),
            memory.size() as usize,
            tagged
        ));
    }
}

impl RegisterSource for Cpu {
    fn register_fragments(&self, id: RegisterId) -> Vec<(RegisterId, u32)> {
        with_cpu!(self, |cpu| cpu.register_fragments(id))
    }
    fn get_register(&self, id: RegisterId) -> Result<Register, String> {
        with_cpu!(self, |cpu| cpu.get_register(id))
    }
}

impl RegisterState for Cpu {
    fn composite_register_value(&self, id: RegisterId) -> Option<BigUint> {
        with_cpu!(self, |cpu| cpu.composite_register_value(id))
    }
    fn register_count(&self) -> usize {
        with_cpu!(self, |cpu| cpu.register_count())
    }

    fn read_concrete_register_value(&mut self, id: RegisterId) -> Result<BigUint, String> {
        with_cpu!(self, |cpu| cpu.read_concrete_register_value(id)).map_err(native_error)
    }

    fn write_concrete_register_value(
        &mut self,
        id: RegisterId,
        value: &BigUint,
    ) -> Result<(), String> {
        with_cpu!(self, |cpu| cpu.write_concrete_register_value(id, value)).map_err(native_error)
    }
}

impl MemoryState for Cpu {
    fn gpr_bit_size(&self) -> u32 {
        with_cpu!(self, |cpu| cpu.gpr_bit_size())
    }

    fn read_concrete_memory_value(&self, address: u64, size: usize) -> Result<BigUint, String> {
        with_cpu!(self, |cpu| cpu.read_concrete_memory_value(address, size))
    }

    fn write_concrete_memory_value(
        &mut self,
        address: u64,
        size: usize,
        value: &BigUint,
    ) -> Result<(), String> {
        with_cpu!(self, |cpu| cpu
            .write_concrete_memory_value(address, size, value))
        .map_err(native_error)
    }

    fn write_concrete_memory_operand(
        &mut self,
        address: u64,
        size: usize,
        bits: u32,
        value: &BigUint,
    ) -> Result<(), String> {
        with_cpu!(self, |cpu| cpu
            .write_concrete_memory_operand(address, size, bits, value))
        .map_err(native_error)
    }

    fn read_concrete_memory_area(&self, address: u64, size: usize) -> Vec<u8> {
        with_cpu!(self, |cpu| cpu.read_concrete_memory_area(address, size))
    }

    fn write_concrete_memory_area(&mut self, address: u64, bytes: &[u8]) {
        with_cpu!(self, |cpu| cpu.write_concrete_memory_area(address, bytes));
    }

    fn is_concrete_memory_defined(&self, address: u64, size: usize) -> bool {
        with_cpu!(self, |cpu| cpu.is_concrete_memory_defined(address, size))
    }

    fn clear_concrete_memory(&mut self, address: u64, size: usize) {
        with_cpu!(self, |cpu| cpu.clear_concrete_memory(address, size));
    }
}
