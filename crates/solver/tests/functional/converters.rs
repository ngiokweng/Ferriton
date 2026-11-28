//! Public backend AST exchange, ownership and converter reuse beyond Solver queries.

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
use ferriton_ast_foundation_core::{
    AstContext, ContextHandle, NodeHandle, SymbolicRegistry, VariableHandle,
};
#[cfg(any(feature = "z3", feature = "bitwuzla"))]
use ferriton_symbolic_variable_core::VariableKind;

#[cfg(any(feature = "z3", feature = "bitwuzla"))]
fn graph() -> (ContextHandle, SymbolicRegistry, VariableHandle, NodeHandle) {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let variable = registry
        .new_variable(VariableKind::Undefined, 0, 8, "input".into())
        .unwrap();
    let node = AstContext::variable(&context, variable.clone()).unwrap();
    registry
        .set_concrete_variable_value(&variable, 42u8.into())
        .unwrap();
    (context, registry, variable, node)
}

#[cfg(feature = "z3")]
#[test]
fn z3_terms_compose_with_backend_and_retain_ownership_after_converter_drop() {
    use ferriton_solver_core::{
        TritonToZ3,
        z3::{SatResult, Solver, ast::BV},
    };
    let (_, _, variable, node) = graph();
    let term = {
        let mut converter = TritonToZ3::new(false);
        let term = converter.convert(&node).unwrap().as_bv().unwrap();
        converter.convert(&node).unwrap();
        assert_eq!(converter.variables.len(), 1);
        assert!(std::rc::Rc::ptr_eq(
            &converter.variables["SymVar_0"],
            &variable
        ));
        variable.borrow_mut().set_alias("updated".into());
        assert_eq!(
            converter.variables["SymVar_0"].borrow().get_alias(),
            "updated"
        );
        term
    };
    let solver = Solver::new();
    solver.assert(term.bvadd(BV::from_u64(1, 8)).eq(BV::from_u64(8, 8)));
    assert_eq!(solver.check(), SatResult::Sat);
    assert_eq!(
        solver
            .get_model()
            .unwrap()
            .eval(&term, true)
            .unwrap()
            .as_u64(),
        Some(7)
    );
}

#[cfg(feature = "z3")]
#[test]
fn z3_default_evaluation_tracks_updates_and_records_variable_metadata() {
    use ferriton_solver_core::TritonToZ3;
    let (_, registry, variable, node) = graph();
    let mut converter = TritonToZ3::default();
    assert_eq!(
        converter.convert(&node).unwrap().as_bv().unwrap().as_u64(),
        Some(42)
    );
    registry
        .set_concrete_variable_value(&variable, 7u8.into())
        .unwrap();
    assert_eq!(
        converter.convert(&node).unwrap().as_bv().unwrap().as_u64(),
        Some(7)
    );
    assert_eq!(converter.variables.len(), 1);
}

#[cfg(feature = "z3")]
#[test]
fn z3_mutable_symbol_inventory_and_error_state_follow_native_local_results() {
    use ferriton_solver_core::TritonToZ3;
    let (context, _, _, node) = graph();
    let text = AstContext::string(&context, "name".into());
    let mut converter = TritonToZ3::new(false);
    assert_eq!(
        converter.convert(&text).unwrap_err(),
        "TritonToZ3::do_convert(): [STRING_NODE] Symbols not found."
    );
    converter.symbols.insert("name".into(), node.clone());
    assert_eq!(converter.convert(&text).unwrap_err(), "unordered_map::at");
    assert_eq!(converter.symbols["name"].identity(), node.identity());
    converter.convert(&node).unwrap();
    assert_eq!(converter.variables.len(), 1);
    assert_eq!(converter.convert(&text).unwrap_err(), "unordered_map::at");
    assert_eq!(converter.variables.len(), 1);
}

