use ferriton_ast_foundation_core::{AstContext, SymbolicRegistry};
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use std::rc::Rc;

#[test]
fn weak_registry_copies_keep_independent_entries_and_counters() {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let variable = registry
        .new_variable(VariableKind::Undefined, 0, 8, "live".into())
        .unwrap();
    let node = AstContext::variable(&context, variable.clone()).unwrap();
    let expression = registry
        .new_expression(Some(&node), 2, String::new())
        .unwrap();
    let mut copy = registry.clone();
    let snapshot = copy.expressions();

    drop(variable);
    drop(node);
    drop(expression);
    assert!(registry.expression_exists(0));
    assert!(copy.variable_by_name("live").is_ok());
    drop(snapshot);

    assert!(
        registry
            .expression(0)
            .err()
            .unwrap()
            .ends_with("not available anymore")
    );
    assert!(
        registry
            .expression(0)
            .err()
            .unwrap()
            .ends_with("id not found")
    );
    assert!(
        copy.expression(0)
            .err()
            .unwrap()
            .ends_with("not available anymore")
    );
    assert!(registry.variables().is_empty());
    assert!(
        copy.variable(0)
            .err()
            .unwrap()
            .ends_with("variable is dead.")
    );
    assert!(
        copy.new_variable(VariableKind::Undefined, 0, 0, String::new())
            .is_err()
    );
    let copied = copy
        .new_variable(VariableKind::Undefined, 0, 8, String::new())
        .unwrap();
    let original = registry
        .new_variable(VariableKind::Undefined, 0, 8, String::new())
        .unwrap();
    assert_eq!(
        (original.borrow().get_id(), copied.borrow().get_id()),
        (1, 2)
    );
}

#[test]
fn typed_queries_keep_identity_and_membership_for_unordered_results() {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let canonical = registry
        .new_variable(VariableKind::Undefined, 0, 8, "shared".into())
        .unwrap();
    let alias = registry
        .new_variable(VariableKind::Undefined, 0, 8, "shared".into())
        .unwrap();
    let collision = registry
        .new_variable(VariableKind::Undefined, 0, 8, "SymVar_0".into())
        .unwrap();
    let found = registry.variable_by_name("shared").unwrap();
    assert!(Rc::ptr_eq(&found, &canonical) || Rc::ptr_eq(&found, &alias));
    let found = registry.variable_by_name("SymVar_0").unwrap();
    assert!(Rc::ptr_eq(&found, &canonical) || Rc::ptr_eq(&found, &collision));

    let node = AstContext::bitvector(&context, BigUint::from(7u8), 8).unwrap();
    let a = registry
        .new_expression(Some(&node), 2, String::new())
        .unwrap();
    let dead = registry
        .new_expression(Some(&node), 2, String::new())
        .unwrap();
    let c = registry
        .new_expression(Some(&node), 2, String::new())
        .unwrap();
    a.set_tainted(true);
    c.set_tainted(true);
    drop(dead);
    let mut ids: Vec<_> = registry
        .tainted_expressions()
        .iter()
        .map(|expr| expr.id())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [0, 2]);
    assert!(
        registry
            .expression(1)
            .err()
            .unwrap()
            .ends_with("id not found")
    );
}
