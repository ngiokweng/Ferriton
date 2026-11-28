//! Explicit concrete-read events for external input providers.

use super::{ArmContext, CallbackContext, CallbackKind};
use ferriton_architecture_values_core::Register;
use ferriton_ast_foundation_core::MemoryAccess;

const INVALID_KIND: &str =
    "Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism.";

impl ArmContext {
    /// Process `kind` for `memory` without reading physical memory.
    /// Accept memory-read callbacks or return the native overload error when any hook exists.
    /// Successful hooks refresh an existing LEA; callback/refresh errors retain suppression.
    pub fn process_memory_callbacks(
        &mut self,
        kind: CallbackKind,
        memory: &mut MemoryAccess,
    ) -> Result<(), String> {
        if !self.callbacks.is_defined() {
            return Ok(());
        }
        if kind != CallbackKind::MemoryRead {
            return Err(INVALID_KIND.into());
        }
        // Explicit Context events belong to this receiver even when physical
        // reads use a copied CPU's donor callbacks. LEA reads retain CPU routing.
        self.dispatch_memory_read_local(memory, true)
    }

    /// Process `kind` for `register` without reading or validating its physical value.
    /// Accept register-read callbacks or return the native overload error when any hook exists.
    /// No architecture is required; hook errors preserve native per-kind suppression.
    pub fn process_register_callbacks(
        &mut self,
        kind: CallbackKind,
        register: &Register,
    ) -> Result<(), String> {
        if !self.callbacks.is_defined() {
            return Ok(());
        }
        if kind != CallbackKind::RegisterRead {
            return Err(INVALID_KIND.into());
        }
        self.dispatch_local(
            true,
            kind,
            |callbacks| &callbacks.register_read,
            |hook, owner| hook(owner, register),
        )
    }
}

impl CallbackContext<'_> {
    /// Process a local memory-read event on the owner, refreshing `memory` after each hook.
    /// Return native overload, callback or LEA errors with completed effects retained.
    pub fn process_memory_callbacks(
        &mut self,
        kind: CallbackKind,
        memory: &mut MemoryAccess,
    ) -> Result<(), String> {
        self.owner.process_memory_callbacks(kind, memory)
    }

    /// Process a local register-read event on the owner without a physical read.
    /// Return native overload or callback errors, retaining same-kind suppression.
    pub fn process_register_callbacks(
        &mut self,
        kind: CallbackKind,
        register: &Register,
    ) -> Result<(), String> {
        self.owner.process_register_callbacks(kind, register)
    }
}
