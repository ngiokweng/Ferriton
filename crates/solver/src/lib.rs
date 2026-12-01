//! Source-compatible Solver ownership and queries over Ferriton's existing shared graph.
#![deny(unsafe_code)]

#[cfg(feature = "bitwuzla")]
mod bitwuzla_backend;
#[cfg(any(feature = "z3", feature = "bitwuzla"))]
mod conversion;
#[cfg(feature = "z3")]
mod z3_backend;
#[cfg(feature = "z3")]
mod z3_print;

/// Version-matched safe Bitwuzla API for composing and solving converted terms.
#[cfg(feature = "bitwuzla")]
pub use bitwuzla;
#[cfg(feature = "bitwuzla")]
pub use bitwuzla_backend::{BitwuzlaSolver, TritonToBitwuzla};
/// Version-matched safe Z3 API for composing and solving converted expressions.
#[cfg(feature = "z3")]
pub use z3;
#[cfg(feature = "z3")]
pub use z3_backend::{TritonToZ3, Z3Solver, Z3ToTriton};

use ferriton_ast_foundation_core::{NodeHandle, VariableHandle};
use num_bigint::BigUint;
use std::{any::Any, collections::BTreeMap, fmt};

/// Native solver identifiers; optional backend discriminants follow the enabled build.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum SolverKind {
    Invalid = 0,
    Custom = 1,
    #[cfg(feature = "z3")]
    Z3 = 2,
    #[cfg(feature = "bitwuzla")]
    Bitwuzla = if cfg!(feature = "z3") { 3 } else { 2 },
}

/// Status of the first satisfiability check, including resource termination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum SolverStatus {
    Unsat = 0,
    Sat = 1,
    Timeout = 2,
    OutOfMemory = 3,
    Unknown = 4,
}

/// A model value and shared, independently mutable variable metadata.
#[derive(Clone, Default)]
pub struct SolverModel {
    variable: Option<VariableHandle>,
    value: BigUint,
}

impl SolverModel {
    /// Retain `variable`, preserving scalable values and the legacy 512-bit minimum domain.
    pub fn new(variable: VariableHandle, value: BigUint) -> Self {
        let width = variable.borrow().get_size().max(512);
        Self {
            variable: Some(variable),
            value: value & ((BigUint::from(1u8) << width) - 1u8),
        }
    }

    /// Return the variable ID, or an error for the native default model's absent variable.
    pub fn id(&self) -> Result<usize, String> {
        self.variable
            .as_ref()
            .map(|v| v.borrow().get_id())
            .ok_or_else(|| "SolverModel::getId(): Variable undefined.".into())
    }

    /// Return the owned model value; this also works on a default model.
    pub fn value(&self) -> &BigUint {
        &self.value
    }

    /// Return the variable width, or an error for an unassigned default model.
    pub fn size(&self) -> Result<u32, String> {
        self.variable
            .as_ref()
            .map(|v| v.borrow().get_size())
            .ok_or_else(|| "SolverModel::getSize(): Variable undefined.".into())
    }

    /// Clone the shared variable handle, retaining alias/comment mutations after solving.
    pub fn variable(&self) -> Option<VariableHandle> {
        self.variable.clone()
    }
}

impl PartialEq for SolverModel {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.id().ok() == other.id().ok()
    }
}
impl Eq for SolverModel {}

impl fmt::Display for SolverModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.variable {
            Some(variable) => write!(f, "{} = 0x{:x}", variable.borrow(), self.value),
            None => Err(fmt::Error),
        }
    }
}

/// Model entries are keyed by symbolic variable ID; model-vector order remains observable.
pub type Model = BTreeMap<usize, SolverModel>;

