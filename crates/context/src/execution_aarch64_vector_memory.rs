//! Shared memory-model controls for AArch64 data transfers.

use super::*;

pub(super) struct Controls {
    pub(super) tcr: NodeHandle,
    pub(super) big_endian: NodeHandle,
    check_sp: NodeHandle,
    check_alignment: NodeHandle,
    pub(super) unaligned_ordered: NodeHandle,
    pub(super) tag_check: NodeHandle,
    pub(super) tag_fault_mode: NodeHandle,
    pub(super) tag_check_tainted: bool,
    pub(super) address_tainted: bool,
    pub(super) endian_tainted: bool,
    alignment_tainted: bool,
}

impl ArmContext {
    pub(in crate::execution) fn aarch64_memory_tcr(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(NodeHandle, bool), String> {
        if self.aarch64_memory_model == Aarch64MemoryModel::Flat {
            return Ok((AstContext::bitvector(&self.ast, 0u32.into(), 64)?, false));
        }
        let register = self.register("tcr_el1")?;
        let node = self.input_live(live, &mut OperandWrapper::from_register(&register))?;
        Ok((node, self.state()?.taint.is_register_tainted(&register)))
    }

    pub(in crate::execution) fn aarch64_vector_memory_controls(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<Controls, String> {
        let Some(bits) = self.aarch64_memory_model.control_bits() else {
            let zero = AstContext::bitvector(&self.ast, 0u32.into(), 64)?;
            let disabled = AstContext::distinct(&self.ast, &zero, &zero)?;
            return Ok(Controls {
                tcr: zero.clone(),
                big_endian: disabled.clone(),
                check_sp: disabled.clone(),
                check_alignment: disabled.clone(),
                unaligned_ordered: AstContext::equal(&self.ast, &zero, &zero)?,
                tag_check: disabled,
                tag_fault_mode: AstContext::bitvector(&self.ast, 0u32.into(), 2)?,
                tag_check_tainted: false,
                address_tainted: false,
                endian_tainted: false,
                alignment_tainted: false,
            });
        };
        let sctlr = self.register("sctlr_el1")?;
        let node = self.input_live(live, &mut OperandWrapper::from_register(&sctlr))?;
        let bit = |at| {
            AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, at, at, &node)?,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            )
        };
        let big_endian = bit(bits.endian)?;
        let check_sp = bit(bits.stack_alignment)?;
        let check_alignment = bit(1)?;
        let unaligned_ordered = bit(6)?;
        let tag_fault_mode =
            AstContext::extract(&self.ast, bits.tag_fault + 1, bits.tag_fault, &node)?;
        let tag_check = AstContext::land(
            &self.ast,
            &bit(bits.tag_access)?,
            &AstContext::distinct(
                &self.ast,
                &tag_fault_mode,
                &AstContext::bitvector(&self.ast, 0u32.into(), 2)?,
            )?,
        )?;
        let (tcr_node, address_tainted) = self.aarch64_memory_tcr(live)?;
        Ok(Controls {
            tcr: tcr_node,
            big_endian,
            check_sp,
            check_alignment,
            unaligned_ordered,
            tag_check,
            tag_fault_mode,
            tag_check_tainted: self.state()?.taint.is_register_tainted(&sctlr),
            address_tainted,
            endian_tainted: self.state()?.taint.is_register_tainted(&sctlr),
            alignment_tainted: self.state()?.taint.is_register_tainted(&sctlr),
        })
    }

    pub(in crate::execution) fn aarch64_vector_sp_aligned(
        &mut self,
        controls: &Controls,
        name: &str,
        base: &NodeHandle,
    ) -> Result<bool, String> {
        if name != "sp" || self.aarch64_memory_model == Aarch64MemoryModel::Flat {
            return Ok(true);
        }
        let aligned = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, 3, 0, base)?,
            &AstContext::bitvector(&self.ast, 0u32.into(), 4)?,
        )?;
        let allowed = AstContext::lor(
            &self.ast,
            &AstContext::lnot(&self.ast, &controls.check_sp)?,
            &aligned,
        )?;
        // Select Arm's permitted check when no predicate element is active.
        if !self.aarch64_memory_path(&allowed, "Scalable memory SP alignment")? {
            self.state_mut()?.aarch64_fault = ExecutionFault::AlignmentFault;
            return Ok(false);
        }
        Ok(true)
    }

    pub(in crate::execution) fn aarch64_vector_memory_order(
        &self,
        controls: &Controls,
        element: &NodeHandle,
    ) -> Result<NodeHandle, String> {
        if element.bitvector_size() == 8 || self.aarch64_memory_model == Aarch64MemoryModel::Flat {
            return Ok(element.clone());
        }
        let reversed = AstContext::bswap(&self.ast, element)?;
        AstContext::ite(&self.ast, &controls.big_endian, &reversed, element)
    }

    pub(in crate::execution) fn aarch64_vector_alignment_fault(
        &self,
        controls: &Controls,
        memory: &MemoryAccess,
    ) -> Result<(NodeHandle, bool), String> {
        let address = memory.lea().unwrap_or(AstContext::bitvector(
            &self.ast,
            memory.address().into(),
            64,
        )?);
        let low = AstContext::binary(
            &self.ast,
            BinaryOp::And,
            &address,
            &AstContext::bitvector(&self.ast, (memory.size() - 1).into(), 64)?,
        )?;
        let unaligned = AstContext::distinct(
            &self.ast,
            &low,
            &AstContext::bitvector(&self.ast, 0u32.into(), 64)?,
        )?;
        let tainted = controls.alignment_tainted
            && memory.size() > 1
            && (unaligned.is_symbolized() || unaligned.evaluate() != BigUint::default());
        Ok((
            AstContext::land(&self.ast, &controls.check_alignment, &unaligned)?,
            tainted,
        ))
    }

    pub(in crate::execution) fn check_aarch64_vector_alignment(
        &mut self,
        fault: &NodeHandle,
        active: &NodeHandle,
    ) -> Result<(), String> {
        if self.aarch64_memory_model == Aarch64MemoryModel::Flat {
            return Ok(());
        }
        let raised = AstContext::land(&self.ast, active, fault)?;
        if self.aarch64_memory_path(&raised, "Scalable memory element alignment")? {
            self.state_mut()?.aarch64_fault = ExecutionFault::AlignmentFault;
            return Err(crate::aarch64_memory_faults::ALIGNMENT_FAULT_UNWIND.into());
        }
        Ok(())
    }
}
