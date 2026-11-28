//! Independent physical CPU and analysis-engine lifetimes for reusable sessions.

use super::*;

impl ArmContext {
    /// Destroy current analysis engines and install a fresh AST context.
    /// Keep the selected CPU, physical state, decoder, modes and concrete callbacks.
    pub fn remove_engines(&mut self) {
        if let Some(state) = self.state.take() {
            self.detached_cpu = Some(state.cpu);
        }
        self.ast = AstContext::shared(self.modes.clone());
    }

    /// Create empty analysis engines over the current CPU and unchanged AST context.
    /// Return the native architecture guard if no CPU has been selected.
    /// Repeated live initialization retains displaced graph owners until this Context drops.
    pub fn init_engines(&mut self) -> Result<(), String> {
        let cpu = if let Some(state) = self.state.take() {
            // Native overwrites raw engine pointers without deleting their graph owners.
            // Retain displaced owners safely so same-AST variable collisions stay observable.
            self.retired_engines
                .push((state.symbolic, state.taint, state.solver));
            state.cpu
        } else {
            self.detached_cpu.take().ok_or(UNCONFIGURED)?
        };
        self.install_engines(cpu);
        Ok(())
    }

    /// Return the current AST presentation mode (SMT=0, Python=1, pcode=2).
    /// This query is available even without an architecture or analysis engines.
    pub fn ast_representation_mode(&self) -> u32 {
        self.ast.borrow().representation()
    }

    /// Set the current AST presentation mode, preserving it on an invalid-mode error.
    pub fn set_ast_representation_mode(&mut self, mode: u32) -> Result<(), String> {
        self.ast.borrow_mut().set_representation(mode)
    }

    pub(super) fn missing_state(&self) -> &'static str {
        if self.detached_cpu.is_some() {
            NO_SYMBOLIC
        } else {
            UNCONFIGURED
        }
    }

    pub(super) fn cpu(&self) -> Result<&Cpu, String> {
        self.state
            .as_ref()
            .map(|state| &state.cpu)
            .or(self.detached_cpu.as_ref())
            .ok_or_else(|| UNCONFIGURED.into())
    }

    pub(super) fn cpu_mut(&mut self) -> Result<&mut Cpu, String> {
        self.state
            .as_mut()
            .map(|state| &mut state.cpu)
            .or(self.detached_cpu.as_mut())
            .ok_or_else(|| UNCONFIGURED.into())
    }
}

impl CallbackContext<'_> {
    /// Query physical byte membership while the owner's analysis engines may be absent.
    pub fn is_memory_defined(&self, memory: &MemoryAccess) -> Result<bool, String> {
        self.owner.is_memory_defined(memory)
    }

    /// Snapshot the owner's live symbolic expressions, retaining the native engine guard.
    pub fn symbolic_expressions(
        &mut self,
    ) -> Result<std::collections::HashMap<u64, ExpressionHandle>, String> {
        self.owner.symbolic_expressions()
    }

    /// Snapshot the owner's live symbolic variables, retaining the native engine guard.
    pub fn symbolic_variables(
        &mut self,
    ) -> Result<std::collections::BTreeMap<usize, VariableHandle>, String> {
        self.owner.symbolic_variables()
    }

    /// Remove the owner's analysis engines while retaining its physical CPU and callbacks.
    pub fn remove_engines(&mut self) {
        self.owner.remove_engines();
    }

    /// Initialize fresh owner engines over its current AST and CPU, or return its guard error.
    pub fn init_engines(&mut self) -> Result<(), String> {
        self.owner.init_engines()
    }

    /// Return the owner's current AST presentation mode, independently of engine availability.
    pub fn ast_representation_mode(&self) -> u32 {
        self.owner.ast_representation_mode()
    }

    /// Set the owner's AST presentation mode, preserving native invalid-mode errors.
    pub fn set_ast_representation_mode(&mut self, mode: u32) -> Result<(), String> {
        self.owner.set_ast_representation_mode(mode)
    }

    /// Reset the owner, restoring engines and clearing physical state, modes and callbacks.
    pub fn reset(&mut self) {
        self.owner.reset();
    }
}
