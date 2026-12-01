//! Runtime ARM metadata and raw patch instructions, without concrete accesses.

use super::{Architecture, ArmContext, CallbackContext, UNCONFIGURED};
use ferriton_architecture_values_core::{
    Endianness, MemoryState, Register, RegisterId, RegisterSource, RegisterState,
};
use ferriton_ast_foundation_core::Instruction;

impl ArmContext {
    /// Preserve canonical symbolic vector owners when a concrete SVCR write changes their width.
    pub(super) fn write_register_state(
        &mut self,
        register: &Register,
        value: &num_bigint::BigUint,
    ) -> Result<(), String> {
        let changes_mode = self.architecture() == Some(Architecture::Aarch64)
            && register.get_id().0 == ferriton_aarch64_core::SVCR_REGISTER_ID
            && self.state.is_some();
        let mut saved = Vec::new();
        let mut taints = Vec::new();
        if changes_mode {
            let old = self
                .cpu_mut()?
                .read_concrete_register_value(register.get_id())?;
            if (&old & num_bigint::BigUint::from(1u32)) != (value & num_bigint::BigUint::from(1u32))
            {
                for (id, expression) in self.symbolic_registers()? {
                    if (360..392).contains(&id.0) || (1500..1549).contains(&id.0) {
                        let register = self.register_by_id(id)?;
                        let tainted = self.is_register_tainted(&register)?;
                        saved.push((register, expression.root()?, tainted));
                    }
                }
                for (register, _, _) in &saved {
                    self.concretize_register(register)?;
                }
                taints = self.take_scalable_taint(false)?;
            }
        }
        self.cpu_mut()?
            .write_concrete_register_value(register.get_id(), value)?;
        for (old, root, tainted) in saved {
            let register = self.register_by_id(old.get_id())?;
            let parent = self.parent_register(&register)?;
            let width = parent.get_bit_size();
            let root = if root.bitvector_size() > width {
                super::AstContext::extract(&self.ast, width - 1, 0, &root)?
            } else {
                super::AstContext::zx(&self.ast, width - root.bitvector_size(), &root)?
            };
            let expression = self.new_expression_with_callbacks(
                Some(&root),
                1,
                "Resize streaming vector state".into(),
            )?;
            expression.set_tainted(tainted);
            self.assign_register_expression(&expression, &parent)?;
            self.set_register_taint(&parent, tainted)?;
        }
        self.restore_scalable_taint(taints)?;
        Ok(())
    }

    fn take_scalable_taint(&mut self, rows: bool) -> Result<Vec<(RegisterId, bool)>, String> {
        let ids = (1500..1549).chain(if rows { 1600..1856 } else { 1600..1600 });
        let mut taints = Vec::new();
        for id in ids {
            if let Ok(register) = self.register_by_id(RegisterId(id)) {
                taints.push((RegisterId(id), self.is_register_tainted(&register)?));
                self.set_register_taint(&register, false)?;
            }
        }
        Ok(taints)
    }

    fn restore_scalable_taint(&mut self, taints: Vec<(RegisterId, bool)>) -> Result<(), String> {
        for (id, tainted) in taints {
            if let Ok(register) = self.register_by_id(id) {
                self.set_register_taint(&register, tainted)?;
            }
        }
        Ok(())
    }

    /// Return the configured non-streaming SVE vector length in bits.
    pub fn sve_vector_length(&self) -> Result<u32, String> {
        match self.cpu()? {
            super::cpu::Cpu::Aarch64(cpu) => Ok(cpu.sve_vector_length()),
            _ => Err("SVE requires the AArch64 architecture.".into()),
        }
    }

    /// Set VL to a multiple of 128 bits, retaining low concrete and symbolic vector bits.
    pub fn set_sve_vector_length(&mut self, bits: u32) -> Result<(), String> {
        self.configure_vector_length(bits, false)
    }

    /// Return the configured SME streaming vector length in bits.
    pub fn sme_vector_length(&self) -> Result<u32, String> {
        match self.cpu()? {
            super::cpu::Cpu::Aarch64(cpu) => Ok(cpu.sme_vector_length()),
            _ => Err("SME requires the AArch64 architecture.".into()),
        }
    }

    /// Set streaming VL, retaining low vector bits and resizing the ZA row expressions.
    pub fn set_sme_vector_length(&mut self, bits: u32) -> Result<(), String> {
        self.configure_vector_length(bits, true)
    }

