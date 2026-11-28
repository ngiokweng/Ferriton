//! Borrowed ARM IR-builder access and the native standalone pre/post phases.

use super::*;

/// Borrows a configured Context's IR builder, preserving its engine and CPU ownership.
/// Dropping the view releases the borrow; it does not reset or remove engines.
pub struct IrBuilder<'a> {
    owner: &'a mut ArmContext,
}

impl IrBuilder<'_> {
    /// Clear `instruction` effects and fill a zero address from PC, returning callback errors.
    /// Operand LEAs and sticky instruction metadata survive; no semantics are executed.
    pub fn pre_ir_init(&mut self, instruction: &InstructionHandle) -> Result<(), String> {
        self.owner.pre_ir_init(instruction)
    }

    /// Recompute `instruction` taint and collect effects under the owner's current modes.
    /// Return registry/ownership errors, preserving cleanup completed before failure.
    pub fn post_ir_init(&mut self, instruction: &InstructionHandle) -> Result<(), String> {
        self.owner.post_ir_init(instruction)
    }

    /// Build prepared `instruction` semantics, returning its native fault or partial-state error.
    /// This includes operand LEA initialization and both IR lifecycle phases.
    pub fn build_semantics(
        &mut self,
        instruction: &InstructionHandle,
    ) -> Result<ExecutionFault, String> {
        self.owner.build_semantics(instruction)
    }

    /// Build prepared `block` in stored order, returning the first fault or error.
    /// A successful control-flow instruction must be the last stored instruction.
    pub fn build_semantics_block(
        &mut self,
        block: &mut BasicBlock,
    ) -> Result<ExecutionFault, String> {
        self.owner.build_semantics_block(block)
    }
}

impl ArmContext {
    /// Borrow this Context's existing IR builder or return the native missing-builder guard.
    /// References keep constructor dependencies live without nullable raw engine pointers.
    pub fn ir_builder(&mut self) -> Result<IrBuilder<'_>, String> {
        self.state.as_ref().ok_or(NO_IR)?;
        Ok(IrBuilder { owner: self })
    }

    /// Clear `instruction` expressions/effects before reading PC for a zero address.
    /// Return the native missing-builder or callback error; operand LEAs remain unchanged.
    pub fn pre_ir_init(&mut self, instruction: &InstructionHandle) -> Result<(), String> {
        self.state.as_ref().ok_or(NO_IR)?;
        // Native preIrInit is also a public custom-semantics boundary. LEA work
        // belongs only to buildSemantics, before this clearing/PC-read phase.
        self.pre_ir_init_live(&mut LiveInstruction::Shared(instruction))
    }

    /// Apply native taint/mode cleanup to `instruction`, then collect unused AST nodes.
    /// No decode, LEA initialization, PC update or automatic pre-phase is performed.
    pub fn post_ir_init(&mut self, instruction: &InstructionHandle) -> Result<(), String> {
        self.state.as_ref().ok_or(NO_IR)?;
        self.post_execution_ir(&mut LiveInstruction::Shared(instruction))
    }
}

impl CallbackContext<'_> {
    /// Borrow the actual owner's configured builder while this callback remains active.
    pub fn ir_builder(&mut self) -> Result<IrBuilder<'_>, String> {
        self.owner.ir_builder()
    }

    /// Clear `instruction` effects and resolve its zero address through this owner's PC.
    /// Return guard/borrow/callback errors with completed mutations preserved.
    pub fn pre_ir_init(&mut self, instruction: &InstructionHandle) -> Result<(), String> {
        self.owner.pre_ir_init(instruction)
    }

    /// Apply this owner's current IR cleanup modes to `instruction` and collect AST nodes.
    /// Return errors with completed instruction/registry changes preserved.
    pub fn post_ir_init(&mut self, instruction: &InstructionHandle) -> Result<(), String> {
        self.owner.post_ir_init(instruction)
    }
}
