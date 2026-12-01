//! EL1 flat-image controls for ordinary scalar and Advanced SIMD data accesses.

use super::*;
use ferriton_architecture_values_core::RegisterId;
use vector_memory::Controls;

/// Select the alignment rules for the instruction's memory access descriptor.
pub(super) enum Access {
    Ordinary,
    Ordered,
    Atomic,
    Exclusive,
}

impl ArmContext {
    /// Check the original SP using `controls`, returning an architectural fault on failure.
    pub(in crate::execution) fn aarch64_data_sp_alignment(
        &mut self,
        live: &mut LiveInstruction<'_>,
        controls: &Controls,
        memory: &MemoryAccess,
    ) -> Result<(), String> {
        if memory.base().get_name() == "sp" {
            let base = self.input_live(live, &mut OperandWrapper::from_register(memory.base()))?;
            if !self.aarch64_vector_sp_aligned(controls, "sp", &base)? {
                return Err(crate::aarch64_memory_faults::ALIGNMENT_FAULT_UNWIND.into());
            }
        }
        Ok(())
    }

    /// Apply TBI to `memory` and return its logical pointer for architectural writeback.
    pub(in crate::execution) fn aarch64_data_address(
        &self,
        controls: &Controls,
        memory: &mut MemoryAccess,
    ) -> Result<NodeHandle, String> {
        let logical = memory.lea().unwrap_or(AstContext::bitvector(
            &self.ast,
            memory.address().into(),
            64,
        )?);
        let address = self.mte_flat_address(&logical, &controls.tcr)?;
        memory.set_address(address.evaluate().iter_u64_digits().next().unwrap_or(0));
        memory.set_lea(Some(&address));
        Ok(logical)
    }

    /// Check SCTLR.A using `element_bytes`, independently of the aggregate transfer size.
    pub(in crate::execution) fn aarch64_data_alignment(
        &mut self,
        controls: &Controls,
        memory: &MemoryAccess,
        element_bytes: u32,
    ) -> Result<(), String> {
        let mut element = memory.clone();
        element.range_mut().set_bits(element_bytes * 8 - 1, 0)?;
        let (fault, _) = self.aarch64_vector_alignment_fault(controls, &element)?;
        let yes = AstContext::equal(&self.ast, &fault, &fault)?;
        self.check_aarch64_vector_alignment(&fault, &yes)
    }

    /// Return `node` with symbolic EE applied separately to each `element_bits` element.
    pub(in crate::execution) fn aarch64_data_order(
        &self,
        controls: &Controls,
        node: &NodeHandle,
        element_bits: u32,
    ) -> Result<NodeHandle, String> {
        if element_bits == 0 || !node.bitvector_size().is_multiple_of(element_bits) {
            return Err(OPERANDS.into());
        }
        if node.bitvector_size() == element_bits {
            return self.aarch64_vector_memory_order(controls, node);
        }
        let mut elements = Vec::new();
        for low in (0..node.bitvector_size()).step_by(element_bits as usize) {
            let element = AstContext::extract(&self.ast, low + element_bits - 1, low, node)?;
            elements.push(self.aarch64_vector_memory_order(controls, &element)?);
        }
        elements.reverse();
        AstContext::concat_many(&self.ast, &elements)
    }

