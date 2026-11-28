//! Context input reevaluation and path inspection over the live execution engines.

use super::{ArmContext, CallbackContext, NO_SYMBOLIC};
use ferriton_architecture_values_core::{Register, RegisterId};
use ferriton_ast_foundation_core::{
    ExpressionHandle, MemoryAccess, NodeHandle, PathConstraint, SymbolicRegistry, VariableHandle,
};
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use std::collections::{BTreeMap, HashMap};

impl ArmContext {
    /// Create a free symbolic input with `bits` and `alias`, returning its retained handle.
    pub fn new_symbolic_variable(
        &mut self,
        bits: u32,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .new_variable(VariableKind::Undefined, 0, bits, alias)
    }

    /// Create a free symbolic input whose alias is exact native bytes.
    pub fn new_symbolic_variable_bytes(
        &mut self,
        bits: u32,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .new_variable_bytes(VariableKind::Undefined, 0, bits, alias)
    }

    /// Resolve a live symbolic variable by ID, returning the native missing/dead error.
    pub fn symbolic_variable(&self, id: usize) -> Result<VariableHandle, String> {
        self.state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .variable(id)
    }

    /// Resolve a live variable by canonical name or unique alias, returning its handle or error.
    pub fn symbolic_variable_by_name(&self, name: &str) -> Result<VariableHandle, String> {
        self.state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .variable_by_name(name)
    }

    /// Resolve a live canonical name or alias by exact bytes, without UTF-8 conversion.
    pub fn symbolic_variable_by_name_bytes(&self, name: &[u8]) -> Result<VariableHandle, String> {
        self.state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .variable_by_name_bytes(name)
    }

    /// Read `variable`'s current graph value, returning the native lookup error if absent.
    pub fn concrete_variable_value(&self, variable: &VariableHandle) -> Result<BigUint, String> {
        self.state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .concrete_variable_value(variable)
    }

    /// Update `variable` and its ancestors, then synchronize its original physical location.
    /// Return write errors after retaining the graph update and completed callback effects.
    pub fn set_concrete_variable_value(
        &mut self,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        let kind = variable.borrow().get_type();
        match kind {
            VariableKind::Register => {
                let id = self
                    .state
                    .as_ref()
                    .ok_or(NO_SYMBOLIC)?
                    .symbolic
                    .update_register_variable_value(variable, &value)?;
                let register = self.register_by_id(id)?;
                self.write_symbolic_register(&register, &value)
            }
            VariableKind::Memory => {
                let memory = self
                    .state
                    .as_ref()
                    .ok_or(NO_SYMBOLIC)?
                    .symbolic
                    .update_memory_variable_value(variable, &value)?;
                if let Some(memory) = memory {
                    self.write_physical(&memory, &value, true)?;
                }
                Ok(())
            }
            VariableKind::Undefined => self
                .state
                .as_ref()
                .ok_or(NO_SYMBOLIC)?
                .symbolic
                .set_concrete_variable_value(variable, value),
        }
    }

