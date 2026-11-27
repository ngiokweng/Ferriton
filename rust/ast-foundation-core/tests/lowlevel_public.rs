//! Binding-free consumers of the low-level AST graph contracts.

use ferriton_ast_foundation_core::{AstContext, extract_parents};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn public_parent_counts_ancestor_order_and_width_caches() -> Result<(), String> {
    let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
    let leaf = AstContext::bitvector(&context, 7u32.into(), 8)?;
    let parent = AstContext::binary(&context, BinaryOp::Add, &leaf, &leaf)?;
    let root = AstContext::unary(&context, UnaryOp::Not, &parent)?;
    assert_eq!(leaf.parents().len(), 1);
    leaf.remove_parent(&parent);
    assert!(leaf.has_parent(&parent));
    leaf.remove_parent(&parent);
    assert!(leaf.parents().is_empty());
    leaf.set_parents([&parent, &parent]);
    leaf.remove_parent(&parent);
    assert!(leaf.parents().is_empty());
    leaf.set_parent(&parent);
    assert_eq!(
        extract_parents(&leaf, false)
            .iter()
            .map(|node| node.identity())
            .collect::<Vec<_>>(),
        [leaf.identity(), parent.identity(), root.identity()]
    );
    assert_eq!(
        extract_parents(&leaf, true)
            .iter()
            .map(|node| node.identity())
            .collect::<Vec<_>>(),
        [root.identity(), parent.identity(), leaf.identity()]
    );
    leaf.set_bitvector_size(u32::MAX);
    assert_eq!(leaf.bitvector_size(), u32::MAX);
    assert_eq!(parent.bitvector_size(), 8);
    leaf.init(false)?;
    assert_eq!(leaf.bitvector_size(), 8);
    Ok(())
}

#[test]
fn actual_child_vector_and_collect_preserve_shared_identity() -> Result<(), String> {
    let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
    let leaf = AstContext::bitvector(&context, 7u32.into(), 8)?;
    let rhs = AstContext::bitvector(&context, 3u32.into(), 8)?;
    let parent = AstContext::binary(&context, BinaryOp::Add, &leaf, &leaf)?;
    parent.children_mut()[1] = Some(rhs.clone());
    assert_eq!(parent.evaluate(), 14u32.into());
    assert!(!rhs.has_parent(&parent));
    parent.init(false)?;
    assert_eq!(parent.evaluate(), 10u32.into());
    assert!(rhs.has_parent(&parent));
    parent.children_mut().resize(3, None);
    assert!(parent.children()[2].is_none());
    parent.children_mut().truncate(2);
    assert!(context.borrow_mut().collect(&parent).ptr_eq(&parent));
    Ok(())
}

#[test]
fn manual_weak_parent_cycles_terminate_without_creating_strong_graph_cycles() -> Result<(), String>
{
    let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
    let first = AstContext::bitvector(&context, 1u32.into(), 8)?;
    let second = AstContext::bitvector(&context, 2u32.into(), 8)?;
    first.set_parent(&first);
    assert_eq!(extract_parents(&first, false).len(), 1);
    first.remove_parent(&first);
    first.set_parent(&second);
    second.set_parent(&first);
    assert_eq!(extract_parents(&first, false).len(), 2);
    assert_eq!(extract_parents(&first, true).len(), 2);
    drop(second);
    assert!(first.parents().is_empty());
    Ok(())
}

#[test]
fn breaking_a_raw_child_cycle_does_not_reborrow_the_mutable_vector_guard() -> Result<(), String> {
    let context = Rc::new(RefCell::new(AstContext::new(AstContext::default_modes())));
    let first = AstContext::bitvector(&context, 1u32.into(), 8)?;
    let second = AstContext::bitvector(&context, 2u32.into(), 8)?;
    first.children_mut().push(Some(second.clone()));
    second.children_mut().push(Some(first.clone()));
    first.set_parent(&second);
    drop(second);
    first.children_mut().clear();
    assert!(first.children().is_empty());
    assert!(first.parents().is_empty());
    Ok(())
}
