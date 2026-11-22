use ferriton_ast_foundation_core::{
    AstContext, BranchConstraint, ContextHandle, NodeHandle, PathConstraint, SymbolicExpression,
};
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use std::cell::RefCell;
use std::rc::Rc;

fn context() -> ContextHandle {
    AstContext::shared(AstContext::default_modes())
}

fn bv(ctx: &ContextHandle, value: u32, width: u32) -> NodeHandle {
    AstContext::bitvector(ctx, value.into(), width).unwrap()
}

fn branches_and_errors() {
    let ctx = context();
    let node = bv(&ctx, 0, 8);
    for count in 0..=5 {
        for flags in 0..(1 << count) {
            let mut path = PathConstraint::new();
            for index in 0..count {
                path.add_branch_constraint(
                    flags & (1 << index) != 0,
                    17 + index,
                    108 + index,
                    Some(&node),
                )
                .unwrap();
            }
            let branches: &[BranchConstraint] = path.branch_constraints();
            assert_eq!(branches.len(), count as usize);
            if flags == 0 {
                assert_eq!(
                    path.source_address().unwrap_err(),
                    "PathConstraint::getSourceAddress(): Something wrong, no branch."
                );
                assert_eq!(
                    path.taken_address().unwrap_err(),
                    "PathConstraint::getTakenAddress(): Something wrong, no branch taken."
                );
                assert_eq!(
                    path.taken_predicate().err().unwrap(),
                    "PathConstraint::getTakenPredicate(): Something wrong, no branch taken."
                );
            } else {
                let first = (0..count).find(|index| flags & (1 << index) != 0).unwrap();
                assert_eq!(path.source_address().unwrap(), 17 + first);
                assert_eq!(path.taken_address().unwrap(), 108 + first);
                assert!(path.taken_predicate().unwrap().ptr_eq(&node));
            }
            if count == 0 {
                assert_eq!(
                    path.is_multiple_branches().unwrap_err(),
                    "PathConstraint::isMultipleBranches(): Path Constraint is empty."
                );
            } else {
                assert_eq!(path.is_multiple_branches().unwrap(), count > 1);
            }
            path.set_comment("atomic\0\u{1f642}".into());
            assert_eq!(
                path.add_branch_constraint(true, 0, 0, None).unwrap_err(),
                "PathConstraint::addBranchConstraint(): The PC node cannot be null."
            );
            assert_eq!(path.branch_constraints().len(), count as usize);
            assert_eq!(path.comment(), "atomic\0\u{1f642}");
        }
    }
    assert_eq!(node.parent_count(), 0);
}

fn widths_categories_and_metadata() {
    let ctx = context();
    for width in 1..=512 {
        let node = bv(&ctx, 0, width);
        let hash = node.get_hash();
        let mut path = PathConstraint::default();
        assert_eq!(path.thread_id(), u32::MAX);
        path.add_branch_constraint(true, u64::MAX, 0, Some(&node))
            .unwrap();
        path.add_branch_constraint(true, 0, u64::MAX, Some(&node))
            .unwrap();
        assert_eq!(path.source_address().unwrap(), u64::MAX);
        assert_eq!(path.taken_address().unwrap(), 0);
        assert_eq!(path.taken_predicate().unwrap().bitvector_size(), width);
        assert_eq!(node.get_hash(), hash);
        assert_eq!(node.parent_count(), 0);
        for tid in [0, 1, 0x7fff_ffff, 0x8000_0000, u32::MAX] {
            path.set_thread_id(tid);
            assert_eq!(path.thread_id(), tid);
        }
    }
    for node in [
        AstContext::integer(&ctx, 7u32.into()),
        AstContext::string(&ctx, "nonlogical".into()),
        AstContext::array(&ctx, u32::MAX),
    ] {
        let mut path = PathConstraint::new();
        path.add_branch_constraint(true, 0, 0, Some(&node)).unwrap();
        assert!(path.branch_constraints()[0].predicate().ptr_eq(&node));
        assert!(path.branch_constraints()[0].is_taken());
    }
    let mut path = PathConstraint::new();
    for comment in [
        String::new(),
        "x\0y\n\u{1f642}\u{4e2d}".into(),
        "a".repeat(65_536),
    ] {
        path.set_comment(comment.clone());
        assert_eq!(path.comment(), comment);
    }
}