    /// Evaluate `register` through its symbolic AST and ordinary concrete read callbacks.
    pub fn symbolic_register_value(&mut self, register: &Register) -> Result<BigUint, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        Ok(self.register_ast(register)?.evaluate())
    }

    /// Evaluate `memory` through its symbolic AST, exposing callback and LEA changes.
    pub fn symbolic_memory_value(&mut self, memory: &mut MemoryAccess) -> Result<BigUint, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        Ok(self.memory_ast(memory)?.evaluate())
    }

    /// Evaluate the symbolic byte at `address`, returning its value or a read error.
    pub fn symbolic_byte_value(&mut self, address: u64) -> Result<u8, String> {
        let value = self.symbolic_memory_value(&mut MemoryAccess::new(address, 1)?)?;
        Ok(value.iter_u32_digits().next().unwrap_or(0) as u8)
    }

    /// Evaluate `size` ascending bytes at `address`, returning bytes or the first read error.
    pub fn symbolic_memory_area_value(
        &mut self,
        address: u64,
        size: usize,
    ) -> Result<Vec<u8>, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        (0..size)
            .map(|offset| self.symbolic_byte_value(address.wrapping_add(offset as u64)))
            .collect()
    }

    /// Return the current symbolic byte owner at `address`, or None if concrete.
    pub fn symbolic_memory_byte(&self, address: u64) -> Result<Option<ExpressionHandle>, String> {
        Ok(self
            .state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .symbolic_memory_byte(address))
    }

    /// Snapshot symbolic byte owners by address, returning an error without an engine.
    pub fn symbolic_memory(&self) -> Result<BTreeMap<u64, ExpressionHandle>, String> {
        Ok(self
            .state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .symbolic_memory())
    }

    /// Snapshot current parent-register owners, returning an error without an engine.
    pub fn symbolic_registers(&mut self) -> Result<BTreeMap<RegisterId, ExpressionHandle>, String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        Ok(state.symbolic.symbolic_registers(&state.cpu))
    }

    /// Resolve a live expression by `id`, returning native missing/dead errors.
    pub fn symbolic_expression(&mut self, id: u64) -> Result<ExpressionHandle, String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .expression(id)
    }

    /// Return whether `id` has a live expression, requiring a configured symbolic engine.
    pub fn symbolic_expression_exists(&self, id: u64) -> Result<bool, String> {
        Ok(self
            .state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .expression_exists(id))
    }

    /// Slice `expression` and transitive SSA references by ID, returning native null errors.
    pub fn slice_expressions(
        &self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<HashMap<u64, ExpressionHandle>, String> {
        self.state.as_ref().ok_or(NO_SYMBOLIC)?;
        SymbolicRegistry::slice_expressions(expression)
    }

    /// Replace expression `id` with a free input of `bits`, preserving its evaluated value.
    pub fn symbolize_expression(
        &mut self,
        id: u64,
        bits: u32,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_expression_bytes(id, bits, alias.into_bytes())
    }

    /// Replace the expression with a free input carrying exact alias bytes.
    pub fn symbolize_expression_bytes(
        &mut self,
        id: u64,
        bits: u32,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .symbolize_expression_bytes(id, bits, alias)
    }

    /// Borrow the current path history, returning an error without a symbolic engine.
    pub fn path_constraints(&self) -> Result<&[PathConstraint], String> {
        Ok(self
            .state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager()
            .paths())
    }

    /// Extract native path range `[start, end)`, preserving its boundary errors.
    pub fn path_constraints_in_range(
        &self,
        start: usize,
        end: usize,
    ) -> Result<Vec<PathConstraint>, String> {
        self.state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager()
            .paths_in_range(start, end)
    }

    /// Snapshot paths recorded for `thread`, requiring a configured symbolic engine.
    pub fn path_constraints_of_thread(&self, thread: u32) -> Result<Vec<PathConstraint>, String> {
        Ok(self
            .state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager()
            .paths_of_thread(thread))
    }

    /// Return the number of stored constraints, requiring a configured symbolic engine.
    pub fn path_constraint_count(&self) -> Result<usize, String> {
        Ok(self.path_constraints()?.len())
    }

    /// Build the conjunction of stored taken predicates, returning its live AST or error.
    pub fn path_predicate(&self) -> Result<NodeHandle, String> {
        self.state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager()
            .path_predicate()
    }

    /// Build predicates that can reach `address`, without invoking a solver.
    pub fn predicates_to_reach_address(&self, address: u64) -> Result<Vec<NodeHandle>, String> {
        self.state
            .as_ref()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager()
            .predicates_to_reach_address(address)
    }

    /// Append logical `node` with `comment` under native path modes, returning validation errors.
    pub fn push_path_constraint(
        &mut self,
        node: &NodeHandle,
        comment: String,
    ) -> Result<(), String> {
        self.push_path_constraint_bytes(node, comment.into_bytes())
    }

    /// Append the logical node with exact comment bytes under native path modes.
    pub fn push_path_constraint_bytes(
        &mut self,
        node: &NodeHandle,
        comment: Vec<u8>,
    ) -> Result<(), String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager_mut()
            .push_node_bytes(node, comment)
    }

    /// Append a copy of `path`, preserving its thread and recorded branch metadata.
    pub fn push_path(&mut self, path: &PathConstraint) -> Result<(), String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager_mut()
            .push_path(path);
        Ok(())
    }

    /// Remove the last path if present, returning an error without a symbolic engine.
    pub fn pop_path_constraint(&mut self) -> Result<(), String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager_mut()
            .pop();
        Ok(())
    }

    /// Clear the stored path history, preserving inputs and execution state.
    pub fn clear_path_constraints(&mut self) -> Result<(), String> {
        self.state
            .as_mut()
            .ok_or(NO_SYMBOLIC)?
            .symbolic
            .path_manager_mut()
            .clear();
        Ok(())
    }
}

