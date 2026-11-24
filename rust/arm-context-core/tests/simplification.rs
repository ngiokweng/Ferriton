//! Typed symbolic callback ownership, nesting and validation tests on both real ARM CPUs.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::AstContext;
use num_bigint::BigUint;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const SS: CallbackKind = CallbackKind::SymbolicSimplification;

#[test]
fn duplicate_callback_identity_removes_the_earliest_entry_and_clear_removes_all()
-> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let ast = ctx.ast_context();
        let root = AstContext::bitvector(&ast, 3u32.into(), 8)?;
        let calls = Rc::new(RefCell::new(Vec::new()));
        for (identity, label, add) in [(1, "first", 1u32), (1, "second", 2u32), (2, "third", 4u32)]
        {
            let calls = calls.clone();
            ctx.on_symbolic_simplification(CallbackId(identity), move |owner, node| {
                let node = node.ok_or("missing node")?;
                calls.borrow_mut().push(label);
                AstContext::bitvector(
                    &owner.ast_context(),
                    node.evaluate() + add,
                    node.bitvector_size(),
                )
                .map(Some)
            });
        }
        let first = ctx.simplify(Some(&root))?;
        assert_eq!(first.evaluate(), BigUint::from(10u32));
        assert!(!first.ptr_eq(&root));
        assert_eq!(&*calls.borrow(), &["first", "second", "third"]);
        ctx.remove_callback(SS, CallbackId(1))?;
        calls.borrow_mut().clear();
        assert_eq!(ctx.simplify(Some(&root))?.evaluate(), BigUint::from(9u32));
        assert_eq!(&*calls.borrow(), &["second", "third"]);
        ctx.clear_callbacks();
        assert!(ctx.simplify(Some(&root))?.ptr_eq(&root));
        assert_eq!(
            ctx.remove_callback(SS, CallbackId(1)).err().as_deref(),
            Some("Unable to find callback for removal")
        );
    }
    Ok(())
}

#[test]
fn null_engine_precedence_aggregate_guard_and_null_recovery_match_native() -> Result<(), String> {
    let mut ctx = ArmContext::new();
    assert_eq!(
        ctx.simplify(None).err().as_deref(),
        Some(
            "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
        )
    );
    assert!(
        ctx.process_ast_callbacks(CallbackKind::MemoryRead, None)?
            .is_none()
    );
    ctx.on_register_read(CallbackId(0), |_, _| Ok(()));
    assert_eq!(
        ctx.process_ast_callbacks(CallbackKind::MemoryRead, None)
            .err()
            .as_deref(),
        Some("Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism.")
    );
    assert!(ctx.process_ast_callbacks(SS, None)?.is_none());
    ctx.on_symbolic_simplification(CallbackId(0), |owner, node| {
        Ok(Some(node.cloned().unwrap_or_else(|| {
            AstContext::integer(&owner.ast_context(), 7u32.into())
        })))
    });
    let recovered = ctx
        .process_ast_callbacks(SS, None)?
        .ok_or("null recovery failed")?;
    assert_eq!(recovered.integer_value()?, BigUint::from(7u32));
    ctx.set_architecture(Architecture::Arm32);
    assert_eq!(
        ctx.simplify(None).err().as_deref(),
        Some("SymbolicSimplification::simplify(): node cannot be null.")
    );
    Ok(())
}

#[test]
fn failing_symbolic_chain_stops_immediately_and_does_not_stay_suppressed() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        for null_return in [false, true] {
            let mut ctx = ArmContext::new();
            ctx.set_architecture(arch);
            let root = AstContext::bitvector(&ctx.ast_context(), 3u32.into(), 8)?;
            let fail = Rc::new(Cell::new(true));
            let calls = Rc::new(Cell::new(0));
            let (flag, trace) = (fail.clone(), calls.clone());
            ctx.on_symbolic_simplification(CallbackId(0), move |_, node| {
                trace.set(trace.get() + 1);
                if flag.get() {
                    if null_return {
                        Ok(None)
                    } else {
                        Err("user callback failed".into())
                    }
                } else {
                    Ok(node.cloned())
                }
            });
            let tail_calls = Rc::new(Cell::new(0));
            let trace = tail_calls.clone();
            ctx.on_symbolic_simplification(CallbackId(1), move |_, node| {
                trace.set(trace.get() + 1);
                Ok(node.cloned())
            });
            let expected = if null_return {
                "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
            } else {
                "user callback failed"
            };
            assert_eq!(ctx.simplify(Some(&root)).err().as_deref(), Some(expected));
            assert_eq!(tail_calls.get(), 0);
            fail.set(false);
            assert!(ctx.simplify(Some(&root))?.ptr_eq(&root));
            assert_eq!(calls.get(), 2);
            assert_eq!(tail_calls.get(), 1);
        }
    }
    Ok(())
}

#[test]
fn symbolic_callback_can_enter_concrete_read_and_nested_symbolic_dispatch() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let reg = ctx.register(if arch == Architecture::Arm32 {
            "r0"
        } else {
            "x0"
        })?;
        ctx.write_register(&reg, &BigUint::from(7u32), false)?;
        let root = AstContext::bitvector(&ctx.ast_context(), 3u32.into(), 8)?;
        let nested = AstContext::bitvector(&ctx.ast_context(), 9u32.into(), 8)?;
        let events = Rc::new(RefCell::new(Vec::new()));
        let log = events.clone();
        ctx.on_register_read(CallbackId(0), move |owner, _| {
            log.borrow_mut().push("concrete");
            assert!(owner.simplify(Some(&nested))?.ptr_eq(&nested));
            Ok(())
        });
        let log = events.clone();
        let source = root.clone();
        ctx.on_symbolic_simplification(CallbackId(0), move |owner, node| {
            let node = node.ok_or("missing node")?;
            log.borrow_mut().push(if node.ptr_eq(&source) {
                "outer"
            } else {
                "nested"
            });
            if node.ptr_eq(&source) {
                assert_eq!(owner.read_register(&reg, true)?, BigUint::from(7u32));
            }
            Ok(Some(node.clone()))
        });
        assert!(ctx.simplify(Some(&root))?.ptr_eq(&root));
        assert_eq!(&*events.borrow(), &["outer", "concrete", "nested"]);
    }
    Ok(())
}

#[test]
fn direct_simplify_does_not_consume_ids_or_activate_expression_allocation_hooks()
-> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        let ast = ctx.ast_context();
        let root = AstContext::bitvector(&ast, 3u32.into(), 8)?;
        let first = ctx.new_expression_without_callbacks(&root, "first".into())?;
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        ctx.on_symbolic_simplification(CallbackId(0), move |owner, _| {
            count.set(count.get() + 1);
            AstContext::bitvector(&owner.ast_context(), 9u32.into(), 16).map(Some)
        });
        let result = ctx.simplify(Some(&root))?;
        assert_eq!(result.bitvector_size(), 16);
        assert_eq!(result.evaluate(), BigUint::from(9u32));
        assert_eq!(calls.get(), 1);
        let second = ctx.new_expression_without_callbacks(&root, "second".into())?;
        assert_eq!((first.id(), second.id()), (0, 1));
        assert!(second.root()?.ptr_eq(&root));
        assert_eq!(calls.get(), 1);
    }
    Ok(())
}
