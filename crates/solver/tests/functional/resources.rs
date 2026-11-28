//! Resource termination and recovery, characterized against the native resource probe.

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
#[test]
fn first_check_status_and_real_time_survive_resource_termination() {
    use ferriton_ast_foundation_core::{AstContext, ComparisonOp, LogicalOp, SymbolicRegistry};
    use ferriton_numeric_core::BinaryOp;
    use ferriton_solver_core::{SolverEngine, SolverKind, SolverStatus};
    use ferriton_symbolic_variable_core::VariableKind;
    use num_bigint::BigUint;
    use std::time::Instant;
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let x = AstContext::variable(
        &ast,
        registry
            .new_variable(VariableKind::Undefined, 0, 128, String::new())
            .unwrap(),
    )
    .unwrap();
    let y = AstContext::variable(
        &ast,
        registry
            .new_variable(VariableKind::Undefined, 0, 128, String::new())
            .unwrap(),
    )
    .unwrap();
    let product = AstContext::binary(&ast, BinaryOp::Mul, &x, &y).unwrap();
    let target = AstContext::bitvector(
        &ast,
        BigUint::parse_bytes(b"4951760154835678088235319297", 10).unwrap(),
        128,
    )
    .unwrap();
    let one = AstContext::bitvector(&ast, 1u8.into(), 128).unwrap();
    let hard = AstContext::logical_many(
        &ast,
        LogicalOp::And,
        &[
            AstContext::equal(&ast, &product, &target).unwrap(),
            AstContext::comparison(&ast, ComparisonOp::Ugt, &x, &one).unwrap(),
            AstContext::comparison(&ast, ComparisonOp::Ugt, &y, &one).unwrap(),
        ],
    )
    .unwrap();
    let easy = AstContext::equal(
        &ast,
        &x,
        &AstContext::bitvector(&ast, 42u8.into(), 128).unwrap(),
    )
    .unwrap();
    let kinds = vec![
        #[cfg(feature = "z3")]
        SolverKind::Z3,
        #[cfg(feature = "bitwuzla")]
        SolverKind::Bitwuzla,
    ];
    for kind in kinds {
        let mut solver = SolverEngine::new();
        solver.set_solver(kind).unwrap();
        solver.set_timeout(1);
        let mut status = SolverStatus::Unknown;
        let mut elapsed = u32::MAX;
        let wall = Instant::now();
        assert!(
            solver
                .get_model(Some(&hard), Some(&mut status), 0, Some(&mut elapsed))
                .unwrap()
                .is_empty()
        );
        assert_eq!(status, SolverStatus::Timeout);
        assert!(elapsed > 0 && u128::from(elapsed) <= wall.elapsed().as_millis());
        assert_eq!(
            solver
                .get_model(Some(&easy), Some(&mut status), 1000, None)
                .unwrap()[&0]
                .value(),
            &42u8.into()
        );
        assert_eq!(status, SolverStatus::Sat);
        solver.set_timeout(0);
        solver.set_memory_limit(1);
        let model = solver
            .get_model(Some(&easy), Some(&mut status), 0, Some(&mut elapsed))
            .unwrap();
        #[cfg(feature = "z3")]
        if kind == SolverKind::Z3 {
            assert!(model.is_empty());
            assert_eq!(status, SolverStatus::OutOfMemory);
        }
        #[cfg(all(feature = "bitwuzla", windows))]
        if kind == SolverKind::Bitwuzla {
            assert_eq!(model.len(), 1);
            assert_eq!(status, SolverStatus::Sat);
        }
        solver.set_solver(kind).unwrap();
        assert_eq!(
            solver
                .get_model(Some(&easy), Some(&mut status), 0, None)
                .unwrap()[&0]
                .value(),
            &42u8.into()
        );
        assert_eq!(status, SolverStatus::Sat);
    }
}