impl CallbackContext<'_> {
    /// Create a free symbolic input with `bits` and `alias`, returning its retained handle.
    pub fn new_symbolic_variable(
        &mut self,
        bits: u32,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.owner.new_symbolic_variable(bits, alias)
    }

    /// Allocate an arbitrary-byte input alias through this callback's owner.
    pub fn new_symbolic_variable_bytes(
        &mut self,
        bits: u32,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.owner.new_symbolic_variable_bytes(bits, alias)
    }

    /// Resolve a live owner variable using a length-aware native byte name.
    pub fn symbolic_variable_by_name_bytes(&self, name: &[u8]) -> Result<VariableHandle, String> {
        self.owner.symbolic_variable_by_name_bytes(name)
    }

    /// Resolve a live symbolic variable by ID, returning the native missing/dead error.
    pub fn symbolic_variable(&self, id: usize) -> Result<VariableHandle, String> {
        self.owner.symbolic_variable(id)
    }

    /// Resolve a live variable by canonical name or unique alias, returning its handle or error.
    pub fn symbolic_variable_by_name(&self, name: &str) -> Result<VariableHandle, String> {
        self.owner.symbolic_variable_by_name(name)
    }

    /// Read `variable`'s current graph value, returning the native lookup error if absent.
    pub fn concrete_variable_value(&self, variable: &VariableHandle) -> Result<BigUint, String> {
        self.owner.concrete_variable_value(variable)
    }

    /// Update `variable` and its ancestors, then synchronize its original physical location.
    /// Return write errors after retaining the graph update and completed callback effects.
    pub fn set_concrete_variable_value(
        &mut self,
        variable: &VariableHandle,
        value: BigUint,
    ) -> Result<(), String> {
        self.owner.set_concrete_variable_value(variable, value)
    }

    /// Evaluate `register` through its symbolic AST and ordinary concrete read callbacks.
    pub fn symbolic_register_value(&mut self, register: &Register) -> Result<BigUint, String> {
        self.owner.symbolic_register_value(register)
    }

    /// Evaluate `memory` through its symbolic AST, exposing callback and LEA changes.
    pub fn symbolic_memory_value(&mut self, memory: &mut MemoryAccess) -> Result<BigUint, String> {
        self.owner.symbolic_memory_value(memory)
    }

    /// Evaluate the symbolic byte at `address`, returning its value or a read error.
    pub fn symbolic_byte_value(&mut self, address: u64) -> Result<u8, String> {
        self.owner.symbolic_byte_value(address)
    }

    /// Evaluate `size` ascending bytes at `address`, returning bytes or the first read error.
    pub fn symbolic_memory_area_value(
        &mut self,
        address: u64,
        size: usize,
    ) -> Result<Vec<u8>, String> {
        self.owner.symbolic_memory_area_value(address, size)
    }

    /// Return the current symbolic byte owner at `address`, or None if concrete.
    pub fn symbolic_memory_byte(&self, address: u64) -> Result<Option<ExpressionHandle>, String> {
        self.owner.symbolic_memory_byte(address)
    }

    /// Snapshot symbolic byte owners by address, returning an error without an engine.
    pub fn symbolic_memory(&self) -> Result<BTreeMap<u64, ExpressionHandle>, String> {
        self.owner.symbolic_memory()
    }

    /// Snapshot current parent-register owners, returning an error without an engine.
    pub fn symbolic_registers(&mut self) -> Result<BTreeMap<RegisterId, ExpressionHandle>, String> {
        self.owner.symbolic_registers()
    }

    /// Resolve a live expression by `id`, returning native missing/dead errors.
    pub fn symbolic_expression(&mut self, id: u64) -> Result<ExpressionHandle, String> {
        self.owner.symbolic_expression(id)
    }

    /// Return whether `id` has a live expression, requiring a configured symbolic engine.
    pub fn symbolic_expression_exists(&self, id: u64) -> Result<bool, String> {
        self.owner.symbolic_expression_exists(id)
    }

    /// Slice `expression` and transitive SSA references by ID, returning native null errors.
    pub fn slice_expressions(
        &self,
        expression: Option<&ExpressionHandle>,
    ) -> Result<HashMap<u64, ExpressionHandle>, String> {
        self.owner.slice_expressions(expression)
    }

    /// Replace expression `id` with a free input of `bits`, preserving its evaluated value.
    pub fn symbolize_expression(
        &mut self,
        id: u64,
        bits: u32,
        alias: String,
    ) -> Result<VariableHandle, String> {
        self.symbolize_expression_bytes(id, bits, alias.into_bytes())
    }

    /// Replace the expression with a free input carrying exact alias bytes.
    pub fn symbolize_expression_bytes(
        &mut self,
        id: u64,
        bits: u32,
        alias: Vec<u8>,
    ) -> Result<VariableHandle, String> {
        self.owner.symbolize_expression_bytes(id, bits, alias)
    }

    /// Borrow the current path history, returning an error without a symbolic engine.
    pub fn path_constraints(&self) -> Result<&[PathConstraint], String> {
        self.owner.path_constraints()
    }

    /// Extract native path range `[start, end)`, preserving its boundary errors.
    pub fn path_constraints_in_range(
        &self,
        start: usize,
        end: usize,
    ) -> Result<Vec<PathConstraint>, String> {
        self.owner.path_constraints_in_range(start, end)
    }

    /// Snapshot paths recorded for `thread`, requiring a configured symbolic engine.
    pub fn path_constraints_of_thread(&self, thread: u32) -> Result<Vec<PathConstraint>, String> {
        self.owner.path_constraints_of_thread(thread)
    }

    /// Return the number of stored constraints, requiring a configured symbolic engine.
    pub fn path_constraint_count(&self) -> Result<usize, String> {
        self.owner.path_constraint_count()
    }

    /// Build the conjunction of stored taken predicates, returning its live AST or error.
    pub fn path_predicate(&self) -> Result<NodeHandle, String> {
        self.owner.path_predicate()
    }

    /// Build predicates that can reach `address`, without invoking a solver.
    pub fn predicates_to_reach_address(&self, address: u64) -> Result<Vec<NodeHandle>, String> {
        self.owner.predicates_to_reach_address(address)
    }

    /// Append logical `node` with `comment` under native path modes, returning validation errors.
    pub fn push_path_constraint(
        &mut self,
        node: &NodeHandle,
        comment: String,
    ) -> Result<(), String> {
        self.push_path_constraint_bytes(node, comment.into_bytes())
    }

    /// Append the logical node with exact comment bytes under native path modes.
    pub fn push_path_constraint_bytes(
        &mut self,
        node: &NodeHandle,
        comment: Vec<u8>,
    ) -> Result<(), String> {
        self.owner.push_path_constraint_bytes(node, comment)
    }

    /// Append a copy of `path`, preserving its thread and recorded branch metadata.
    pub fn push_path(&mut self, path: &PathConstraint) -> Result<(), String> {
        self.owner.push_path(path)
    }

    /// Remove the last path if present, returning an error without a symbolic engine.
    pub fn pop_path_constraint(&mut self) -> Result<(), String> {
        self.owner.pop_path_constraint()
    }

    /// Clear the stored path history, preserving inputs and execution state.
    pub fn clear_path_constraints(&mut self) -> Result<(), String> {
        self.owner.clear_path_constraints()
    }
}
