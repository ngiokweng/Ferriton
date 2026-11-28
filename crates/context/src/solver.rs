//! Solver ownership, lifecycle guards, and scoped callback forwarding.

use super::*;

const NO_SOLVER: &str =
    "Context::checkSolver(): Solver engine is undefined, you should define an architecture first.";

impl ArmContext {
    fn solver(&self) -> Result<&SolverEngine, String> {
        self.state
            .as_ref()
            .map(|s| &s.solver)
            .ok_or_else(|| NO_SOLVER.into())
    }
    fn solver_mut(&mut self) -> Result<&mut SolverEngine, String> {
        self.state
            .as_mut()
            .map(|s| &mut s.solver)
            .ok_or_else(|| NO_SOLVER.into())
    }

    /// Return the active backend kind, or the native missing-engine guard.
    pub fn get_solver(&self) -> Result<SolverKind, String> {
        Ok(self.solver()?.kind())
    }

    /// Borrow the active backend; missing Context engines precede missing backend errors.
    pub fn get_solver_instance(&self) -> Result<&dyn SolverInterface, String> {
        self.solver()?.instance()
    }

    /// Install a fresh built-in backend, preserving the previous instance on error.
    pub fn set_solver(&mut self, kind: SolverKind) -> Result<(), String> {
        self.solver_mut()?.set_solver(kind)
    }

    /// Select using native feature-dependent numeric IDs; unsupported IDs preserve state.
    pub fn set_solver_id(&mut self, kind: u32) -> Result<(), String> {
        self.solver_mut()?.set_solver_id(kind)
    }

    /// Transfer custom-backend ownership after validating the Context and nonnull instance.
    pub fn set_custom_solver(
        &mut self,
        backend: Option<Box<dyn SolverInterface>>,
    ) -> Result<(), String> {
        self.solver_mut()?.set_custom_solver(backend)
    }

    /// Return whether a built-in or custom backend is selected, retaining the Context guard.
    pub fn is_solver_valid(&self) -> Result<bool, String> {
        Ok(self.solver()?.is_valid())
    }

    /// Solve for one assignment, optionally updating first-check status and elapsed milliseconds.
    pub fn get_model(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Model, String> {
        self.solver()?.get_model(node, status, timeout, time)
    }

    /// Enumerate at most `limit` models in backend order; zero still checks satisfiability.
    pub fn get_models(
        &self,
        node: Option<&NodeHandle>,
        limit: u32,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Vec<Model>, String> {
        self.solver()?
            .get_models(node, limit, status, timeout, time)
    }

    /// Check satisfiability with optional first-check status and elapsed milliseconds.
    pub fn is_sat(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<bool, String> {
        self.solver()?.is_sat(node, status, timeout, time)
    }

    /// Evaluate a shared AST with concrete variables through the selected built-in backend.
    pub fn evaluate_ast_via_solver(&self, node: Option<&NodeHandle>) -> Result<BigUint, String> {
        self.solver()?.evaluate(node)
    }

    /// Simplify through Z3 into the original graph context, retaining backend restrictions.
    pub fn simplify_ast_via_solver(&self, node: Option<&NodeHandle>) -> Result<NodeHandle, String> {
        self.solver()?.simplify(node)
    }

    /// Choose solver simplification or the existing symbolic callback path.
    pub fn simplify_with_solver(
        &mut self,
        node: Option<&NodeHandle>,
        using_solver: bool,
    ) -> Result<NodeHandle, String> {
        if using_solver {
            self.simplify_ast_via_solver(node)
        } else {
            self.simplify(node)
        }
    }

    /// Set the fallback timeout in milliseconds; nonzero per-query values override it.
    pub fn set_solver_timeout(&mut self, milliseconds: u32) -> Result<(), String> {
        self.solver_mut()?.set_timeout(milliseconds);
        Ok(())
    }

    /// Set the native backend's platform-specific memory limit in megabytes.
    pub fn set_solver_memory_limit(&mut self, megabytes: u32) -> Result<(), String> {
        self.solver_mut()?.set_memory_limit(megabytes);
        Ok(())
    }
}

impl CallbackContext<'_> {
    /// Return the owner's active backend kind, preserving lifecycle guards.
    pub fn get_solver(&self) -> Result<SolverKind, String> {
        self.owner.get_solver()
    }
    /// Borrow the owner's selected backend within this callback scope.
    pub fn get_solver_instance(&self) -> Result<&dyn SolverInterface, String> {
        self.owner.get_solver_instance()
    }
    /// Select a fresh built-in backend on the owner.
    pub fn set_solver(&mut self, kind: SolverKind) -> Result<(), String> {
        self.owner.set_solver(kind)
    }
    /// Select by the owner's current build's native numeric ID.
    pub fn set_solver_id(&mut self, kind: u32) -> Result<(), String> {
        self.owner.set_solver_id(kind)
    }
    /// Transfer custom-backend ownership to the callback owner.
    pub fn set_custom_solver(
        &mut self,
        backend: Option<Box<dyn SolverInterface>>,
    ) -> Result<(), String> {
        self.owner.set_custom_solver(backend)
    }
    /// Query whether the owner has a selected built-in or custom backend.
    pub fn is_solver_valid(&self) -> Result<bool, String> {
        self.owner.is_solver_valid()
    }
    /// Solve once with the owner's current backend and optional output parameters.
    pub fn get_model(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Model, String> {
        self.owner.get_model(node, status, timeout, time)
    }
    /// Enumerate assignments with the owner's current backend, retaining vector order.
    pub fn get_models(
        &self,
        node: Option<&NodeHandle>,
        limit: u32,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Vec<Model>, String> {
        self.owner.get_models(node, limit, status, timeout, time)
    }
    /// Check satisfiability using the owner's backend and optional output parameters.
    pub fn is_sat(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<bool, String> {
        self.owner.is_sat(node, status, timeout, time)
    }
    /// Evaluate concrete variable values through the owner's selected built-in backend.
    pub fn evaluate_ast_via_solver(&self, node: Option<&NodeHandle>) -> Result<BigUint, String> {
        self.owner.evaluate_ast_via_solver(node)
    }
    /// Simplify through the owner's Z3 backend into the input graph context.
    pub fn simplify_ast_via_solver(&self, node: Option<&NodeHandle>) -> Result<NodeHandle, String> {
        self.owner.simplify_ast_via_solver(node)
    }
    /// Choose the owner's solver or symbolic callback simplification path.
    pub fn simplify_with_solver(
        &mut self,
        node: Option<&NodeHandle>,
        using_solver: bool,
    ) -> Result<NodeHandle, String> {
        self.owner.simplify_with_solver(node, using_solver)
    }
    /// Set the owner's fallback timeout in milliseconds.
    pub fn set_solver_timeout(&mut self, milliseconds: u32) -> Result<(), String> {
        self.owner.set_solver_timeout(milliseconds)
    }
    /// Set the owner's backend memory limit in megabytes.
    pub fn set_solver_memory_limit(&mut self, megabytes: u32) -> Result<(), String> {
        self.owner.set_solver_memory_limit(megabytes)
    }
}