#[cfg(feature = "z3")]
#[test]
fn byte_symbol_inventory_keeps_invalid_utf8_distinct_without_decode_errors() {
    use ferriton_solver_core::TritonToZ3;
    let (context, _, _, node) = graph();
    let text = AstContext::string_bytes(&context, vec![255, 0, 128]);
    let mut converter = TritonToZ3::new(false);
    assert_eq!(
        converter.convert(&text).unwrap_err(),
        "TritonToZ3::do_convert(): [STRING_NODE] Symbols not found."
    );
    converter.set_symbol_bytes(vec![255, 0, 128], node.clone());
    assert_eq!(
        converter.symbols_bytes()[&vec![255, 0, 128]].identity(),
        node.identity()
    );
    assert_eq!(converter.convert(&text).unwrap_err(), "unordered_map::at");
    assert!(!converter.symbols.contains_key("�\0�"));
    assert!(converter.remove_symbol_bytes(&[255, 0, 128]).is_some());
    assert_eq!(
        converter.convert(&text).unwrap_err(),
        "TritonToZ3::do_convert(): [STRING_NODE] Symbols not found."
    );
}

#[cfg(feature = "bitwuzla")]
#[test]
fn bitwuzla_invalid_utf8_string_reports_native_unbound_symbol_error() {
    use ferriton_solver_core::TritonToBitwuzla;
    let (context, _, _, _) = graph();
    let text = AstContext::string_bytes(&context, vec![255, 0, 128]);
    let manager = ferriton_solver_core::bitwuzla::TermManager::new();
    let mut converter = TritonToBitwuzla::new(&manager, false);
    assert_eq!(
        converter.convert(&text).unwrap_err(),
        "TritonToBitwuzla::translate(): [STRING_NODE] Symbols not found."
    );
}

#[cfg(feature = "z3")]
#[test]
fn reverse_z3_reuses_known_variable_owner_and_builds_external_operations() {
    use ferriton_solver_core::{
        Z3ToTriton,
        z3::{
            DeclKind,
            ast::{Ast, BV, Dynamic},
        },
    };
    let (context, registry, _, node) = graph();
    let reverse = Z3ToTriton::new(context);
    let known = Dynamic::from_ast(&BV::new_const("SymVar_0", 8));
    assert_eq!(reverse.convert(&known).unwrap().identity(), node.identity());
    let term = BV::new_const("SymVar_0", 8).bvadd(BV::from_u64(3, 8));
    let result = reverse.convert(&term.into()).unwrap();
    assert_eq!(result.evaluate(), 45u8.into());
    assert_eq!(
        result.children()[0].as_ref().unwrap().identity(),
        node.identity()
    );
    let unknown = reverse
        .convert(&BV::new_const("external_name", 8).into())
        .unwrap();
    assert_eq!(unknown.string_value().unwrap(), "external_name");
    drop(registry);
    drop(node);
    assert_eq!(result.evaluate(), 45u8.into());
    assert_eq!(known.decl().kind(), DeclKind::Uninterpreted);
}

#[cfg(feature = "z3")]
#[test]
fn reverse_z3_rejects_native_unsupported_forms_and_zero_arity_logic() {
    use ferriton_solver_core::{
        Z3ToTriton,
        z3::ast::{BV, Bool, Int, forall_const},
    };
    let (context, _, _, _) = graph();
    let reverse = Z3ToTriton::new(context);
    assert_eq!(
        reverse
            .convert(&Bool::and::<Bool>(&[]).into())
            .err()
            .unwrap(),
        "Z3ToTriton::visit(): Z3_OP_AND must contain at least two arguments."
    );
    let term = BV::new_const("bound", 8);
    let quantifier = forall_const(&[&term], &[], &term.eq(&term));
    assert_eq!(
        reverse.convert(&quantifier.into()).err().unwrap(),
        "Z3ToTriton::visit(): Quantifier not supported yet."
    );
    assert!(
        reverse
            .convert(&Int::from_i64(1).into())
            .err()
            .unwrap()
            .starts_with("Z3ToTriton::visit(): '")
    );
}

