use ferriton_ast_foundation_core::{
    AstContext, Instruction, NodeHandle, NodeType, PathConstraint, PathManager, SymbolicExpression,
};
use ferriton_modes_core::{Mode, Modes};
use ferriton_numeric_core::BinaryOp;
use num_bigint::BigUint;
use std::rc::Rc;

fn context() -> (
    ferriton_ast_foundation_core::ContextHandle,
    Rc<std::cell::RefCell<Modes>>,
) {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::PcTrackingSymbolic, false);
    (AstContext::shared(modes.clone()), modes)
}

fn bv(context: &ferriton_ast_foundation_core::ContextHandle, value: u64, width: u32) -> NodeHandle {
    AstContext::bitvector(context, BigUint::from(value), width).unwrap()
}

fn api_contract() {
    let (context, modes) = context();
    let mut manager = PathManager::new(modes.clone(), context.clone());
    let one = bv(&context, 1, 8);
    let two = bv(&context, 2, 8);
    let predicate = AstContext::equal(&context, &one, &two).unwrap();
    manager.push_node(&predicate, "caller".into()).unwrap();
    manager.push_node(&predicate, "second".into()).unwrap();
    assert_eq!(manager.size(), 2);
    assert_eq!(manager.paths()[0].comment(), "caller");
    assert_eq!(manager.paths_in_range(0, 1).unwrap().len(), 1);
    assert_eq!(manager.paths_of_thread(u32::MAX).len(), 2);
    assert_eq!(
        manager.path_predicate().unwrap().node_type(),
        NodeType::Land
    );

    let instruction = {
        let mut value = Instruction::default();
        value.set_address(0x10);
        value.set_thread_id(7);
        value
    };
    let root = AstContext::ite(
        &context,
        &predicate,
        &bv(&context, 0x108, 64),
        &bv(&context, 0x117, 64),
    )
    .unwrap();
    let expression = SymbolicExpression::new(Some(root), 1, 2, String::new());
    let mut paths_from_instruction = PathManager::new(modes, context);
    paths_from_instruction
        .push_expression(&instruction, &expression)
        .unwrap();
    assert_eq!(paths_from_instruction.paths()[0].thread_id(), 7);
    assert_eq!(
        paths_from_instruction.paths()[0].branch_constraints().len(),
        2
    );
    assert_eq!(
        paths_from_instruction
            .predicates_to_reach_address(0x10)
            .unwrap()
            .len(),
        2
    );

    let mut copied = paths_from_instruction.clone();
    copied.pop();
    assert_eq!(paths_from_instruction.size(), 1);
    assert_eq!(copied.size(), 0);
    copied.push_path(&PathConstraint::new());
    copied.clear();
    assert!(copied.paths().is_empty());
}

fn deep_release() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            for _ in 0..3 {
                let (context, modes) = context();
                let weak = Rc::downgrade(&context);
                let one = bv(&context, 1, 8);
                let mut root = one.clone();
                for step in 0..20_000 {
                    root = if step % 2 == 0 {
                        AstContext::binary(&context, BinaryOp::Add, &root, &one).unwrap()
                    } else {
                        AstContext::reference(
                            &context,
                            SymbolicExpression::new(Some(root.clone()), step, 2, String::new()),
                        )
                        .unwrap()
                    };
                }
                assert!(root.level() >= 20_000);
                let mut path = PathConstraint::new();
                path.add_branch_constraint(true, 1, 2, Some(&root)).unwrap();
                let mut manager = PathManager::new(modes, context.clone());
                manager.push_path(&path);
                let copy = manager.clone();
                drop(root);
                drop(one);
                drop(path);
                drop(context);
                assert!(weak.upgrade().is_some());
                drop(copy);
                drop(manager);
                for _ in 0..4 {
                    if let Some(context) = weak.upgrade() {
                        context.borrow_mut().garbage();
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
    api_contract();
    if std::env::args().any(|arg| arg == "--small-stack") {
        deep_release();
    }
    println!("pure Rust PathManager consumer passed");
}

#[cfg(test)]
mod tests {
    #[test]
    fn typed_path_manager_api() {
        super::api_contract();
    }

    #[test]
    fn deep_path_ownership_releases_on_small_stack() {
        super::deep_release();
    }
}
