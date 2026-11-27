//! Explicit safe ownership contracts for callback mutation, donors and retired engines.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::AstContext;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context() -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    owner
}

#[test]
fn erased_active_capture_lives_until_exception_and_then_drops() -> Result<(), String> {
    for clear in [false, true] {
        let mut owner = context();
        let token = Rc::new(());
        let weak = Rc::downgrade(&token);
        let observed = Rc::new(Cell::new(false));
        let after_erase = observed.clone();
        let probe = weak.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |scoped, _| {
            let _capture = &token;
            if clear {
                scoped.clear_callbacks();
            } else {
                scoped.remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
            }
            after_erase.set(probe.upgrade().is_some());
            Err("lifetime probe".into())
        });
        let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
        assert_eq!(
            owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root))
                .err()
                .unwrap(),
            "lifetime probe"
        );
        assert!(observed.get());
        assert!(weak.upgrade().is_none());
    }
    Ok(())
}

#[test]
fn donor_borrow_error_is_atomic_and_can_be_retried_after_releasing_guard() -> Result<(), String> {
    let source = Rc::new(RefCell::new(context()));
    let mut owner = context();
    let register = owner.register("x0")?;
    source
        .borrow_mut()
        .write_register(&register, &37u32.into(), false)?;
    owner.set_concrete_state(&source)?;
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    source
        .borrow_mut()
        .on_register_read(CallbackId(0), move |_, _| {
            count.set(count.get() + 1);
            Ok(())
        });
    let donor_guard = source.borrow_mut();
    assert_eq!(
        owner.read_register(&register, true).unwrap_err(),
        "Concrete callback owner is already borrowed."
    );
    assert_eq!(calls.get(), 0);
    assert_eq!(owner.read_register(&register, false)?, 37u32.into());
    drop(donor_guard);
    assert_eq!(owner.read_register(&register, true)?, 37u32.into());
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn captured_donor_outlives_external_handle_and_releases_at_destination_drop() -> Result<(), String>
{
    let source = Rc::new(RefCell::new(context()));
    let weak = Rc::downgrade(&source);
    let mut owner = context();
    let register = owner.register("x0")?;
    source
        .borrow_mut()
        .write_register(&register, &37u32.into(), false)?;
    owner.set_concrete_state(&source)?;
    drop(source);
    assert!(weak.upgrade().is_some());
    assert_eq!(owner.read_register(&register, true)?, 37u32.into());
    drop(owner);
    assert!(weak.upgrade().is_none());
    Ok(())
}

#[test]
fn retired_engine_owners_release_on_context_drop_while_explicit_aliases_survive()
-> Result<(), String> {
    let mut owner = context();
    let register = owner.register("x0")?;
    let variable = owner.symbolize_register(&register, "retired".into())?;
    let weak = Rc::downgrade(&variable);
    drop(variable);
    owner.init_engines()?;
    assert!(weak.upgrade().is_some());
    owner.remove_engines();
    assert!(weak.upgrade().is_some());
    drop(owner);
    assert!(weak.upgrade().is_none());

    let mut owner = context();
    let root = AstContext::bitvector(&owner.ast_context(), 19u32.into(), 8)?;
    let expression = owner.new_expression(Some(&root), "retained".into())?;
    owner.remove_engines();
    drop(owner);
    assert_eq!(expression.root()?.evaluate(), 19u32.into());
    Ok(())
}

#[test]
fn explicit_symbolic_dispatch_can_replace_engines_and_publish_to_fresh_owner() -> Result<(), String>
{
    let mut owner = context();
    let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    owner.on_symbolic_simplification(CallbackId(0), |scoped, node| {
        scoped.remove_engines();
        scoped.init_engines()?;
        Ok(node.cloned())
    });
    let result = owner
        .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root))?
        .ok_or("Expected retained result")?;
    assert_eq!(result.evaluate(), 7u32.into());
    owner.clear_callbacks();
    assert_eq!(owner.new_expression(Some(&root), String::new())?.id(), 0);
    Ok(())
}
