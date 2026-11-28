//! Solver integration with reusable Context state, callbacks, and ARM execution.

use ferriton_arm_context_core::{Architecture, ArmContext};
#[cfg(any(feature = "z3", feature = "bitwuzla"))]
use ferriton_arm_context_core::{SolverKind, SolverStatus};
#[cfg(any(feature = "z3", feature = "bitwuzla"))]
use ferriton_ast_foundation_core::{AstContext, NodeHandle};

const GUARD: &str =
    "Context::checkSolver(): Solver engine is undefined, you should define an architecture first.";

#[test]
fn missing_solver_guard_precedes_node_and_backend_validation() {
    let mut ctx = ArmContext::new();
    assert_eq!(ctx.get_solver().unwrap_err(), GUARD);
    assert_eq!(ctx.is_solver_valid().unwrap_err(), GUARD);
    assert_eq!(ctx.set_solver_id(99).unwrap_err(), GUARD);
    assert_eq!(ctx.set_custom_solver(None).unwrap_err(), GUARD);
    assert_eq!(ctx.get_model(None, None, 0, None).err().unwrap(), GUARD);
    assert_eq!(ctx.is_sat(None, None, 0, None).unwrap_err(), GUARD);
    assert_eq!(ctx.evaluate_ast_via_solver(None).unwrap_err(), GUARD);
    assert_eq!(ctx.simplify_ast_via_solver(None).err().unwrap(), GUARD);
    assert_eq!(ctx.set_solver_timeout(1).unwrap_err(), GUARD);
    assert_eq!(ctx.set_solver_memory_limit(1).unwrap_err(), GUARD);
    ctx.set_architecture(Architecture::Aarch64);
    ctx.remove_engines();
    assert_eq!(ctx.get_solver().unwrap_err(), GUARD);
    ctx.init_engines().unwrap();
    assert!(ctx.get_solver().is_ok());
}