/// Owned backend contract; output pointers are updated only where the native backend does so.
pub trait SolverInterface: Any {
    /// Solve `node` for one model, optionally updating status and elapsed milliseconds.
    fn get_model(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Model, String>;
    /// Enumerate at most `limit` models; zero still performs the first satisfiability check.
    fn get_models(
        &self,
        node: Option<&NodeHandle>,
        limit: u32,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Vec<Model>, String>;
    /// Check satisfiability, preserving the backend's validation and output-update order.
    fn is_sat(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<bool, String>;
    /// Return the backend's native display name.
    fn name(&self) -> &str;
    /// Set the fallback query timeout in milliseconds; zero means unlimited.
    fn set_timeout(&mut self, milliseconds: u32);
    /// Set the native memory limit in megabytes; platform-specific behavior is retained.
    fn set_memory_limit(&mut self, megabytes: u32);
}

/// Own the selected backend; failed replacement preserves its kind and configuration.
pub struct SolverEngine {
    kind: SolverKind,
    backend: Option<Box<dyn SolverInterface>>,
}

impl Default for SolverEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SolverEngine {
    /// Select Z3 when compiled, otherwise Bitwuzla, otherwise the native invalid engine.
    pub fn new() -> Self {
        #[cfg(feature = "z3")]
        let (kind, backend) = (
            SolverKind::Z3,
            Some(Box::new(Z3Solver::default()) as Box<dyn SolverInterface>),
        );
        #[cfg(all(not(feature = "z3"), feature = "bitwuzla"))]
        let (kind, backend) = (
            SolverKind::Bitwuzla,
            Some(Box::new(BitwuzlaSolver::default()) as Box<dyn SolverInterface>),
        );
        #[cfg(not(any(feature = "z3", feature = "bitwuzla")))]
        let (kind, backend) = (SolverKind::Invalid, None);
        Self { kind, backend }
    }

    /// Return the selected kind, even if no built-in backend was compiled.
    pub fn kind(&self) -> SolverKind {
        self.kind
    }

    /// Return true for built-in or custom selection, matching the native kind check.
    pub fn is_valid(&self) -> bool {
        self.kind != SolverKind::Invalid
    }

    /// Borrow the backend instance, returning the original missing-instance error.
    pub fn instance(&self) -> Result<&dyn SolverInterface, String> {
        self.backend
            .as_deref()
            .ok_or_else(|| "SolverEngine::getSolver(): Solver undefined.".into())
    }

    /// Replace a supported built-in backend with a fresh instance and reset its parameters.
    pub fn set_solver(&mut self, kind: SolverKind) -> Result<(), String> {
        self.set_solver_id(kind as u32)
    }

    /// Select by the current build's numeric kind; invalid/unsupported IDs preserve state.
    pub fn set_solver_id(&mut self, kind: u32) -> Result<(), String> {
        match kind {
            #[cfg(feature = "z3")]
            k if k == SolverKind::Z3 as u32 => {
                self.backend = Some(Box::new(Z3Solver::default()));
                self.kind = SolverKind::Z3;
                Ok(())
            }
            #[cfg(feature = "bitwuzla")]
            k if k == SolverKind::Bitwuzla as u32 => {
                self.backend = Some(Box::new(BitwuzlaSolver::default()));
                self.kind = SolverKind::Bitwuzla;
                Ok(())
            }
            _ => Err("SolverEngine::setSolver(): Solver not supported.".into()),
        }
    }

    /// Transfer ownership of `backend`; None is rejected before replacing the current one.
    pub fn set_custom_solver(
        &mut self,
        backend: Option<Box<dyn SolverInterface>>,
    ) -> Result<(), String> {
        let backend =
            backend.ok_or("SolverEngine::setCustomSolver(): custom solver cannot be null.")?;
        self.backend = Some(backend);
        self.kind = SolverKind::Custom;
        Ok(())
    }

    /// Return the selected backend name, or the native `n/a` for an invalid engine.
    pub fn name(&self) -> &str {
        self.backend.as_deref().map_or("n/a", SolverInterface::name)
    }

    /// Forward the fallback timeout, doing nothing for an invalid engine.
    pub fn set_timeout(&mut self, timeout: u32) {
        if let Some(b) = &mut self.backend {
            b.set_timeout(timeout);
        }
    }

    /// Forward the memory limit, doing nothing for an invalid engine.
    pub fn set_memory_limit(&mut self, limit: u32) {
        if let Some(b) = &mut self.backend {
            b.set_memory_limit(limit);
        }
    }

    /// Solve once; an invalid engine returns an empty map without touching output parameters.
    pub fn get_model(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Model, String> {
        match &self.backend {
            Some(b) => b.get_model(node, status, timeout, time),
            None => Ok(Model::new()),
        }
    }

    /// Enumerate models; an invalid engine leaves status/time unchanged and returns no models.
    pub fn get_models(
        &self,
        node: Option<&NodeHandle>,
        limit: u32,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Vec<Model>, String> {
        match &self.backend {
            Some(b) => b.get_models(node, limit, status, timeout, time),
            None => Ok(Vec::new()),
        }
    }

    /// Check satisfiability; an invalid engine returns false without validating the node.
    pub fn is_sat(
        &self,
        node: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<bool, String> {
        match &self.backend {
            Some(b) => b.is_sat(node, status, timeout, time),
            None => Ok(false),
        }
    }

    /// Evaluate through a built-in backend; custom/invalid engines retain Context's error.
    pub fn evaluate(&self, node: Option<&NodeHandle>) -> Result<BigUint, String> {
        #[cfg(feature = "z3")]
        if self.kind == SolverKind::Z3
            && let Some(b) = self
                .backend
                .as_deref()
                .and_then(|b| (b as &dyn Any).downcast_ref::<Z3Solver>())
        {
            return b.evaluate(node);
        }
        #[cfg(feature = "bitwuzla")]
        if self.kind == SolverKind::Bitwuzla
            && let Some(b) = self
                .backend
                .as_deref()
                .and_then(|b| (b as &dyn Any).downcast_ref::<BitwuzlaSolver>())
        {
            return b.evaluate(node);
        }
        let _ = node;
        Err(
            "Context::evaluateAstViaZ3(): Solver instance must be a SOLVER_Z3 or SOLVER_BITWUZLA."
                .into(),
        )
    }

    /// Simplify through Z3 and rebuild in the node's graph; other backend kinds are rejected.
    pub fn simplify(&self, node: Option<&NodeHandle>) -> Result<NodeHandle, String> {
        #[cfg(feature = "z3")]
        if self.kind == SolverKind::Z3
            && let Some(b) = self
                .backend
                .as_deref()
                .and_then(|b| (b as &dyn Any).downcast_ref::<Z3Solver>())
        {
            return b.simplify(node);
        }
        let _ = node;
        Err("Context::simplifyAstViaSolver(): Solver instance must be a SOLVER_Z3.".into())
    }
}