    fn configure_vector_length(&mut self, bits: u32, streaming: bool) -> Result<(), String> {
        if !(128..=2048).contains(&bits) || !bits.is_multiple_of(128) {
            return Err(
                "SVE vector length must be a multiple of 128 bits from 128 to 2048.".into(),
            );
        }
        if self.architecture() != Some(Architecture::Aarch64) {
            return Err("Scalable vector lengths require the AArch64 architecture.".into());
        }
        let bindings = self.symbolic_registers()?;
        let mut saved = Vec::new();
        for (id, expression) in bindings {
            if (360..392).contains(&id.0)
                || (1500..1550).contains(&id.0)
                || (1600..1856).contains(&id.0)
            {
                let register = self.register_by_id(id)?;
                let tainted = self.state()?.taint.is_register_tainted(&register);
                saved.push((register, expression.root()?, tainted));
            }
        }
        for (register, _, _) in &saved {
            self.concretize_register(register)?;
        }
        let taints = self.take_scalable_taint(true)?;
        if let super::cpu::Cpu::Aarch64(cpu) = self.cpu_mut()? {
            if streaming {
                cpu.set_sme_vector_length(bits)?;
            } else {
                cpu.set_sve_vector_length(bits)?;
            }
        }
        let state = self.state_mut()?;
        state.taint.configure_register_aliases(&state.cpu);
        // Rebind aliases after the metadata changes: Q becomes a Z view above VL128.
        for (old, root, tainted) in saved {
            // Shrinking SVL discards high ZA rows along with their symbolic and taint cells.
            if !self.is_register_valid_id(old.get_id()) {
                continue;
            }
            let register = self.register_by_id(old.get_id())?;
            let parent = self.parent_register(&register)?;
            let width = parent.get_bit_size();
            let root = if root.bitvector_size() > width {
                super::AstContext::extract(&self.ast, width - 1, 0, &root)?
            } else {
                super::AstContext::zx(&self.ast, width - root.bitvector_size(), &root)?
            };
            let expression = self.new_expression_with_callbacks_bytes(
                Some(&root),
                1,
                b"Resize scalable vector state".to_vec(),
            )?;
            expression.set_tainted(tainted);
            let state = self.state_mut()?;
            state
                .symbolic
                .assign_register_expression(&mut state.cpu, &expression, &parent)?;
            self.set_register_taint(&parent, tainted)?;
        }
        self.restore_scalable_taint(taints)?;
        Ok(())
    }

    /// Return whether an ARM architecture has been selected.
    pub fn is_architecture_valid(&self) -> bool {
        self.architecture().is_some()
    }

    /// Return the selected CPU's byte order, or the native unconfigured error.
    pub fn endianness(&self) -> Result<Endianness, String> {
        self.cpu()
            .map_err(|_| "Architecture::getEndianness(): You must define an architecture.")?;
        Ok(Endianness::Little)
    }

    /// Return the general-register size in bytes, or zero before architecture selection.
    pub fn gpr_size(&self) -> u32 {
        self.cpu().map_or(0, |cpu| cpu.gpr_bit_size() / 8)
    }

    /// Return the native global register-ID bound, or zero for an unconfigured owner.
    pub fn register_count(&self) -> usize {
        self.cpu().map_or(0, |cpu| cpu.register_count())
    }

    /// Return owned canonical register metadata, sorted by ID, or the native guard error.
    pub fn all_registers(&self) -> Result<Vec<Register>, String> {
        let mut registers = self.cpu().map_err(|_| UNCONFIGURED)?.all_registers()?;
        registers.sort_by_key(Register::get_id);
        Ok(registers)
    }

    /// Return owned canonical parent metadata sorted by ID, excluding native vector aliases.
    pub fn parent_registers(&self) -> Result<Vec<Register>, String> {
        let mut registers = self.cpu().map_err(|_| UNCONFIGURED)?.parent_registers()?;
        registers.sort_by_key(Register::get_id);
        Ok(registers)
    }

    /// Resolve `id` canonically, then return its parent or the native lookup error.
    pub fn parent_register_by_id(&self, id: RegisterId) -> Result<Register, String> {
        let cpu = self
            .cpu()
            .map_err(|_| "Architecture::getParentRegister(): You must define an architecture.")?;
        cpu.get_register(cpu.get_register(id)?.get_parent())
    }

    /// Resolve the parent ID stored in `register`, even when its own ID is foreign.
    pub fn parent_register(&self, register: &Register) -> Result<Register, String> {
        self.cpu()
            .map_err(|_| "Architecture::getParentRegister(): You must define an architecture.")?
            .get_register(register.get_parent())
    }

    /// Return whether `id` denotes one of the selected CPU's four condition flags.
    pub fn is_flag_id(&self, id: RegisterId) -> bool {
        self.cpu()
            .ok()
            .and_then(|cpu| cpu.get_register(id).ok())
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
        self.cpu().is_ok_and(|cpu| cpu.get_register(id).is_ok())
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
    /// Return the owner's configured non-streaming vector length in bits.
    pub fn sve_vector_length(&self) -> Result<u32, String> {
        self.owner.sve_vector_length()
    }

    /// Resize the owner's non-streaming vectors while retaining low symbolic bits.
    pub fn set_sve_vector_length(&mut self, bits: u32) -> Result<(), String> {
        self.owner.set_sve_vector_length(bits)
    }

    /// Return the owner's configured streaming vector length in bits.
    pub fn sme_vector_length(&self) -> Result<u32, String> {
        self.owner.sme_vector_length()
    }

    /// Resize the owner's streaming vectors and shared ZA rows.
    pub fn set_sme_vector_length(&mut self, bits: u32) -> Result<(), String> {
        self.owner.set_sme_vector_length(bits)
    }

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
