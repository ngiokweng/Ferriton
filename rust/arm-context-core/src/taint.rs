//! Context taint operations over the execution engine's live membership and expressions.

use super::{ArmContext, CallbackContext, NO_SYMBOLIC};
use ferriton_architecture_values_core::Register;
use ferriton_ast_foundation_core::{ExpressionHandle, MemoryAccess, OperandWrapper, TaintEngine};
use std::collections::HashSet;

const NO_TAINT: &str =
    "Context::checkTaint(): Taint engine is undefined, you should define an architecture first.";

impl ArmContext {
    /// Borrow the live taint engine, returning its native unconfigured error.
    pub fn taint_engine(&self) -> Result<&TaintEngine, String> {
        Ok(&self.state.as_ref().ok_or(NO_TAINT)?.taint)
    }

    /// Borrow tainted byte addresses; unordered membership includes wrapping addresses.
    pub fn tainted_memory(&self) -> Result<&HashSet<u64>, String> {
        Ok(self.taint_engine()?.tainted_memory())
    }

    /// Resolve unordered tainted parent registers through the CPU, or return its lookup error.
    pub fn tainted_registers(&self) -> Result<Vec<Register>, String> {
        let state = self.state.as_ref().ok_or(NO_TAINT)?;
        state.taint.tainted_registers(&state.cpu)
    }

    /// Query `operand`'s live taint; memory operands include configured pointer taint.
    pub fn is_tainted(&self, operand: &OperandWrapper) -> Result<bool, String> {
        Ok(self.taint_engine()?.is_tainted(operand))
    }

    /// Query `register`'s parent membership without a concrete read or callback.
    pub fn is_register_tainted(&self, register: &Register) -> Result<bool, String> {
        Ok(self.taint_engine()?.is_register_tainted(register))
    }

    /// Query `memory` byte and optional pointer membership without recalculating its address.
    pub fn is_memory_tainted(&self, memory: &MemoryAccess) -> Result<bool, String> {
        Ok(self.taint_engine()?.is_memory_tainted(memory))
    }

    /// Query `size` wrapping bytes at `address`, excluding pointer membership.
    pub fn is_memory_range_tainted(&self, address: u64, size: u32) -> Result<bool, String> {
        Ok(self.taint_engine()?.is_memory_range_tainted(address, size))
    }

    /// Set `register`'s parent taint to `enabled`, returning the requested state.
    pub fn set_register_taint(
        &mut self,
        register: &Register,
        enabled: bool,
    ) -> Result<bool, String> {
        Ok(self
            .state
            .as_mut()
            .ok_or(NO_TAINT)?
            .taint
            .set_register_taint(register, enabled))
    }

    /// Set `memory` byte membership to `enabled`, leaving existing expression flags intact.
    pub fn set_memory_taint(
        &mut self,
        memory: &MemoryAccess,
        enabled: bool,
    ) -> Result<bool, String> {
        Ok(self
            .state
            .as_mut()
            .ok_or(NO_TAINT)?
            .taint
            .set_memory_taint(memory, enabled))
    }

    /// Set one byte's membership at `address`, returning `enabled` without callbacks.
    pub fn set_address_taint(&mut self, address: u64, enabled: bool) -> Result<bool, String> {
        Ok(self
            .state
            .as_mut()
            .ok_or(NO_TAINT)?
            .taint
            .set_address_taint(address, enabled))
    }

    /// Set active `operand` membership, returning false for an immediate.
    pub fn set_taint(&mut self, operand: &OperandWrapper, enabled: bool) -> Result<bool, String> {
        Ok(self
            .state
            .as_mut()
            .ok_or(NO_TAINT)?
            .taint
            .set_taint(operand, enabled))
    }

    /// Assign `source` taint to `destination` and synchronize native byte-expression flags.
    /// Return native operand errors, retaining the engine's live overlap and width rules.
    pub fn taint_assignment(
        &mut self,
        destination: &OperandWrapper,
        source: &OperandWrapper,
    ) -> Result<bool, String> {
        let state = self.state.as_mut().ok_or(NO_TAINT)?;
        state
            .taint
            .taint_assignment(&state.symbolic, destination, source)
    }

    /// Union `source` into `destination`, returning the native flag or operand error.
    /// Memory membership and expression flags can differ under native union semantics.
    pub fn taint_union(
        &mut self,
        destination: &OperandWrapper,
        source: &OperandWrapper,
    ) -> Result<bool, String> {
        let state = self.state.as_mut().ok_or(NO_TAINT)?;
        state
            .taint
            .taint_union(&state.symbolic, destination, source)
    }

    /// Snapshot unordered live flagged expressions, cleaning expired registry entries.
    pub fn tainted_symbolic_expressions(&mut self) -> Result<Vec<ExpressionHandle>, String> {
        Ok(self
            .state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .tainted_expressions())
    }
}

impl CallbackContext<'_> {
    /// Borrow the owner's live tainted byte membership without dispatching callbacks.
    pub fn tainted_memory(&self) -> Result<&HashSet<u64>, String> {
        self.owner.tainted_memory()
    }

    /// Resolve unordered tainted parent registers through the owner's CPU, or return its error.
    pub fn tainted_registers(&self) -> Result<Vec<Register>, String> {
        self.owner.tainted_registers()
    }

    /// Query active `operand` taint through the owner's live state.
    pub fn is_tainted(&self, operand: &OperandWrapper) -> Result<bool, String> {
        self.owner.is_tainted(operand)
    }

    /// Query `register` parent membership without invoking another callback.
    pub fn is_register_tainted(&self, register: &Register) -> Result<bool, String> {
        self.owner.is_register_tainted(register)
    }

    /// Query `memory` byte and configured pointer membership through the owner.
    pub fn is_memory_tainted(&self, memory: &MemoryAccess) -> Result<bool, String> {
        self.owner.is_memory_tainted(memory)
    }

    /// Query `size` wrapping bytes at `address`, excluding pointer membership.
    pub fn is_memory_range_tainted(&self, address: u64, size: u32) -> Result<bool, String> {
        self.owner.is_memory_range_tainted(address, size)
    }

    /// Set byte membership at `address` to `enabled` through the owner.
    pub fn set_address_taint(&mut self, address: u64, enabled: bool) -> Result<bool, String> {
        self.owner.set_address_taint(address, enabled)
    }

    /// Set active `operand` membership, returning false for an immediate.
    pub fn set_taint(&mut self, operand: &OperandWrapper, enabled: bool) -> Result<bool, String> {
        self.owner.set_taint(operand, enabled)
    }

    /// Assign live taint from `source` to `destination`, preserving byte-expression effects.
    pub fn taint_assignment(
        &mut self,
        destination: &OperandWrapper,
        source: &OperandWrapper,
    ) -> Result<bool, String> {
        self.owner.taint_assignment(destination, source)
    }

    /// Union live taint from `source` to `destination`, returning native flags or errors.
    pub fn taint_union(
        &mut self,
        destination: &OperandWrapper,
        source: &OperandWrapper,
    ) -> Result<bool, String> {
        self.owner.taint_union(destination, source)
    }

    /// Snapshot the owner's unordered live flagged expressions, pruning expired entries.
    pub fn tainted_symbolic_expressions(&mut self) -> Result<Vec<ExpressionHandle>, String> {
        self.owner.tainted_symbolic_expressions()
    }
}
