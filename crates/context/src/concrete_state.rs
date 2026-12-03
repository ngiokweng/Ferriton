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
        let source_cpu = donor
            .cpu()
            .map_err(|_| "Context::setConcreteState(): Invalid architecture.")?;
        let callback_owner = donor
            .concrete_callback_owner
            .clone()
            .unwrap_or_else(|| source.clone());
        self.cpu_mut()?.assign_concrete_state(source_cpu)?;
        self.state_mut()?.aarch64_tags = aarch64_tags::TagMemory::default();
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

    /// Capture mutable graph owners shared with an execution fork.
    /// Invoke the returned rollback before discarding a failed fork; successful execution
    /// may drop it. Physical state and registry tables are already independent in the fork.
    pub fn execution_rollback(
        &mut self,
    ) -> Result<impl FnOnce() -> Result<(), String> + use<>, String> {
        let context = self.ast.clone();
        let modes = self.modes.clone();
        let saved_modes = modes.borrow().clone();
        let mut saved_ast = AstContext::new(modes.clone());
        saved_ast.assign_from(&context.borrow());
        let variables = self
            .symbolic_variables()?
            .into_values()
            .map(|variable| {
                let metadata = variable.borrow().clone();
                (variable, metadata)
            })
            .collect::<Vec<_>>();
        let expressions = self
            .symbolic_expressions()?
            .into_values()
            .map(|expression| {
                let saved =
                    ferriton_ast_foundation_core::SymbolicExpression::copy_construct(&expression);
                saved.set_disassembly_bytes(expression.disassembly_bytes());
                (expression, saved)
            })
            .collect::<Vec<_>>();
        let names = variables
            .iter()
            .map(|(_, variable)| variable.get_name().to_owned())
            .collect::<Vec<_>>();
        Ok(move || {
            *modes.borrow_mut() = saved_modes;
            for (variable, metadata) in variables {
                *variable.borrow_mut() = metadata;
            }
            for (expression, saved) in expressions {
                expression.set_root(&saved.root()?)?;
                expression.set_tainted(saved.is_tainted());
                expression.set_type(saved.kind());
                expression.set_address(saved.address());
                expression.set_comment_bytes(saved.comment_bytes());
                expression.set_disassembly_bytes(saved.disassembly_bytes());
                expression.set_origin_memory(&saved.origin_memory());
                expression.set_origin_register(&saved.origin_register());
            }
            context.borrow_mut().assign_from(&saved_ast);
            // Recompute existing ancestors after restoring variable observations. Assignment
            // also drops speculative variable names, allowing the original ID counters to resume.
            for name in names {
                if saved_ast.variable_node(&name).ok().flatten().is_some() {
                    AstContext::update_variable(&context, &name, saved_ast.variable_value(&name)?)?;
                }
            }
            Ok(())
        })
    }

    /// Fork physical, symbolic and path state for speculative instruction execution.
    /// The returned context has no callbacks. Existing ASTs are shared and must remain
    /// immutable until the fork commits; newly published definitions belong to the fork.
    pub fn fork_execution(&self) -> Result<Self, String> {
        let source = self.state()?;
        let mut fork = Self::new();
        fork.set_architecture(self.architecture().ok_or("Context has no architecture")?);
        fork.ast = self.ast.clone();
        fork.modes = self.modes.clone();
        fork.aarch64_memory_model = self.aarch64_memory_model;
        let target = fork.state_mut()?;
        target.cpu = source.cpu.concrete_snapshot();
        target.symbolic = source.symbolic.clone();
        target.taint = source.taint.clone();
        target.aarch64_fault = source.aarch64_fault;
        target.aarch64_data_abort = source.aarch64_data_abort.clone();
        target.aarch64_tags.values = source.aarch64_tags.values.clone();
        target.aarch64_tags.taint = source.aarch64_tags.taint.clone();
        Ok(fork)
    }

    /// Borrow the defined physical bytes without callbacks, allocation or symbolic changes.
    pub fn concrete_memory(&self) -> Result<&BTreeMap<u64, u8>, String> {
        Ok(self.cpu()?.concrete_memory())
    }

    /// Inspect whether any byte in `memory` carries a physical exclusive tag.
    pub fn is_memory_exclusive(&self, memory: &MemoryAccess) -> Result<bool, String> {
        Ok(self.cpu()?.is_memory_exclusive(memory))
    }

    /// Set or clear physical exclusive tags over `memory`, without callbacks or symbolic changes.
    pub fn set_memory_exclusive_tag(
        &mut self,
        memory: &MemoryAccess,
        tagged: bool,
    ) -> Result<(), String> {
        self.cpu_mut()?.set_memory_exclusive_tag(memory, tagged);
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
