//! Concrete CPU transplant with retained native callback provenance.

use super::*;
use std::collections::BTreeMap;

impl ArmContext {
    /// Copy `source` physical state and tags, then clear this Context's symbolic bindings.
    /// Retain this decoder, analysis state and symbolic callbacks. Concrete callbacks use
    /// the captured source callback owner, kept alive by Rc; conflicting borrows return errors.
    pub fn set_concrete_state(&mut self, source: &Rc<RefCell<Self>>) -> Result<(), String> {
        let donor = source
            .try_borrow()
            .map_err(|_| "Concrete state source is already borrowed.")?;
        if self.architecture() != donor.architecture() {
            return Err("Context::setConcreteState(): Not the same architecture.".into());
        }
        let source_cpu = &donor
            .state
            .as_ref()
            .ok_or("Context::setConcreteState(): Invalid architecture.")?
            .cpu;
        let callback_owner = donor
            .concrete_callback_owner
            .clone()
            .unwrap_or_else(|| source.clone());
        self.state_mut()?.cpu.assign_concrete_state(source_cpu)?;
        drop(donor);
        // Capture the callback object now. Following the donor's CPU again during dispatch
        // would incorrectly change this pointer when the donor is transplanted later.
        self.concrete_callback_owner = if std::ptr::eq(self, callback_owner.as_ref().as_ptr()) {
            None
        } else {
            Some(callback_owner)
        };
        self.concretize_all_memory()?;
        self.concretize_all_registers()
    }

    /// Borrow the defined physical bytes without callbacks, allocation or symbolic changes.
    pub fn concrete_memory(&self) -> Result<&BTreeMap<u64, u8>, String> {
        Ok(self.state()?.cpu.concrete_memory())
    }

    /// Inspect whether any byte in `memory` carries a physical exclusive tag.
    pub fn is_memory_exclusive(&self, memory: &MemoryAccess) -> Result<bool, String> {
        Ok(self.state()?.cpu.is_memory_exclusive(memory))
    }

    /// Set or clear physical exclusive tags over `memory`, without callbacks or symbolic changes.
    pub fn set_memory_exclusive_tag(
        &mut self,
        memory: &MemoryAccess,
        tagged: bool,
    ) -> Result<(), String> {
        self.state_mut()?
            .cpu
            .set_memory_exclusive_tag(memory, tagged);
        Ok(())
    }
}

impl CallbackContext<'_> {
    /// Transplant `source` through this callback's owner, preserving native state and errors.
    pub fn set_concrete_state(&mut self, source: &Rc<RefCell<ArmContext>>) -> Result<(), String> {
        self.owner.set_concrete_state(source)
    }

    /// Borrow the owner's defined physical bytes without executing concrete callbacks.
    pub fn concrete_memory(&self) -> Result<&BTreeMap<u64, u8>, String> {
        self.owner.concrete_memory()
    }

    /// Inspect the owner's exclusive tags over `memory`, requiring an architecture.
    pub fn is_memory_exclusive(&self, memory: &MemoryAccess) -> Result<bool, String> {
        self.owner.is_memory_exclusive(memory)
    }

    /// Set or clear the owner's exclusive tags over `memory`, requiring an architecture.
    pub fn set_memory_exclusive_tag(
        &mut self,
        memory: &MemoryAccess,
        tagged: bool,
    ) -> Result<(), String> {
        self.owner.set_memory_exclusive_tag(memory, tagged)
    }

    /// Replace the owner's architecture and engines, returning concrete callbacks to this owner.
    pub fn set_architecture(&mut self, architecture: Architecture) {
        self.owner.set_architecture(architecture);
    }
}
