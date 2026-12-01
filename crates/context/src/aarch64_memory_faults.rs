//! Explicit synchronous data-abort inputs for the flat AArch64 memory domain.

use super::*;
use ferriton_ast_foundation_core::ComparisonOp;
use ferriton_numeric_core::BinaryOp;

pub(super) const DATA_ABORT_UNWIND: &str = "Context::dataAbort(): Internal execution unwind.";
pub(super) const ALIGNMENT_FAULT_UNWIND: &str =
    "Context::alignmentFault(): Internal execution unwind.";

/// Select the data accesses that abort in an externally configured address range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Aarch64MemoryFaultAccess {
    /// Abort reads, including the read part of read-modify-write instructions.
    Read,
    /// Abort writes while permitting reads.
    Write,
    /// Abort reads and writes.
    ReadWrite,
}

/// The last synchronous data abort raised by instruction execution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aarch64DataAbort {
    /// The first faulting byte in the flat memory image.
    pub address: u64,
    /// The attempted transfer size in bytes.
    pub size: u32,
    /// Whether the instruction was writing data.
    pub write: bool,
}

pub(super) struct FaultRange {
    address: u64,
    size: u64,
    access: Aarch64MemoryFaultAccess,
}

impl ArmContext {
    /// Add a wrapping flat-address range that raises synchronous data aborts.
    /// `size` must be nonzero. Debugger memory APIs bypass these execution faults.
    /// This supplies an external memory response; it does not configure an MMU.
    pub fn add_aarch64_memory_fault(
        &mut self,
        address: u64,
        size: u64,
        access: Aarch64MemoryFaultAccess,
    ) -> Result<(), String> {
        if self.architecture() != Some(Architecture::Aarch64) {
            return Err("Context::addAarch64MemoryFault(): AArch64 architecture required.".into());
        }
        if size == 0 {
            return Err(
                "Context::addAarch64MemoryFault(): Range must contain at least one byte.".into(),
            );
        }
        self.aarch64_memory_faults.push(FaultRange {
            address,
            size,
            access,
        });
        Ok(())
    }

    /// Remove all injected data-abort ranges, retaining CPU and analysis state.
    pub fn clear_aarch64_memory_faults(&mut self) {
        self.aarch64_memory_faults.clear();
    }

    /// Return the last raised data abort; suppressed SVE faults do not replace it.
    /// The next instruction or engine initialization clears this record.
    pub fn aarch64_data_abort(&self) -> Result<Option<Aarch64DataAbort>, String> {
        Ok(self.state()?.aarch64_data_abort)
    }

