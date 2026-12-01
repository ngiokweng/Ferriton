//! Shared EL1 address and byte-order controls for scalable memory operations.

use super::*;

pub(super) struct Controls {
    pub(super) tcr: NodeHandle,
    big_endian: NodeHandle,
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
    pub(in crate::execution) fn aarch64_vector_memory_controls(
        &mut self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<Controls, String> {
        let sctlr = self.register("sctlr_el1")?;
        let node = self.input_live(live, &mut OperandWrapper::from_register(&sctlr))?;
        let bit = |at| {
            AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, at, at, &node)?,
                &AstContext::bitvector(&self.ast, 1u32.into(), 1)?,
            )
        };
        let big_endian = bit(25)?;
        let check_sp = bit(3)?;
        let check_alignment = bit(1)?;
        let unaligned_ordered = bit(6)?;
        let tag_fault_mode = AstContext::extract(&self.ast, 41, 40, &node)?;
        let tag_check = AstContext::land(
            &self.ast,
            &bit(43)?,
            &AstContext::distinct(
                &self.ast,
                &tag_fault_mode,
                &AstContext::bitvector(&self.ast, 0u32.into(), 2)?,
            )?,
        )?;
        let tcr = self.register("tcr_el1")?;
        let tcr_node = self.input_live(live, &mut OperandWrapper::from_register(&tcr))?;
        Ok(Controls {
            tcr: tcr_node,
            big_endian,
            check_sp,
            check_alignment,
            unaligned_ordered,
            tag_check,
            tag_fault_mode,
            tag_check_tainted: self.state()?.taint.is_register_tainted(&sctlr),
            address_tainted: self.state()?.taint.is_register_tainted(&tcr),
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
        if name != "sp" {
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
        if element.bitvector_size() == 8 {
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
        let raised = AstContext::land(&self.ast, active, fault)?;
        if self.aarch64_memory_path(&raised, "Scalable memory element alignment")? {
            self.state_mut()?.aarch64_fault = ExecutionFault::AlignmentFault;
            return Err(crate::aarch64_memory_faults::ALIGNMENT_FAULT_UNWIND.into());
        }
        Ok(())
    }
}
