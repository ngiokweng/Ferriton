//! Native-only ownership and output-parameter contracts absent from the Python facade.

use ferriton_ast_foundation_core::{AstContext, NodeHandle, SymbolicRegistry, VariableHandle};
use ferriton_solver_core::{
    Model, SolverEngine, SolverInterface, SolverKind, SolverModel, SolverStatus,
};
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn variable() -> VariableHandle {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    SymbolicRegistry::new(modes, ast)
        .new_variable(VariableKind::Undefined, 0, 64, "source".into())
        .unwrap()
}

struct Custom {
    events: Rc<RefCell<Vec<String>>>,
    variable: VariableHandle,
}
impl Drop for Custom {
    fn drop(&mut self) {
        self.events.borrow_mut().push("drop".into());
    }
}
impl SolverInterface for Custom {
    fn name(&self) -> &str {
        "custom-probe"
    }
    fn set_timeout(&mut self, n: u32) {
        self.events.borrow_mut().push(format!("timeout:{n}"));
    }
    fn set_memory_limit(&mut self, n: u32) {
        self.events.borrow_mut().push(format!("memory:{n}"));
    }
    fn get_model(
        &self,
        _: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Model, String> {
        self.events.borrow_mut().push(format!("model:{timeout}"));
        if let Some(status) = status {
            *status = SolverStatus::Sat;
        }
        if let Some(time) = time {
            *time = 7;
        }
        let entry = SolverModel::new(self.variable.clone(), 42u8.into());
        Ok(Model::from([(entry.id()?, entry)]))
    }
    fn get_models(
        &self,
        n: Option<&NodeHandle>,
        limit: u32,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<Vec<Model>, String> {
        self.events.borrow_mut().push(format!("models:{limit}"));
        if limit == 0 {
            Ok(Vec::new())
        } else {
            Ok(vec![self.get_model(n, status, timeout, time)?])
        }
    }
    fn is_sat(
        &self,
        _: Option<&NodeHandle>,
        status: Option<&mut SolverStatus>,
        timeout: u32,
        time: Option<&mut u32>,
    ) -> Result<bool, String> {
        self.events.borrow_mut().push(format!("sat:{timeout}"));
        if let Some(status) = status {
            *status = SolverStatus::Unknown;
        }
        if let Some(time) = time {
            *time = 11;
        }
        Ok(false)
    }
}

#[test]
fn model_copies_share_metadata_but_own_values() {
    let variable = variable();
    let original = SolverModel::new(variable.clone(), (BigUint::from(1u8) << 512usize) + 42u8);
    let copied = original.clone();
    let mut assigned = SolverModel::default();
    assert_eq!(assigned.value(), &BigUint::from(0u8));
    assigned.clone_from(&original);
    variable.borrow_mut().set_alias("changed".into());
    assert!(original == assigned);
    assert_eq!(copied.id().unwrap(), 0);
    assert_eq!(copied.size().unwrap(), 64);
    assert!(Rc::ptr_eq(&copied.variable().unwrap(), &variable));
    assert_eq!(copied.to_string(), "changed:64 = 0x2a");
}

#[test]
fn scalable_models_preserve_bits_above_the_legacy_512_bit_domain() {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let variable = SymbolicRegistry::new(modes, ast)
        .new_variable(VariableKind::Register, 1500, 2048, "sve input".into())
        .unwrap();
    let value: BigUint = (BigUint::from(1u32) << 1800) | BigUint::from(42u32);
    let model = SolverModel::new(variable.clone(), value.clone());
    assert_eq!(model.value(), &value);
    assert_eq!(model.size().unwrap(), 2048);
    let bounded = SolverModel::new(variable, value.clone() | (BigUint::from(1u32) << 2048));
    assert_eq!(bounded.value(), &value);
}

#[test]
fn custom_dispatch_preserves_outputs_and_drops_exactly_once() {
    let events = Rc::new(RefCell::new(Vec::new()));
    {
        let mut engine = SolverEngine::new();
        engine
            .set_custom_solver(Some(Box::new(Custom {
                events: events.clone(),
                variable: variable(),
            })))
            .unwrap();
        assert_eq!(engine.kind(), SolverKind::Custom);
        assert!(engine.is_valid());
        assert_eq!(engine.name(), "custom-probe");
        engine.set_timeout(17);
        engine.set_memory_limit(23);
        let mut status = SolverStatus::Unsat;
        let mut time = 99;
        let model = engine
            .get_model(None, Some(&mut status), 31, Some(&mut time))
            .unwrap();
        assert_eq!(model[&0].value(), &BigUint::from(42u8));
        assert_eq!((status, time), (SolverStatus::Sat, 7));
        assert!(
            engine
                .get_models(None, 0, Some(&mut status), 0, Some(&mut time))
                .unwrap()
                .is_empty()
        );
        assert_eq!((status, time), (SolverStatus::Sat, 7));
        assert!(
            !engine
                .is_sat(None, Some(&mut status), 9, Some(&mut time))
                .unwrap()
        );
        assert_eq!((status, time), (SolverStatus::Unknown, 11));
        assert_eq!(
            engine.set_solver_id(0).unwrap_err(),
            "SolverEngine::setSolver(): Solver not supported."
        );
        assert_eq!(
            engine.set_custom_solver(None).unwrap_err(),
            "SolverEngine::setCustomSolver(): custom solver cannot be null."
        );
        assert_eq!(engine.kind(), SolverKind::Custom);
        assert_eq!(events.borrow().iter().filter(|s| *s == "drop").count(), 0);
        #[cfg(feature = "z3")]
        engine.set_solver(SolverKind::Z3).unwrap();
    }
    assert_eq!(
        *events.borrow(),
        [
            "timeout:17",
            "memory:23",
            "model:31",
            "models:0",
            "sat:9",
            "drop"
        ]
    );
}

#[cfg(not(any(feature = "z3", feature = "bitwuzla")))]
#[test]
fn disabled_engine_does_not_touch_outputs_or_validate_nodes() {
    let mut engine = SolverEngine::new();
    assert_eq!(engine.kind(), SolverKind::Invalid);
    assert!(!engine.is_valid());
    assert_eq!(engine.name(), "n/a");
    assert_eq!(
        engine.instance().err().unwrap(),
        "SolverEngine::getSolver(): Solver undefined."
    );
    let mut status = SolverStatus::Timeout;
    let mut time = 99;
    assert!(
        engine
            .get_model(None, Some(&mut status), 0, Some(&mut time))
            .unwrap()
            .is_empty()
    );
    assert!(
        engine
            .get_models(None, 7, Some(&mut status), 0, Some(&mut time))
            .unwrap()
            .is_empty()
    );
    assert!(
        !engine
            .is_sat(None, Some(&mut status), 0, Some(&mut time))
            .unwrap()
    );
    engine.set_timeout(1);
    engine.set_memory_limit(1);
    assert_eq!((status, time), (SolverStatus::Timeout, 99));
}

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
#[test]
fn builtins_retain_null_validation_status_and_zero_limit() {
    let backends: Vec<(Box<dyn SolverInterface>, &str)> = vec![
        #[cfg(feature = "z3")]
        (
            Box::<ferriton_solver_core::Z3Solver>::default(),
            "Z3Solver::getModels(): node cannot be null.",
        ),
        #[cfg(feature = "bitwuzla")]
        (
            Box::<ferriton_solver_core::BitwuzlaSolver>::default(),
            "BitwuzlaSolver::getModels(): Node cannot be null.",
        ),
    ];
    let ast = AstContext::shared(AstContext::default_modes());
    let one = AstContext::bitvector(&ast, 1u8.into(), 8).unwrap();
    let truth = AstContext::equal(&ast, &one, &one).unwrap();
    for (backend, error) in backends {
        assert_eq!(backend.get_model(None, None, 0, None).err().unwrap(), error);
        assert_eq!(
            backend.get_models(None, 0, None, 0, None).err().unwrap(),
            error
        );
        let mut status = SolverStatus::Unknown;
        let mut time = u32::MAX;
        assert!(
            backend
                .get_models(Some(&truth), 0, Some(&mut status), 0, Some(&mut time))
                .unwrap()
                .is_empty()
        );
        assert_eq!(status, SolverStatus::Sat);
        assert_ne!(time, u32::MAX);
        assert!(
            backend
                .get_models(Some(&truth), 5, None, 0, None)
                .unwrap()
                .is_empty()
        );
        assert!(backend.is_sat(Some(&truth), None, 0, None).unwrap());
    }
}

#[cfg(feature = "z3")]
#[test]
fn custom_selection_keeps_context_conversion_restrictions() {
    let mut engine = SolverEngine::new();
    engine
        .set_custom_solver(Some(Box::<ferriton_solver_core::Z3Solver>::default()))
        .unwrap();
    assert_eq!(engine.kind(), SolverKind::Custom);
    assert_eq!(
        engine.evaluate(None).unwrap_err(),
        "Context::evaluateAstViaZ3(): Solver instance must be a SOLVER_Z3 or SOLVER_BITWUZLA."
    );
    assert_eq!(
        engine.simplify(None).err().unwrap(),
        "Context::simplifyAstViaSolver(): Solver instance must be a SOLVER_Z3."
    );
}

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
#[test]
fn native_integer_root_evaluation_retains_backend_specific_behavior() {
    let ast = AstContext::shared(AstContext::default_modes());
    let integer = AstContext::integer(&ast, 123u8.into());
    #[cfg(feature = "z3")]
    assert_eq!(
        ferriton_solver_core::Z3Solver::default()
            .evaluate(Some(&integer))
            .unwrap(),
        123u8.into()
    );
    #[cfg(feature = "bitwuzla")]
    assert_eq!(
        ferriton_solver_core::BitwuzlaSolver::default()
            .evaluate(Some(&integer))
            .unwrap_err(),
        "bitwuzla: error:  invalid call to 'bitwuzla_term_t* bitwuzla_get_value(Bitwuzla*, BitwuzlaTerm)', invalid term\n"
    );
}