#[cfg(feature = "z3")]
#[test]
fn z3_simplify_keeps_existing_backend_terms_and_reloads_graph_owners() {
    use ferriton_numeric_core::BinaryOp;
    use ferriton_solver_core::{SolverInterface, TritonToZ3, Z3Solver, z3};

    let (context, registry, variable, node) = graph();
    let mut converter = TritonToZ3::new(false);
    let retained = converter.convert(&node).unwrap().as_bv().unwrap();
    let backend_context = z3::Context::thread_local();
    let zero = AstContext::bitvector(&context, 0u8.into(), 8).unwrap();
    let sum = AstContext::binary(&context, BinaryOp::Add, &node, &zero).unwrap();
    let mut solver = Z3Solver::default();
    // Native simplify ignores query-only resource limits.
    solver.set_timeout(1);
    solver.set_memory_limit(1);
    let simplified = solver.simplify(Some(&sum)).unwrap();
    assert!(std::rc::Rc::ptr_eq(
        &simplified.symbolic_variable().unwrap(),
        &variable,
    ));
    assert_eq!(simplified.evaluate(), 42u8.into());
    assert_eq!(z3::Context::thread_local(), backend_context);
    assert_eq!(
        converter.convert(&simplified).unwrap().as_bv().unwrap(),
        retained
    );
    registry
        .set_concrete_variable_value(&variable, 7u8.into())
        .unwrap();
    assert_eq!(solver.simplify(Some(&sum)).unwrap().evaluate(), 7u8.into());

    // An unrelated Ferriton graph may reuse the same native variable name.
    // Reconstruction must select that graph's owner on every call.
    let (_, _, other_variable, other_node) = graph();
    let other = solver.simplify(Some(&other_node)).unwrap();
    assert!(std::rc::Rc::ptr_eq(
        &other.symbolic_variable().unwrap(),
        &other_variable,
    ));
    assert!(!std::rc::Rc::ptr_eq(&variable, &other_variable));
}

#[cfg(feature = "bitwuzla")]
#[test]
fn bitwuzla_terms_compose_and_metadata_sorts_survive_reuse() {
    use ferriton_solver_core::{
        TritonToBitwuzla,
        bitwuzla::{Bitwuzla, Kind, Options, SatResult, TermManager},
    };
    let (_, _, variable, node) = graph();
    let manager = TermManager::new();
    let mut converter = TritonToBitwuzla::new(&manager, false);
    let term = converter.convert(&node).unwrap().unwrap();
    assert_eq!(converter.convert(&node).unwrap(), Some(term.clone()));
    assert_eq!(converter.variables().len(), 1);
    assert!(std::rc::Rc::ptr_eq(&converter.variables()[0].1, &variable));
    assert_eq!(converter.bitvector_sorts()[&8].bv_size(), 8);
    variable.borrow_mut().set_alias("changed".into());
    assert_eq!(converter.variables()[0].1.borrow().get_alias(), "changed");
    let literal = manager.mk_bv_value_u64(&converter.bitvector_sorts()[&8], 7);
    let equality = manager.mk_term(Kind::Equal, &[term.clone(), literal], &[]);
    let mut solver = Bitwuzla::new(converter.term_manager(), &Options::new()).unwrap();
    solver.assert_formula(&equality);
    assert_eq!(solver.check_sat().unwrap(), SatResult::Sat);
    drop(converter);
    assert_eq!(term.symbol().as_deref(), Some("SymVar_0"));
}

#[cfg(feature = "bitwuzla")]
#[test]
fn bitwuzla_evaluation_recomputes_values_and_preserves_null_metadata_result() {
    use ferriton_solver_core::{TritonToBitwuzla, bitwuzla::TermManager};
    let (context, registry, variable, node) = graph();
    let manager = TermManager::new();
    let mut converter = TritonToBitwuzla::new(&manager, true);
    assert_eq!(
        converter.convert(&node).unwrap().unwrap().value_str(10),
        "42"
    );
    registry
        .set_concrete_variable_value(&variable, 7u8.into())
        .unwrap();
    assert_eq!(
        converter.convert(&node).unwrap().unwrap().value_str(10),
        "7"
    );
    assert!(converter.variables().is_empty());
    assert_eq!(converter.bitvector_sorts().len(), 1);
    assert_eq!(
        converter
            .convert(&AstContext::integer(&context, 9u8.into()))
            .unwrap(),
        None
    );
    let bad = AstContext::string(&context, "unbound".into());
    assert_eq!(
        converter.convert(&bad).unwrap_err(),
        "TritonToBitwuzla::translate(): [STRING_NODE] Symbols not found."
    );
    assert_eq!(
        converter.convert(&node).unwrap().unwrap().value_str(10),
        "7"
    );
}