#[test]
fn context_lifecycle_releases_current_and_displaced_custom_owners() {
    use ferriton_arm_context_core::{Model, SolverInterface, SolverStatus};
    use ferriton_ast_foundation_core::NodeHandle;
    use std::{cell::Cell, rc::Rc};
    struct Backend(Rc<Cell<usize>>);
    impl Drop for Backend {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    impl SolverInterface for Backend {
        fn name(&self) -> &str {
            "lifetime"
        }
        fn set_timeout(&mut self, _: u32) {}
        fn set_memory_limit(&mut self, _: u32) {}
        fn get_model(
            &self,
            _: Option<&NodeHandle>,
            _: Option<&mut SolverStatus>,
            _: u32,
            _: Option<&mut u32>,
        ) -> Result<Model, String> {
            Ok(Model::new())
        }
        fn get_models(
            &self,
            _: Option<&NodeHandle>,
            _: u32,
            _: Option<&mut SolverStatus>,
            _: u32,
            _: Option<&mut u32>,
        ) -> Result<Vec<Model>, String> {
            Ok(Vec::new())
        }
        fn is_sat(
            &self,
            _: Option<&NodeHandle>,
            _: Option<&mut SolverStatus>,
            _: u32,
            _: Option<&mut u32>,
        ) -> Result<bool, String> {
            Ok(false)
        }
    }
    let drops = Rc::new(Cell::new(0));
    {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(Architecture::Aarch64);
        ctx.set_custom_solver(Some(Box::new(Backend(drops.clone()))))
            .unwrap();
        ctx.init_engines().unwrap();
        assert_eq!(drops.get(), 0);
        ctx.set_custom_solver(Some(Box::new(Backend(drops.clone()))))
            .unwrap();
        ctx.remove_engines();
        assert_eq!(drops.get(), 1);
        ctx.init_engines().unwrap();
        ctx.set_custom_solver(Some(Box::new(Backend(drops.clone()))))
            .unwrap();
        ctx.reset();
        assert_eq!(drops.get(), 2);
    }
    assert_eq!(drops.get(), 3);
}

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
fn constraint(ctx: &mut ArmContext) -> NodeHandle {
    let ast = ctx.ast_context();
    let var = ctx.new_symbolic_variable(16, "input".into()).unwrap();
    let node = AstContext::variable(&ast, var).unwrap();
    AstContext::equal(
        &ast,
        &node,
        &AstContext::bitvector(&ast, 0xcc99u32.into(), 16).unwrap(),
    )
    .unwrap()
}

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
#[test]
fn selection_reset_and_architecture_changes_reset_backend_ownership() {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let default = ctx.get_solver().unwrap();
    #[cfg(feature = "bitwuzla")]
    ctx.set_solver(SolverKind::Bitwuzla).unwrap();
    let node = constraint(&mut ctx);
    let mut status = SolverStatus::Unknown;
    assert_eq!(
        ctx.get_model(Some(&node), Some(&mut status), 0, None)
            .unwrap()[&0]
            .value(),
        &0xcc99u32.into()
    );
    assert_eq!(status, SolverStatus::Sat);
    assert!(ctx.set_solver_id(99).is_err());
    ctx.reset();
    assert_eq!(ctx.get_solver().unwrap(), default);
    ctx.set_architecture(Architecture::Arm32);
    assert_eq!(ctx.get_solver().unwrap(), default);
    ctx.remove_engines();
    assert_eq!(ctx.get_solver().unwrap_err(), GUARD);
    ctx.init_engines().unwrap();
    assert_eq!(ctx.get_solver().unwrap(), default);
}

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
#[test]
fn scoped_symbolic_callback_queries_the_owner_solver() {
    use ferriton_arm_context_core::CallbackId;
    use std::{cell::Cell, rc::Rc};
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let called = Rc::new(Cell::new(false));
    let flag = called.clone();
    let predicate = constraint(&mut ctx);
    ctx.on_symbolic_simplification(CallbackId(71), move |scope, node| {
        assert!(scope.is_solver_valid()?);
        assert!(scope.is_sat(Some(&predicate), None, 0, None)?);
        assert_eq!(
            scope.get_model(Some(&predicate), None, 0, None)?[&0].value(),
            &0xcc99u32.into()
        );
        flag.set(true);
        Ok(node.cloned())
    });
    let input = AstContext::bitvector(&ctx.ast_context(), 1u8.into(), 8).unwrap();
    assert!(ctx.simplify(Some(&input)).unwrap().ptr_eq(&input));
    assert!(called.get());
}

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
#[test]
fn arm_execution_models_feed_back_into_the_shared_input_graph() {
    use ferriton_arm_context_core::ExecutionFault;
    use ferriton_ast_foundation_core::Instruction;
    use std::{cell::RefCell, rc::Rc};
    let kinds = vec![
        #[cfg(feature = "z3")]
        SolverKind::Z3,
        #[cfg(feature = "bitwuzla")]
        SolverKind::Bitwuzla,
    ];
    for kind in kinds {
        for (arch, thumb, reg0, reg1, opcode) in [
            (
                Architecture::Aarch64,
                false,
                "w0",
                "w1",
                vec![0x00, 0x00, 0x01, 0x4a],
            ),
            (
                Architecture::Arm32,
                false,
                "r0",
                "r1",
                vec![0x01, 0x00, 0x20, 0xe0],
            ),
            (Architecture::Arm32, true, "r0", "r1", vec![0x48, 0x40]),
        ] {
            let mut ctx = ArmContext::new();
            ctx.set_architecture(arch);
            ctx.set_thumb(thumb);
            ctx.set_solver(kind).unwrap();
            let left = ctx.register(reg0).unwrap();
            let right = ctx.register(reg1).unwrap();
            ctx.write_register(&right, &0x1234u32.into(), false)
                .unwrap();
            let input = ctx.symbolize_register(&left, "guest input".into()).unwrap();
            let mut instruction = Instruction::default();
            instruction.set_opcode(&opcode).unwrap();
            instruction.set_address(0x4000);
            let instruction = Rc::new(RefCell::new(instruction));
            assert_eq!(
                ctx.processing(&instruction).unwrap(),
                ExecutionFault::NoFault
            );
            let output = ctx.register_ast(&left).unwrap();
            let target = AstContext::bitvector(&ctx.ast_context(), 0xdeadu32.into(), 32).unwrap();
            let predicate = AstContext::equal(&ctx.ast_context(), &output, &target).unwrap();
            ctx.push_path_constraint(&predicate, "solver target".into())
                .unwrap();
            let path = ctx.path_predicate().unwrap();
            let model = ctx.get_model(Some(&path), None, 0, None).unwrap();
            assert_eq!(model[&input.borrow().get_id()].value(), &0xcc99u32.into());
            ctx.set_concrete_variable_value(
                &input,
                model[&input.borrow().get_id()].value().clone(),
            )
            .unwrap();
            assert_eq!(
                ctx.evaluate_ast_via_solver(Some(&output)).unwrap(),
                0xdeadu32.into()
            );
            let contradiction = AstContext::lnot(&ctx.ast_context(), &predicate).unwrap();
            ctx.push_path_constraint(&contradiction, "unreachable".into())
                .unwrap();
            let path = ctx.path_predicate().unwrap();
            let mut status = SolverStatus::Unknown;
            assert!(!ctx.is_sat(Some(&path), Some(&mut status), 0, None).unwrap());
            assert_eq!(status, SolverStatus::Unsat);
        }
    }
}

#[cfg(feature = "z3")]
#[test]
fn solver_simplification_preserves_shared_variable_identity() {
    use ferriton_numeric_core::BinaryOp;
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let ast = ctx.ast_context();
    let variable = ctx.new_symbolic_variable(16, "shared".into()).unwrap();
    let node = AstContext::variable(&ast, variable.clone()).unwrap();
    let expression = AstContext::binary(
        &ast,
        BinaryOp::Add,
        &node,
        &AstContext::bitvector(&ast, 0u8.into(), 16).unwrap(),
    )
    .unwrap();
    assert!(
        ctx.simplify_with_solver(Some(&expression), true)
            .unwrap()
            .ptr_eq(&node)
    );
    ctx.set_concrete_variable_value(&variable, 19u8.into())
        .unwrap();
    assert_eq!(
        ctx.evaluate_ast_via_solver(Some(&expression)).unwrap(),
        19u8.into()
    );
}
