//! Manual symbolic state injection over the live Context engines and callbacks.

use super::{ArmContext, CallbackContext, NO_SYMBOLIC};
use ferriton_architecture_values_core::{MemoryState, Register};
use ferriton_ast_foundation_core::{AstContext, ExpressionHandle, MemoryAccess};
use ferriton_modes_core::Mode;

impl ArmContext {
    /// Assign `expression` to a parent `register` and synchronize its physical value.
    /// Return native validation/write errors, retaining preceding owner and metadata changes.
    pub fn assign_register_expression(
        &mut self,
        expression: &ExpressionHandle,
        register: &Register,
    ) -> Result<(), String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        let value =
            state
                .symbolic
                .assign_register_expression(&mut state.cpu, expression, register)?;
        if let Some(value) = value {
            self.write_symbolic_register(register, &value)?;
        }
        Ok(())
    }

    /// Assign `expression` to descending byte owners of `memory`, then synchronize its value.
    /// Return native validation/callback errors without undoing completed allocations or writes.
    pub fn assign_memory_expression(
        &mut self,
        expression: &ExpressionHandle,
        memory: &MemoryAccess,
    ) -> Result<(), String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        if expression.root()?.bitvector_size() != memory.bit_size() {
            return Err("SymbolicEngine::assignSymbolicExpressionToMemory(): The size of the symbolic expression is not equal to the memory access.".into());
        }
        if self.is_mode_enabled(Mode::AlignedMemory) && !self.is_mode_enabled(Mode::MemoryArray) {
            self.state_mut()?
                .symbolic
                .add_aligned_memory(memory, expression);
        }
        for offset in (0..memory.size()).rev() {
            let low = offset * 8;
            // Native retains a reference to the expression's replaceable AST field.
            // A callback can change the root used by later extracts and the final SET.
            let byte = AstContext::extract(&self.ast, low + 7, low, &expression.root()?)?;
            let address = memory.address().wrapping_add(u64::from(offset));
            let array_branch = self.is_mode_enabled(Mode::MemoryArray);
            let root = if array_branch {
                let array = match self.state()?.symbolic.current_memory_array() {
                    Some(array) => array,
                    None => {
                        let root = AstContext::array(&self.ast, self.state()?.cpu.gpr_bit_size());
                        let array =
                            self.new_expression_with_callbacks(Some(&root), 2, String::new())?;
                        self.state_mut()?.symbolic.install_memory_array(&array);
                        array
                    }
                };
                let reference = AstContext::reference(&self.ast, array)?;
                AstContext::store(&self.ast, &reference, address.into(), &byte)?
            } else {
                byte.clone()
            };
            let owner =
                self.new_expression_with_callbacks(Some(&root), 0, "Byte reference".into())?;
            self.state_mut()?.symbolic.install_assigned_memory_byte(
                address,
                owner,
                array_branch,
            )?;
        }
        // Release the root lookup before SET callbacks can replace it and observe expired SSA.
        let value = expression.root()?.evaluate();
        self.write_physical(memory, &value, true)
    }

    /// Return whether any byte owner in `memory` contains symbolic variables, without callbacks.
    pub fn is_memory_symbolized(&self, memory: &MemoryAccess) -> Result<bool, String> {
        self.is_memory_range_symbolized(memory.address(), memory.size())
    }

    /// Query symbolic membership in the wrapping `address`/`size` range, requiring an engine.
    pub fn is_memory_range_symbolized(&self, address: u64, size: u32) -> Result<bool, String> {
        Ok(self
            .state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .is_memory_range_symbolized(address, size))
    }
}

impl CallbackContext<'_> {
    /// Assign `expression` to the owner's parent `register`, retaining native partial failures.
    pub fn assign_register_expression(
        &mut self,
        expression: &ExpressionHandle,
        register: &Register,
    ) -> Result<(), String> {
        self.owner.assign_register_expression(expression, register)
    }

    /// Assign `expression` to the owner's `memory`, preserving live callback and byte ordering.
    pub fn assign_memory_expression(
        &mut self,
        expression: &ExpressionHandle,
        memory: &MemoryAccess,
    ) -> Result<(), String> {
        self.owner.assign_memory_expression(expression, memory)
    }

    /// Query `memory`'s symbolic byte membership through the live owner, without callbacks.
    pub fn is_memory_symbolized(&self, memory: &MemoryAccess) -> Result<bool, String> {
        self.owner.is_memory_symbolized(memory)
    }

    /// Query the owner's wrapping symbolic byte range, requiring a configured engine.
    pub fn is_memory_range_symbolized(&self, address: u64, size: u32) -> Result<bool, String> {
        self.owner.is_memory_range_symbolized(address, size)
    }
}