    /// Check `access` alignment rules and record the selected symbolic fault path.
    pub(in crate::execution) fn aarch64_data_access_alignment(
        &mut self,
        controls: &Controls,
        memory: &MemoryAccess,
        element_bytes: u32,
        access: Access,
    ) -> Result<(), String> {
        if self.aarch64_memory_model == Aarch64MemoryModel::Flat {
            return Ok(());
        }
        let atomic = matches!(access, Access::Atomic | Access::Exclusive);
        self.aarch64_data_alignment(
            controls,
            memory,
            if atomic { memory.size() } else { element_bytes },
        )?;
        if matches!(access, Access::Ordinary) {
            return Ok(());
        }
        // Select FEAT_LSE2 with a 16-byte MemSingleGranule. Ordered accesses
        // additionally permit crossing that boundary when SCTLR_EL1.nAA is set.
        let address = memory.lea().ok_or(OPERANDS)?;
        let quantity = if atomic { memory.size() } else { element_bytes };
        let last_start = 16u32.checked_sub(quantity).ok_or(OPERANDS)?;
        if quantity == 0 {
            return Err(OPERANDS.into());
        }
        let mut fault = AstContext::distinct(&self.ast, &address, &address)?;
        for offset in (0..memory.size()).step_by(quantity as usize) {
            let at = AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &address,
                &AstContext::bitvector(&self.ast, offset.into(), 64)?,
            )?;
            let low = AstContext::binary(
                &self.ast,
                BinaryOp::And,
                &at,
                &AstContext::bitvector(&self.ast, 15u32.into(), 64)?,
            )?;
            let crosses = AstContext::bvugt(
                &self.ast,
                &low,
                &AstContext::bitvector(&self.ast, last_start.into(), 64)?,
            )?;
            fault = AstContext::lor(&self.ast, &fault, &crosses)?;
        }
        if !atomic {
            fault = AstContext::land(
                &self.ast,
                &fault,
                &AstContext::lnot(&self.ast, &controls.unaligned_ordered)?,
            )?;
        }
        let yes = AstContext::equal(&self.ast, &fault, &fault)?;
        self.check_aarch64_vector_alignment(&fault, &yes)
    }

    /// Return the decoded access's tagchecked condition, including SP and literal exemptions.
    pub(in crate::execution) fn aarch64_data_tagchecked(
        live: &mut LiveInstruction<'_>,
        index: usize,
    ) -> Result<bool, String> {
        live.edit(|instruction| {
            let operand = &instruction.operands()[index];
            if operand.kind() != OperandType::Memory {
                return false;
            }
            let memory = operand.memory();
            memory.base().get_id() != RegisterId::INVALID
                && (memory.base().get_name() != "sp"
                    || instruction.is_write_back()
                    || instruction.operands().len() > index + 1
                    || memory.index().get_id() != RegisterId::INVALID)
        })
    }

    /// Check every touched allocation granule with symbolic ATA and TCF controls.
    /// Only synchronous faults unwind this access; asynchronous modes complete it.
    pub(in crate::execution) fn aarch64_data_tag_check(
        &mut self,
        controls: &Controls,
        logical: &NodeHandle,
        memory: &MemoryAccess,
        write: bool,
        tagchecked: bool,
    ) -> Result<bool, String> {
        if !tagchecked
            || (!controls.tag_check.is_symbolized()
                && controls.tag_check.evaluate() == BigUint::default())
        {
            return Ok(false);
        }
        let logical_tag = AstContext::extract(&self.ast, 59, 56, logical)?;
        let flat = self.mte_flat_address(logical, &controls.tcr)?;
        let (tags, taints) = self.aarch64_tag_arrays()?;
        let mut mismatch = AstContext::distinct(&self.ast, &logical_tag, &logical_tag)?;
        let mut allocation_tainted = false;
        // Sampling at 16-byte intervals and the last byte covers all granules
        // even when a symbolic start moves an otherwise aligned access across one.
        for offset in (0..memory.size())
            .step_by(16)
            .chain(std::iter::once(memory.size() - 1))
        {
            let at = AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &flat,
                &AstContext::bitvector(&self.ast, offset.into(), 64)?,
            )?;
            let granule = AstContext::binary(
                &self.ast,
                BinaryOp::And,
                &at,
                &AstContext::bitvector(&self.ast, (!15u64).into(), 64)?,
            )?;
            let allocation = AstContext::extract(
                &self.ast,
                3,
                0,
                &AstContext::select_node(&self.ast, &tags, &granule)?,
            )?;
            mismatch = AstContext::lor(
                &self.ast,
                &mismatch,
                &AstContext::distinct(&self.ast, &logical_tag, &allocation)?,
            )?;
            allocation_tainted |= AstContext::select_node(&self.ast, &taints, &granule)?.evaluate()
                != BigUint::default();
        }
        let mut synchronous = AstContext::equal(
            &self.ast,
            &controls.tag_fault_mode,
            &AstContext::bitvector(&self.ast, 1u32.into(), 2)?,
        )?;
        if !write {
            synchronous = AstContext::lor(
                &self.ast,
                &synchronous,
                &AstContext::equal(
                    &self.ast,
                    &controls.tag_fault_mode,
                    &AstContext::bitvector(&self.ast, 3u32.into(), 2)?,
                )?,
            )?;
        }
        let fault = AstContext::land(
            &self.ast,
            &AstContext::land(&self.ast, &controls.tag_check, &synchronous)?,
            &mismatch,
        )?;
        if self.aarch64_memory_path(&fault, "AArch64 MTE allocation tag check")? {
            self.raise_aarch64_data_abort(memory, write)?;
        }
        let tag_enabled = controls.tag_check.evaluate() != BigUint::default();
        let tag_tainted = tag_enabled
            && (controls.tag_check_tainted
                || self.state()?.taint.is_register_tainted(memory.base())
                || self.state()?.taint.is_register_tainted(memory.index())
                || allocation_tainted);
        Ok(tag_tainted)
    }

    /// Return EE and optional pointer-control taint relevant to `element_bytes`.
    pub(in crate::execution) fn aarch64_data_control_taint(
        &self,
        controls: &Controls,
        element_bytes: u32,
    ) -> bool {
        (element_bytes > 1 && controls.endian_tainted)
            || (self.is_mode_enabled(Mode::TaintThroughPointers) && controls.address_tainted)
    }

    /// Read operand `index` through callbacks and fault checks, returning data and logical LEA.
    pub(in crate::execution) fn input_aarch64_data_memory_at(
        &mut self,
        live: &mut LiveInstruction<'_>,
        index: usize,
        controls: &Controls,
        element_bytes: u32,
        access: Access,
    ) -> Result<(NodeHandle, NodeHandle, bool), String> {
        let tagchecked = Self::aarch64_data_tagchecked(live, index)?;
        let mut operand = Self::operand_live(live, index)?;
        let memory = operand.memory_mut();
        let logical = self.aarch64_data_address(controls, memory)?;
        let before = memory.lea().ok_or(OPERANDS)?;
        let before_address = memory.address();
        let result = (|| {
            let origin = self.prepare_instruction_memory_ast(memory)?;
            // Register-backed callback refresh reconstructs a logical LEA. With
            // no refresh, the existing flat LEA must not become the writeback.
            let refreshed = memory.lea().filter(|node| !node.identical(&before));
            let logical = match refreshed {
                Some(logical) => logical,
                None if memory.address() != before_address => {
                    AstContext::bitvector(&self.ast, memory.address().into(), 64)?
                }
                None => logical,
            };
            self.aarch64_data_address(controls, memory)?;
            self.aarch64_data_access_alignment(controls, memory, element_bytes, access)?;
            let tag_tainted =
                self.aarch64_data_tag_check(controls, &logical, memory, false, tagchecked)?;
            self.check_aarch64_memory_access(memory, false)?;
            let node = self.input_prepared_memory_live(live, memory, origin)?;
            Ok((node, logical, tag_tainted))
        })();
        // Publish callback address changes even when a subsequent check faults.
        live.edit(|instruction| instruction.operands_mut()[index] = operand)?;
        result
    }
}
