//! Runtime ARM metadata and raw patch instructions, without concrete accesses.

use super::{Architecture, ArmContext, CallbackContext, UNCONFIGURED};
use ferriton_architecture_values_core::{
    Endianness, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_ast_foundation_core::Instruction;

impl ArmContext {
    /// Return whether an ARM architecture has been selected.
    pub fn is_architecture_valid(&self) -> bool {
        self.state.is_some()
    }

    /// Return the selected CPU's byte order, or the native unconfigured error.
    pub fn endianness(&self) -> Result<Endianness, String> {
        self.state
            .as_ref()
            .ok_or("Architecture::getEndianness(): You must define an architecture.")?;
        Ok(Endianness::Little)
    }

    /// Return the general-register size in bytes, or zero before architecture selection.
    pub fn gpr_size(&self) -> u32 {
        self.state
            .as_ref()
            .map_or(0, |state| state.cpu.gpr_bit_size() / 8)
    }

    /// Return the native global register-ID bound, or zero for an unconfigured owner.
    pub fn register_count(&self) -> usize {
        self.state
            .as_ref()
            .map_or(0, |state| state.cpu.register_count())
    }

    /// Return owned canonical register metadata, sorted by ID, or the native guard error.
    pub fn all_registers(&self) -> Result<Vec<Register>, String> {
        let mut registers = self
            .state
            .as_ref()
            .ok_or(UNCONFIGURED)?
            .cpu
            .all_registers()?;
        registers.sort_by_key(Register::get_id);
        Ok(registers)
    }

    /// Return owned canonical parent metadata sorted by ID, excluding native vector aliases.
    pub fn parent_registers(&self) -> Result<Vec<Register>, String> {
        let mut registers = self
            .state
            .as_ref()
            .ok_or(UNCONFIGURED)?
            .cpu
            .parent_registers()?;
        registers.sort_by_key(Register::get_id);
        Ok(registers)
    }

    /// Resolve `id` canonically, then return its parent or the native lookup error.
    pub fn parent_register_by_id(&self, id: RegisterId) -> Result<Register, String> {
        let cpu = &self
            .state
            .as_ref()
            .ok_or("Architecture::getParentRegister(): You must define an architecture.")?
            .cpu;
        cpu.get_register(cpu.get_register(id)?.get_parent())
    }

    /// Resolve the parent ID stored in `register`, even when its own ID is foreign.
    pub fn parent_register(&self, register: &Register) -> Result<Register, String> {
        self.state
            .as_ref()
            .ok_or("Architecture::getParentRegister(): You must define an architecture.")?
            .cpu
            .get_register(register.get_parent())
    }

    /// Return whether `id` denotes one of the selected CPU's four condition flags.
    pub fn is_flag_id(&self, id: RegisterId) -> bool {
        self.state
            .as_ref()
            .and_then(|state| state.cpu.get_register(id).ok())
            .is_some_and(|reg| matches!(reg.get_name().as_str(), "c" | "n" | "v" | "z"))
    }

    /// Classify `register` by ID alone, ignoring its caller-supplied name and parent.
    pub fn is_flag(&self, register: &Register) -> bool {
        self.is_flag_id(register.get_id())
    }

    /// Return whether `id` denotes a native ordinary register rather than a flag.
    pub fn is_register_id(&self, id: RegisterId) -> bool {
        self.is_register_valid_id(id) && !self.is_flag_id(id)
    }

    /// Classify a register value by its ID, ignoring its other metadata.
    pub fn is_register(&self, register: &Register) -> bool {
        self.is_register_id(register.get_id())
    }

    /// Return whether `id` is a flag or ordinary register of the selected CPU.
    pub fn is_register_valid_id(&self, id: RegisterId) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| state.cpu.get_register(id).is_ok())
    }

    /// Check a register value's ID against the selected architecture.
    pub fn is_register_valid(&self, register: &Register) -> bool {
        self.is_register_valid_id(register.get_id())
    }

    /// Copy the current target's raw NOP, retaining default metadata and decoder state.
    pub fn nop_instruction(&self) -> Result<Instruction, String> {
        let code: &[u8] = match self.architecture() {
            Some(Architecture::Aarch64) => &[0x1f, 0x20, 0x03, 0xd5],
            Some(Architecture::Arm32) if self.is_thumb() => &[0x00, 0xbf],
            Some(Architecture::Arm32) => &[0x00, 0xf0, 0x20, 0xe3],
            None => {
                return Err(
                    "Architecture::getNopInstruction(): You must define an architecture.".into(),
                );
            }
        };
        Instruction::at(0, code)
    }
}

impl CallbackContext<'_> {
    /// Return whether the callback owner has selected an architecture.
    pub fn is_architecture_valid(&self) -> bool {
        self.owner.is_architecture_valid()
    }
    /// Return the callback owner's current architecture.
    pub fn architecture(&self) -> Option<Architecture> {
        self.owner.architecture()
    }
    /// Return the callback owner's byte order or the native guard error.
    pub fn endianness(&self) -> Result<Endianness, String> {
        self.owner.endianness()
    }
    /// Return the callback owner's general-register width, zero when unconfigured.
    pub fn gpr_bit_size(&self) -> Result<u32, String> {
        self.owner.gpr_bit_size()
    }
    /// Return the callback owner's general-register size in bytes.
    pub fn gpr_size(&self) -> u32 {
        self.owner.gpr_size()
    }
    /// Return the global register-ID bound for the callback owner's architecture.
    pub fn register_count(&self) -> usize {
        self.owner.register_count()
    }
    /// Return an owned ID-sorted inventory without retaining a CPU borrow.
    pub fn all_registers(&self) -> Result<Vec<Register>, String> {
        self.owner.all_registers()
    }
    /// Return owned canonical parents without retaining a CPU borrow.
    pub fn parent_registers(&self) -> Result<Vec<Register>, String> {
        self.owner.parent_registers()
    }
    /// Resolve canonical metadata for `id` without reading physical state.
    pub fn register_by_id(&self, id: RegisterId) -> Result<Register, String> {
        self.owner.register_by_id(id)
    }
    /// Resolve `id` and its canonical parent against the current callback owner.
    pub fn parent_register_by_id(&self, id: RegisterId) -> Result<Register, String> {
        self.owner.parent_register_by_id(id)
    }
    /// Resolve the supplied register's parent ID against the callback owner.
    pub fn parent_register(&self, reg: &Register) -> Result<Register, String> {
        self.owner.parent_register(reg)
    }
    /// Classify an ID as a native condition flag.
    pub fn is_flag_id(&self, id: RegisterId) -> bool {
        self.owner.is_flag_id(id)
    }
    /// Classify a value as a condition flag by ID alone.
    pub fn is_flag(&self, reg: &Register) -> bool {
        self.owner.is_flag(reg)
    }
    /// Classify an ID as an ordinary register.
    pub fn is_register_id(&self, id: RegisterId) -> bool {
        self.owner.is_register_id(id)
    }
    /// Classify a value as an ordinary register by ID alone.
    pub fn is_register(&self, reg: &Register) -> bool {
        self.owner.is_register(reg)
    }
    /// Check an ID against the callback owner's native register set.
    pub fn is_register_valid_id(&self, id: RegisterId) -> bool {
        self.owner.is_register_valid_id(id)
    }
    /// Check a value by ID alone against the current architecture.
    pub fn is_register_valid(&self, reg: &Register) -> bool {
        self.owner.is_register_valid(reg)
    }
    /// Copy the callback owner's raw architecture/Thumb NOP.
    pub fn nop_instruction(&self) -> Result<Instruction, String> {
        self.owner.nop_instruction()
    }
}