fn copies_and_mutation() {
    let ctx = context();
    let metadata = Rc::new(RefCell::new(
        SymbolicVariable::new(VariableKind::Undefined, 0, 0, 8, String::new()).unwrap(),
    ));
    let variable = AstContext::variable(&ctx, metadata).unwrap();
    let one = bv(&ctx, 1, 8);
    let root = AstContext::equal(&ctx, &variable, &one).unwrap();
    let expression = SymbolicExpression::new(Some(root), 7, 2, String::new());
    let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
    let mut path = PathConstraint::new();
    path.set_comment("original".into());
    path.add_branch_constraint(true, 17, 108, Some(&reference))
        .unwrap();
    let mut copy = path.clone();
    copy.set_comment("copy".into());
    copy.set_thread_id(4);
    copy.add_branch_constraint(false, 17, 23, Some(&one))
        .unwrap();
    assert_eq!(path.branch_constraints().len(), 1);
    assert_eq!(path.thread_id(), u32::MAX);
    assert_eq!(path.comment(), "original");
    assert_eq!(copy.comment(), "copy");
    assert_eq!(
        copy.taken_predicate().unwrap().evaluate(),
        BigUint::from(0u32)
    );
    AstContext::update_variable(&ctx, "SymVar_0", 1u32.into()).unwrap();
    assert_eq!(
        copy.taken_predicate().unwrap().evaluate(),
        BigUint::from(1u32)
    );
    expression.set_root(&bv(&ctx, 42, 8)).unwrap();
    assert_eq!(
        copy.taken_predicate().unwrap().evaluate(),
        BigUint::from(42u32)
    );
    assert!(copy.taken_predicate().unwrap().ptr_eq(&reference));
    assert_eq!(reference.parent_count(), 0);
    assert_eq!(copy.branch_constraints()[0].source_address(), 17);
    assert_eq!(copy.branch_constraints()[0].destination_address(), 108);
    assert!(copy.branch_constraints()[0].is_taken());
    path.assign_from(&copy);
    assert_eq!(path.branch_constraints().len(), 2);
    assert_eq!(path.thread_id(), 4);
    path.assign_from(&PathConstraint::new());
    assert!(path.branch_constraints().is_empty());
    assert_eq!(copy.branch_constraints().len(), 2);
}

fn ownership_and_replacement() {
    let old_context = context();
    let weak_old = Rc::downgrade(&old_context);
    let node = bv(&old_context, 1, 8);
    let mut target = PathConstraint::new();
    target
        .add_branch_constraint(true, 0, 1, Some(&node))
        .unwrap();
    drop(node);
    drop(old_context);
    assert!(weak_old.upgrade().is_some());
    let new_context = context();
    let weak_new = Rc::downgrade(&new_context);
    let node = bv(&new_context, 2, 8);
    let mut source = PathConstraint::new();
    source
        .add_branch_constraint(true, 2, 3, Some(&node))
        .unwrap();
    target.assign_from(&source);
    assert!(weak_old.upgrade().is_none());
    let held = target.taken_predicate().unwrap();
    drop(node);
    drop(new_context);
    drop(source);
    drop(target);
    assert!(weak_new.upgrade().is_some());
    assert_eq!(held.evaluate(), BigUint::from(2u32));
    drop(held);
    assert!(weak_new.upgrade().is_none());
}

fn deep_release() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            // Each final release path owns an independently built 20,000-deep graph.
            for release in 0..3 {
                let ctx = context();
                let weak = Rc::downgrade(&ctx);
                let one = bv(&ctx, 1, 8);
                let mut root = one.clone();
                for step in 0..20_000 {
                    root = if step % 2 == 0 {
                        AstContext::binary(&ctx, BinaryOp::Add, &root, &one).unwrap()
                    } else {
                        AstContext::reference(
                            &ctx,
                            SymbolicExpression::new(Some(root.clone()), step, 2, String::new()),
                        )
                        .unwrap()
                    };
                }
                assert!(root.level() >= 20_000);
                let mut path = PathConstraint::new();
                path.add_branch_constraint(true, 0, 1, Some(&root)).unwrap();
                let copy = path.clone();
                let held = (release == 2).then(|| path.taken_predicate().unwrap());
                drop(root);
                drop(one);
                drop(ctx);
                drop(copy);
                assert!(weak.upgrade().is_some());
                if release == 1 {
                    path.assign_from(&PathConstraint::new());
                }
                drop(path);
                // The native context retains depth anchors at levels 10,000
                // and 20,000. Drain only unowned anchors using its public API.
                for _ in 0..4 {
                    if let Some(ctx) = weak.upgrade() {
                        ctx.borrow_mut().garbage();
                    }
                }
                assert_eq!(weak.upgrade().is_some(), held.is_some());
                drop(held);
                for _ in 0..4 {
                    if let Some(ctx) = weak.upgrade() {
                        ctx.borrow_mut().garbage();
                    }
                }
                assert!(weak.upgrade().is_none());
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn main() {
    branches_and_errors();
    widths_categories_and_metadata();
    copies_and_mutation();
    ownership_and_replacement();
    if std::env::args().any(|arg| arg == "--small-stack") {
        deep_release();
    }
    println!("pure Rust PathConstraint consumer passed");
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_63_taken_combinations_and_five_exact_errors() {
        super::branches_and_errors();
    }

    #[test]
    fn all_512_widths_categories_and_metadata_boundaries() {
        super::widths_categories_and_metadata();
    }

    #[test]
    fn copied_metadata_and_shared_variable_expression_updates() {
        super::copies_and_mutation();
    }

    #[test]
    fn assignment_and_getter_ownership_release_contexts() {
        super::ownership_and_replacement();
    }
}
