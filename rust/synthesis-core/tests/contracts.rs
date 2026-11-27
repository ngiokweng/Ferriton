//! Native-only result, allocator, table, error and feature contracts.

use ferriton_ast_foundation_core::{AstContext, NodeHandle, NodeType, SymbolicRegistry};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use ferriton_symbolic_variable_core::VariableKind;
use ferriton_synthesis_core::{OpEncoding, OracleTables, SynthesisResult, Synthesizer};
use std::sync::{Arc, RwLock};

fn registry() -> SymbolicRegistry {
    let modes = AstContext::default_modes();
    SymbolicRegistry::new(modes.clone(), AstContext::shared(modes))
}
fn variable(registry: &mut SymbolicRegistry, width: u32) -> NodeHandle {
    let ast = AstContext::shared(AstContext::default_modes());
    let var = registry
        .new_variable(VariableKind::Undefined, 0, width, "x".into())
        .unwrap();
    AstContext::variable(&ast, var).unwrap()
}
fn expanded(x: &NodeHandle) -> NodeHandle {
    AstContext::binary(
        &x.context(),
        BinaryOp::Add,
        x,
        &AstContext::bitvector(&x.context(), 0u8.into(), x.bitvector_size()).unwrap(),
    )
    .unwrap()
}

#[test]
fn result_copy_retains_graphs_and_independent_scalars() {
    let mut registry = registry();
    let node = variable(&mut registry, 8);
    let mut original = SynthesisResult::default();
    assert!(!original.successful());
    assert!(original.input().is_none() && original.output().is_none());
    assert_eq!(original.time(), 0);
    original.set_input(Some(node.clone()));
    original.set_output(Some(node.clone()));
    original.set_time(73);
    original.set_success(true);
    let copy = original.clone();
    original.set_time(9);
    original.set_success(false);
    original.set_output(None);
    assert_eq!(copy.time(), 73);
    assert!(copy.successful());
    assert!(copy.input().unwrap().ptr_eq(&node));
    assert!(copy.output().unwrap().ptr_eq(&node));
    node.symbolic_variable()
        .unwrap()
        .borrow_mut()
        .set_alias("changed".into());
    assert_eq!(
        copy.output()
            .unwrap()
            .symbolic_variable()
            .unwrap()
            .borrow()
            .get_alias(),
        "changed"
    );
}

#[test]
fn persistent_engine_reuses_subexpression_ids_and_failed_output_is_null() {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let vars: Vec<_> = (0..3)
        .map(|_| {
            registry
                .new_variable(VariableKind::Undefined, 0, 8, String::new())
                .unwrap()
        })
        .collect();
    let nodes: Vec<_> = vars
        .iter()
        .map(|v| AstContext::variable(&ast, v.clone()).unwrap())
        .collect();
    let op = |op, a: &NodeHandle, b: &NodeHandle| AstContext::binary(&ast, op, a, b).unwrap();
    let not = |n: &NodeHandle| AstContext::unary(&ast, UnaryOp::Not, n).unwrap();
    let xor = op(
        BinaryOp::Or,
        &op(BinaryOp::And, &nodes[0], &not(&nodes[1])),
        &op(BinaryOp::And, &not(&nodes[0]), &nodes[1]),
    );
    let input = op(BinaryOp::Add, &xor, &nodes[2]);
    let mut engine = Synthesizer::new(&mut registry);
    let first = engine.synthesize_with(&input, false, true, false).unwrap();
    let second = engine.synthesize_with(&input, false, true, false).unwrap();
    assert!(first.successful() && second.successful());
    assert!(first.input().unwrap().ptr_eq(&input));
    assert!(!first.output().unwrap().ptr_eq(&input));
    assert!(first.output().unwrap().equal_to(&second.output().unwrap()));
    drop(engine);
    assert_eq!(
        registry
            .new_variable(VariableKind::Undefined, 0, 8, String::new())
            .unwrap()
            .borrow()
            .get_id(),
        4
    );
    let no_match = AstContext::bitvector(&ast, 42u8.into(), 8).unwrap();
    let failed = Synthesizer::new(&mut registry)
        .synthesize(&no_match)
        .unwrap();
    assert!(!failed.successful() && failed.output().is_none());
    assert!(failed.input().unwrap().ptr_eq(&no_match));
}

#[test]
fn mutable_unary_table_error_preserves_native_injected_value() {
    let mut registry = registry();
    let node = variable(&mut registry, 8);
    let input = AstContext::unary(&node.context(), UnaryOp::Neg, &expanded(&node)).unwrap();
    let mut tables = OracleTables::default();
    assert_eq!(
        tables.unary.keys().copied().collect::<Vec<_>>(),
        vec![5, 31, 41]
    );
    let samples = tables.unary[&31];
    tables.unary.clear();
    tables.unary.insert(191, samples);
    let mut engine = Synthesizer::with_tables(&mut registry, Arc::new(RwLock::new(tables)));
    let error = match engine.synthesize_with(&input, false, false, false) {
        Ok(_) => panic!("Invalid oracle must fail"),
        Err(error) => error,
    };
    assert_eq!(
        error,
        "Synthesizer::unaryOperatorSynthesis(): Invalid type of operator."
    );
    assert_eq!(node.evaluate(), 130u8.into());
}

#[test]
fn mutable_binary_table_error_preserves_both_injected_values() {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let mut make = || {
        AstContext::variable(
            &ast,
            registry
                .new_variable(VariableKind::Undefined, 0, 8, String::new())
                .unwrap(),
        )
        .unwrap()
    };
    let x = make();
    let y = make();
    let input = AstContext::binary(&ast, BinaryOp::Add, &expanded(&x), &y).unwrap();
    let mut tables = OracleTables::default();
    let samples = tables.binary[&7];
    tables.binary.clear();
    tables.binary.insert(191, samples);
    let mut engine = Synthesizer::with_tables(&mut registry, Arc::new(RwLock::new(tables)));
    let error = match engine.synthesize_with(&input, false, false, false) {
        Ok(_) => panic!("Invalid oracle must fail"),
        Err(error) => error,
    };
    assert_eq!(
        error,
        "Synthesizer::binaryOperatorSynthesis(): Invalid type of operator."
    );
    assert_eq!(x.evaluate(), samples[36].x.into());
    assert_eq!(y.evaluate(), samples[36].y.into());
}

#[test]
fn constant_pass_obeys_z3_compile_feature_and_restores_shared_values() {
    let mut registry = registry();
    let node = variable(&mut registry, 8);
    AstContext::update_variable(&node.context(), "SymVar_0", 18u8.into()).unwrap();
    let not = AstContext::unary(&node.context(), UnaryOp::Not, &node).unwrap();
    let input = AstContext::unary(&node.context(), UnaryOp::Neg, &not).unwrap();
    let result = Synthesizer::new(&mut registry).synthesize(&input).unwrap();
    assert_eq!(result.successful(), cfg!(feature = "z3"));
    assert_eq!(node.evaluate(), 18u8.into());
    if let Some(output) = result.output() {
        assert_eq!(output.node_type(), NodeType::Add);
        assert_eq!(output.evaluate(), 19u8.into());
    }
}

#[test]
fn encoding_metadata_uses_native_object_identity_ordering() {
    let a = OpEncoding::new([7, 23], vec![0, 1, 0]).unwrap();
    let b = a.clone();
    assert!(!a.identity_less_than(&a));
    assert_ne!(a.identity_less_than(&b), b.identity_less_than(&a));
    assert_eq!(a.ops, b.ops);
    assert_eq!(a.vars, b.vars);
    assert!(OpEncoding::new([7, 23], vec![0, 1]).is_err());
}
