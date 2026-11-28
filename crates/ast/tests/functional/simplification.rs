//! Typed regression tests for the direct callback-supplied simplification worklist.

use ferriton_ast_foundation_core::{AstContext, NodeHandle, SymbolicRegistry, simplify_ast_with};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use num_bigint::BigUint;

fn child(parent: &NodeHandle, index: usize) -> Result<NodeHandle, String> {
    parent
        .children()
        .get(index)
        .and_then(Clone::clone)
        .ok_or("missing child".into())
}

#[test]
fn disabled_callbacks_preserve_exact_root_and_null_validation() -> Result<(), String> {
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let registry = SymbolicRegistry::new(modes, ast.clone());
    let root = AstContext::bitvector(&ast, 3u32.into(), 8)?;
    let result = simplify_ast_with(Some(&root), false, |_| Err("must not run".into()))?;
    assert!(result.ptr_eq(&root));
    assert!(registry.simplify(Some(&root))?.ptr_eq(&root));
    assert_eq!(
        registry.simplify(None).err().as_deref(),
        Some("SymbolicSimplification::simplify(): node cannot be null.")
    );
    Ok(())
}

#[test]
fn fifo_walk_repeats_shared_owners_and_their_descendants() -> Result<(), String> {
    let ast = AstContext::shared(AstContext::default_modes());
    let left = AstContext::bitvector(&ast, 3u32.into(), 8)?;
    let right = AstContext::bitvector(&ast, 5u32.into(), 8)?;
    let shared = AstContext::binary(&ast, BinaryOp::Add, &left, &right)?;
    let root = AstContext::binary(&ast, BinaryOp::Xor, &shared, &shared)?;
    let mut visited = Vec::new();
    let result = simplify_ast_with(Some(&root), true, |node| {
        visited.push(node.clone());
        Ok(node.clone())
    })?;
    assert!(result.ptr_eq(&root));
    let expected = [&root, &shared, &shared, &left, &right, &left, &right];
    assert_eq!(visited.len(), expected.len());
    for (actual, expected) in visited.iter().zip(expected) {
        assert!(actual.ptr_eq(expected));
    }
    Ok(())
}

#[test]
fn zero_width_roots_run_but_zero_width_children_and_reference_bodies_do_not() -> Result<(), String>
{
    let modes = AstContext::default_modes();
    let ast = AstContext::shared(modes.clone());
    let array = AstContext::array(&ast, 8);
    let leaf = AstContext::bitvector(&ast, 3u32.into(), 8)?;
    let store = AstContext::store(&ast, &array, 2u32.into(), &leaf)?;
    let select = AstContext::select(&ast, &store, 2u32.into())?;
    let mut registry = SymbolicRegistry::new(modes, ast.clone());
    let expression = registry.new_expression(Some(&leaf), 2, String::new())?;
    let reference = AstContext::reference(&ast, expression)?;
    for (root, count) in [(&array, 1), (&store, 3), (&select, 2), (&reference, 1)] {
        let mut visits = 0;
        simplify_ast_with(Some(root), true, |node| {
            visits += 1;
            Ok(node.clone())
        })?;
        assert_eq!(visits, count);
    }
    let mut visits = 0;
    let result = simplify_ast_with(Some(&array), true, |_| {
        visits += 1;
        Ok(leaf.clone())
    })?;
    assert!(result.ptr_eq(&leaf));
    assert_eq!(visits, 1);
    Ok(())
}

#[test]
fn child_width_error_retains_installed_edge_prior_sibling_and_cached_values() -> Result<(), String>
{
    let ast = AstContext::shared(AstContext::default_modes());
    let leaf = AstContext::bitvector(&ast, 3u32.into(), 8)?;
    let shared = AstContext::binary(
        &ast,
        BinaryOp::Add,
        &leaf,
        &AstContext::bitvector(&ast, 5u32.into(), 8)?,
    )?;
    let root = AstContext::binary(
        &ast,
        BinaryOp::Add,
        &shared,
        &AstContext::bitvector(&ast, 7u32.into(), 8)?,
    )?;
    let mut ordinal = 0;
    let result = simplify_ast_with(Some(&root), true, |node| {
        let current = ordinal;
        ordinal += 1;
        if current == 3 {
            AstContext::bitvector(&ast, 9u32.into(), 16)
        } else if current == 2 {
            AstContext::bitvector(&ast, 8u32.into(), 8)
        } else {
            Ok(node.clone())
        }
    });
    assert_eq!(
        result.err().as_deref(),
        Some("BvaddNode::init(): Must take two nodes of same size.")
    );
    assert_eq!(ordinal, 4);
    assert_eq!(child(&root, 1)?.evaluate(), BigUint::from(8u32));
    assert_eq!(root.evaluate(), BigUint::from(16u32));
    assert_eq!(shared.evaluate(), BigUint::from(8u32));
    assert_eq!(child(&shared, 0)?.bitvector_size(), 16);
    assert!(child(&shared, 0)?.has_parent(&shared));
    assert!(!leaf.has_parent(&shared));
    Ok(())
}

#[test]
fn replacement_updates_external_parents_and_preserves_old_retained_owner() -> Result<(), String> {
    let ast = AstContext::shared(AstContext::default_modes());
    let left = AstContext::bitvector(&ast, 3u32.into(), 8)?;
    let right = AstContext::bitvector(&ast, 5u32.into(), 8)?;
    let root = AstContext::binary(&ast, BinaryOp::Add, &left, &right)?;
    let parent = AstContext::binary(&ast, BinaryOp::Xor, &root, &left)?;
    let replacement = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    simplify_ast_with(Some(&root), true, |node| {
        Ok(if node.ptr_eq(&right) {
            replacement.clone()
        } else {
            node.clone()
        })
    })?;
    assert_eq!(root.evaluate(), BigUint::from(10u32));
    assert_eq!(parent.evaluate(), BigUint::from(9u32));
    assert_eq!(right.evaluate(), BigUint::from(5u32));
    assert!(!right.has_parent(&root));
    assert!(replacement.has_parent(&root));
    Ok(())
}

#[test]
fn twenty_thousand_level_walk_and_release_fit_a_small_stack() -> Result<(), String> {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| -> Result<(), String> {
            let ast = AstContext::shared(AstContext::default_modes());
            let mut root = AstContext::bitvector(&ast, 3u32.into(), 8)?;
            for _ in 0..20_000 {
                root = AstContext::unary(&ast, UnaryOp::Not, &root)?;
            }
            let mut visited = 0;
            let result = simplify_ast_with(Some(&root), true, |node| {
                visited += 1;
                Ok(node.clone())
            })?;
            assert_eq!(visited, 20_001);
            assert!(result.ptr_eq(&root));
            assert_eq!(result.evaluate(), BigUint::from(3u32));
            Ok(())
        })
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|_| "small-stack walk panicked".to_string())?
}
