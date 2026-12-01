//! EL1 flat-image controls for ordinary scalar and Advanced SIMD data accesses.

use super::*;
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

    /// Check an ordinary data access against the MTE allocation-tag array.
    /// ATA remains symbolic, and a mismatch raises the same synchronous abort latch
    /// used by externally injected data faults before any load/store expression exists.
    pub(in crate::execution) fn aarch64_data_tag_check(
        &mut self,
        controls: &Controls,
        logical: &NodeHandle,
        memory: &MemoryAccess,
        write: bool,
    ) -> Result<bool, String> {
        let logical_tag = AstContext::extract(&self.ast, 59, 56, logical)?;
        let flat = self.mte_flat_address(logical, &controls.tcr)?;
        let granule = AstContext::binary(
            &self.ast,
            BinaryOp::And,
            &flat,
            &AstContext::bitvector(&self.ast, (!15u64).into(), 64)?,
        )?;
        let (tags, taints) = self.aarch64_tag_arrays()?;
        let allocation = AstContext::extract(
            &self.ast,
            3,
            0,
            &AstContext::select_node(&self.ast, &tags, &granule)?,
        )?;
        let mismatch = AstContext::distinct(&self.ast, &logical_tag, &allocation)?;
        let fault = AstContext::land(&self.ast, &controls.tag_check, &mismatch)?;
        if self.aarch64_memory_path(&fault, "AArch64 MTE allocation tag check")? {
            self.raise_aarch64_data_abort(memory, write)?;
        }
        let tag_enabled = controls.tag_check.evaluate() != BigUint::default();
        let tag_tainted = tag_enabled
            && (controls.tag_check.is_symbolized()
                || self.state()?.taint.is_register_tainted(memory.base())
                || AstContext::select_node(&self.ast, &taints, &granule)?.evaluate()
                    != BigUint::default());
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
        let mut operand = Self::operand_live(live, index)?;
        let memory = operand.memory_mut();
        let logical = self.aarch64_data_address(controls, memory)?;
        let before = memory.lea().ok_or(OPERANDS)?;
        let result = (|| {
            let origin = self.prepare_instruction_memory_ast(memory)?;
            // Register-backed callback refresh reconstructs a logical LEA. With
            // no refresh, the existing flat LEA must not become the writeback.
            let refreshed = memory.lea().filter(|node| !node.identical(&before));
            let logical = refreshed.unwrap_or(logical);
            self.aarch64_data_address(controls, memory)?;
            self.aarch64_data_access_alignment(controls, memory, element_bytes, access)?;
            let tag_tainted = self.aarch64_data_tag_check(controls, &logical, memory, false)?;
            self.check_aarch64_memory_access(memory, false)?;
            let node = self.input_prepared_memory_live(live, memory, origin)?;
            Ok((node, logical, tag_tainted))
        })();
        // Publish callback address changes even when a subsequent check faults.
        live.edit(|instruction| instruction.operands_mut()[index] = operand)?;
        result
    }
}