    pub(super) fn aarch64_memory_fault_predicate(
        &self,
        memory: &MemoryAccess,
        write: bool,
    ) -> Result<NodeHandle, String> {
        let zero = AstContext::bitvector(&self.ast, 0u32.into(), 64)?;
        let mut fault = AstContext::distinct(&self.ast, &zero, &zero)?;
        let ranges: Vec<_> = self
            .aarch64_memory_faults
            .iter()
            .filter(|r| match r.access {
                Aarch64MemoryFaultAccess::Read => !write,
                Aarch64MemoryFaultAccess::Write => write,
                Aarch64MemoryFaultAccess::ReadWrite => true,
            })
            .collect();
        if ranges.is_empty() {
            return Ok(fault);
        }
        let address = memory.lea().unwrap_or(AstContext::bitvector(
            &self.ast,
            memory.address().into(),
            64,
        )?);
        for byte in 0..memory.size() {
            let at = AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &address,
                &AstContext::bitvector(&self.ast, byte.into(), 64)?,
            )?;
            for range in &ranges {
                // Modular subtraction handles ranges and transfers crossing u64::MAX.
                let offset = AstContext::binary(
                    &self.ast,
                    BinaryOp::Sub,
                    &at,
                    &AstContext::bitvector(&self.ast, range.address.into(), 64)?,
                )?;
                let contains = AstContext::comparison(
                    &self.ast,
                    ComparisonOp::Ult,
                    &offset,
                    &AstContext::bitvector(&self.ast, range.size.into(), 64)?,
                )?;
                fault = AstContext::lor(&self.ast, &fault, &contains)?;
            }
        }
        Ok(fault)
    }

    pub(super) fn aarch64_memory_path(
        &mut self,
        condition: &NodeHandle,
        comment: &str,
    ) -> Result<bool, String> {
        let selected = condition.evaluate() != BigUint::default();
        if condition.is_symbolized() {
            let path = if selected {
                condition.clone()
            } else {
                AstContext::lnot(&self.ast, condition)?
            };
            self.push_path_constraint(&path, comment.into())?;
        }
        Ok(selected)
    }

    pub(super) fn raise_aarch64_data_abort(
        &mut self,
        memory: &MemoryAccess,
        write: bool,
    ) -> Result<(), String> {
        let address = (0..memory.size())
            .map(|byte| memory.address().wrapping_add(byte.into()))
            .find(|&at| {
                self.aarch64_memory_faults.iter().any(|r| {
                    let enabled = match r.access {
                        Aarch64MemoryFaultAccess::Read => !write,
                        Aarch64MemoryFaultAccess::Write => write,
                        Aarch64MemoryFaultAccess::ReadWrite => true,
                    };
                    enabled && at.wrapping_sub(r.address) < r.size
                })
            })
            .unwrap_or(memory.address());
        let state = self.state_mut()?;
        state.aarch64_fault = NopFault::DataAbort;
        state.aarch64_data_abort = Some(Aarch64DataAbort {
            address,
            size: memory.size(),
            write,
        });
        Err(DATA_ABORT_UNWIND.into())
    }

    pub(super) fn check_aarch64_memory_access(
        &mut self,
        memory: &MemoryAccess,
        write: bool,
    ) -> Result<(), String> {
        if self.architecture() != Some(Architecture::Aarch64)
            || self.aarch64_memory_faults.is_empty()
        {
            return Ok(());
        }
        let fault = self.aarch64_memory_fault_predicate(memory, write)?;
        if self.aarch64_memory_path(&fault, "AArch64 synchronous data access")? {
            self.raise_aarch64_data_abort(memory, write)?;
        }
        Ok(())
    }

    pub(super) fn check_aarch64_predicated_memory_access(
        &mut self,
        memory: &MemoryAccess,
        active: &NodeHandle,
        write: bool,
    ) -> Result<bool, String> {
        let fault = self.aarch64_memory_fault_predicate(memory, write)?;
        let raised = AstContext::land(&self.ast, active, &fault)?;
        if self.aarch64_memory_path(&raised, "AArch64 predicated data access")? {
            self.raise_aarch64_data_abort(memory, write)?;
        }
        if fault.evaluate() != BigUint::default() {
            // No value was read on this trace. Re-execute if its address becomes
            // accessible, rather than substituting a zero for a possible load.
            self.aarch64_memory_path(&fault, "AArch64 inaccessible inactive lane")?;
            return Ok(false);
        }
        Ok(true)
    }

    pub(super) fn aarch64_preserved_memory_ast(
        &mut self,
        memory: &MemoryAccess,
    ) -> Result<NodeHandle, String> {
        // Masked stores and suppressed symbolic loads need the unselected memory
        // branch without publishing a data access or invoking a read callback.
        let concrete = self.read_memory(memory, false)?;
        let state = self.state_mut()?;
        state.symbolic.memory_ast_from_value(
            &state.cpu,
            memory.address(),
            memory.size(),
            memory,
            concrete,
        )
    }
}

impl CallbackContext<'_> {
    /// Add an external data-abort response to the owner's flat memory domain.
    pub fn add_aarch64_memory_fault(
        &mut self,
        address: u64,
        size: u64,
        access: Aarch64MemoryFaultAccess,
    ) -> Result<(), String> {
        self.owner.add_aarch64_memory_fault(address, size, access)
    }

    /// Remove all owner data-abort ranges without changing memory contents.
    pub fn clear_aarch64_memory_faults(&mut self) {
        self.owner.clear_aarch64_memory_faults();
    }

    /// Return the owner's most recent raised, unsuppressed data abort.
    pub fn aarch64_data_abort(&self) -> Result<Option<Aarch64DataAbort>, String> {
        self.owner.aarch64_data_abort()
    }
}
