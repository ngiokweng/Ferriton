//! Approved active-clear Rust policy; these tests make no native-equivalence claim.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];
const KINDS: [CallbackKind; 5] = [
    CallbackKind::MemoryRead,
    CallbackKind::RegisterRead,
    CallbackKind::MemoryWrite,
    CallbackKind::RegisterWrite,
    CallbackKind::SymbolicSimplification,
];

fn configured(arch: Architecture) -> Result<(ArmContext, Register), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    let register = owner.register(if arch == Architecture::Arm32 {
        "r0"
    } else {
        "x0"
    })?;
    Ok((owner, register))
}

macro_rules! hook {
    ($owner:expr, $kind:expr, $id:expr, $body:expr) => {{
        let body = $body;
        match $kind {
            0 => $owner.on_memory_read(CallbackId($id), move |owner, _| body(owner)),
            1 => $owner.on_register_read(CallbackId($id), move |owner, _| body(owner)),
            2 => $owner.on_memory_write(CallbackId($id), move |owner, _, _| body(owner)),
            3 => $owner.on_register_write(CallbackId($id), move |owner, _, _| body(owner)),
            4 => $owner.on_symbolic_simplification(CallbackId($id), move |owner, node| {
                body(owner)?;
                Ok(node.cloned())
            }),
            _ => $owner.on_memory_read_mut(CallbackId($id), move |owner, _| body(owner)),
        }
    }};
}

macro_rules! invoke {
    ($owner:expr, $register:expr, $kind:expr) => {{
        match $kind {
            0 | 5 => $owner.read_byte(4096, true).map(|_| ()),
            1 => $owner.read_register($register, true).map(|_| ()),
            2 => $owner.write_byte(4096, 19, true),
            3 => $owner.write_register($register, &19u32.into(), true),
            _ => {
                let node = AstContext::bitvector(&$owner.ast_context(), 7u32.into(), 8)?;
                $owner
                    .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))
                    .map(|_| ())
            }
        }
    }};
}

#[test]
fn active_clear_is_immediate_idempotent_and_same_id_registration_waits() -> Result<(), String> {
    for arch in ARCHES {
        for kind in 0..6 {
            let (mut owner, register) = configured(arch)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let (prior, current, tail, other) =
                (Rc::new(()), Rc::new(()), Rc::new(()), Rc::new(()));
            let (prior_weak, current_weak, tail_weak, other_weak) = (
                Rc::downgrade(&prior),
                Rc::downgrade(&current),
                Rc::downgrade(&tail),
                Rc::downgrade(&other),
            );
            let trace = visits.clone();
            hook!(owner, kind, 0, move |_: &mut CallbackContext<'_>| {
                let _keep_alive = &prior;
                trace.borrow_mut().push(0);
                Ok(())
            });
            let weak = current_weak.clone();
            let trace = visits.clone();
            hook!(owner, kind, 1, move |owner: &mut CallbackContext<'_>| {
                let _keep_alive = &current;
                trace.borrow_mut().push(1);
                owner.clear_callbacks();
                owner.clear_callbacks();
                assert!(prior_weak.upgrade().is_none());
                assert!(tail_weak.upgrade().is_none());
                assert!(other_weak.upgrade().is_none());
                assert!(weak.upgrade().is_some());
                for callback_kind in KINDS {
                    assert_eq!(
                        owner
                            .remove_callback(callback_kind, CallbackId(1))
                            .err()
                            .as_deref(),
                        Some("Unable to find callback for removal")
                    );
                }
                let nested_trace = trace.clone();
                hook!(owner, kind, 1, move |_: &mut CallbackContext<'_>| {
                    nested_trace.borrow_mut().push(3);
                    Ok(())
                });
                trace.borrow_mut().push(2);
                Ok(())
            });
            hook!(owner, kind, 2, move |_: &mut CallbackContext<'_>| {
                let _keep_alive = &tail;
                Err("erased tail ran".into())
            });
            let other_kind = if kind == 4 { 1 } else { 4 };
            hook!(owner, other_kind, 9, move |_: &mut CallbackContext<'_>| {
                let _keep_alive = &other;
                Err("other erased kind ran".into())
            });
            invoke!(owner, &register, kind)?;
            assert_eq!(*visits.borrow(), [0, 1, 2]);
            assert!(current_weak.upgrade().is_none());
            invoke!(owner, &register, kind)?;
            assert_eq!(*visits.borrow(), [0, 1, 2, 3]);
            invoke!(owner, &register, other_kind)?;
        }
    }
    Ok(())
}

#[test]
fn fresh_nested_dispatch_observes_new_entries_with_existing_suppression() -> Result<(), String> {
    for outer in 0..5 {
        let inner = (outer + 1) % 5;
        let (mut owner, register) = configured(Architecture::Aarch64)?;
        let visits = Rc::new(RefCell::new(Vec::new()));
        let trace = visits.clone();
        let nested_register = register.clone();
        hook!(owner, outer, 0, move |owner: &mut CallbackContext<'_>| {
            trace.borrow_mut().push(0);
            owner.clear_callbacks();
            let nested_trace = trace.clone();
            hook!(owner, outer, 0, move |_: &mut CallbackContext<'_>| {
                nested_trace.borrow_mut().push(2);
                Ok(())
            });
            let nested_trace = trace.clone();
            hook!(owner, inner, 1, move |_: &mut CallbackContext<'_>| {
                nested_trace.borrow_mut().push(3);
                Ok(())
            });
            invoke!(owner, &nested_register, outer)?;
            invoke!(owner, &nested_register, inner)?;
            trace.borrow_mut().push(4);
            Ok(())
        });
        invoke!(owner, &register, outer)?;
        assert_eq!(
            *visits.borrow(),
            if outer == 4 {
                vec![0, 2, 3, 4]
            } else {
                vec![0, 3, 4]
            }
        );
        invoke!(owner, &register, outer)?;
        assert_eq!(visits.borrow().last(), Some(&2));
    }
    Ok(())
}

#[test]
fn nested_clear_retains_only_current_and_suspended_anchors() -> Result<(), String> {
    for outer in 0..5 {
        let inner = (outer + 1) % 5;
        let (mut owner, register) = configured(Architecture::Arm32)?;
        let visits = Rc::new(RefCell::new(Vec::new()));
        let (outer_life, inner_life, tail) = (Rc::new(()), Rc::new(()), Rc::new(()));
        let (outer_weak, inner_weak, tail_weak) = (
            Rc::downgrade(&outer_life),
            Rc::downgrade(&inner_life),
            Rc::downgrade(&tail),
        );
        let (outer_probe, inner_probe) = (outer_weak.clone(), inner_weak.clone());
        let trace = visits.clone();
        let nested_register = register.clone();
        hook!(owner, outer, 0, move |owner: &mut CallbackContext<'_>| {
            let _keep_alive = &outer_life;
            trace.borrow_mut().push(0);
            invoke!(owner, &nested_register, inner)?;
            assert!(outer_probe.upgrade().is_some());
            assert!(inner_probe.upgrade().is_none());
            trace.borrow_mut().push(2);
            Ok(())
        });
        let (outer_probe, inner_probe) = (outer_weak.clone(), inner_weak.clone());
        let trace = visits.clone();
        hook!(owner, inner, 0, move |owner: &mut CallbackContext<'_>| {
            let _keep_alive = &inner_life;
            trace.borrow_mut().push(1);
            owner.clear_callbacks();
            assert!(outer_probe.upgrade().is_some());
            assert!(inner_probe.upgrade().is_some());
            assert!(tail_weak.upgrade().is_none());
            Ok(())
        });
        hook!(owner, outer, 1, move |_: &mut CallbackContext<'_>| {
            let _keep_alive = &tail;
            Err("erased ancestor tail ran".into())
        });
        invoke!(owner, &register, outer)?;
        assert_eq!(*visits.borrow(), [0, 1, 2]);
        assert!(outer_weak.upgrade().is_none());
        assert!(inner_weak.upgrade().is_none());
        invoke!(owner, &register, outer)?;
        assert_eq!(*visits.borrow(), [0, 1, 2]);
    }
    Ok(())
}

#[test]
fn guarded_symbolic_recursion_ends_each_erased_cursor() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    let visits = Rc::new(RefCell::new(Vec::new()));
    let trace = visits.clone();
    let life = Rc::new(());
    let weak = Rc::downgrade(&life);
    let probe = weak.clone();
    let depth = Cell::new(0);
    owner.on_symbolic_simplification(CallbackId(0), move |owner, node| {
        let _keep_alive = &life;
        let current_depth = depth.replace(1);
        trace.borrow_mut().push(current_depth);
        if current_depth == 0 {
            owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, node)?;
            assert!(probe.upgrade().is_some());
            trace.borrow_mut().push(2);
        } else {
            owner.clear_callbacks();
            // Several active Rcs retain one callable, which owns the sentinel only once.
            assert_eq!(probe.strong_count(), 1);
            let trace = trace.clone();
            owner.on_symbolic_simplification(CallbackId(0), move |_, node| {
                trace.borrow_mut().push(9);
                Ok(node.cloned())
            });
        }
        Ok(node.cloned())
    });
    owner.on_symbolic_simplification(CallbackId(1), |_, _| Err("erased symbolic tail ran".into()));
    let result = owner
        .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?
        .ok_or("Missing symbolic result")?;
    assert!(result.ptr_eq(&node));
    assert_eq!(*visits.borrow(), [0, 1, 2]);
    assert!(weak.upgrade().is_none());
    owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?;
    assert_eq!(*visits.borrow(), [0, 1, 2, 9]);
    assert_eq!(owner.architecture(), None);
    Ok(())
}

#[test]
fn clear_then_error_keeps_new_entries_and_concrete_retry_sticky() -> Result<(), String> {
    for arch in ARCHES {
        for kind in 0..6 {
            let (mut owner, register) = configured(arch)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let trace = visits.clone();
            let life = Rc::new(());
            let weak = Rc::downgrade(&life);
            let other_kind = if kind == 4 { 1 } else { 4 };
            hook!(owner, kind, 0, move |owner: &mut CallbackContext<'_>| {
                let _keep_alive = &life;
                trace.borrow_mut().push(0);
                owner.clear_callbacks();
                let nested_trace = trace.clone();
                hook!(owner, kind, 0, move |_: &mut CallbackContext<'_>| {
                    nested_trace.borrow_mut().push(1);
                    Ok(())
                });
                let nested_trace = trace.clone();
                hook!(owner, other_kind, 9, move |_: &mut CallbackContext<'_>| {
                    nested_trace.borrow_mut().push(2);
                    Ok(())
                });
                Err("clear callback failed".into())
            });
            assert_eq!(
                invoke!(owner, &register, kind).err().as_deref(),
                Some("clear callback failed")
            );
            assert!(weak.upgrade().is_none());
            invoke!(owner, &register, kind)?;
            assert_eq!(
                *visits.borrow(),
                if kind == 4 { vec![0, 1] } else { vec![0] }
            );
            invoke!(owner, &register, other_kind)?;
            assert_eq!(visits.borrow().last(), Some(&2));
        }
    }
    Ok(())
}

#[test]
fn clear_then_symbolic_null_preserves_error_and_unsuppressed_retry() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    let life = Rc::new(());
    let weak = Rc::downgrade(&life);
    let visits = Rc::new(Cell::new(0));
    let trace = visits.clone();
    owner.on_symbolic_simplification(CallbackId(0), move |owner, _| {
        let _keep_alive = &life;
        owner.clear_callbacks();
        let trace = trace.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |_, node| {
            trace.set(trace.get() + 1);
            Ok(node.cloned())
        });
        Ok(None)
    });
    assert_eq!(
        owner
            .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))
            .err()
            .as_deref(),
        Some(
            "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
        )
    );
    assert!(weak.upgrade().is_none());
    let result = owner
        .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?
        .ok_or("Missing symbolic retry result")?;
    assert!(result.ptr_eq(&node));
    assert_eq!(visits.get(), 1);
    Ok(())
}

fn memory_fixture(arch: Architecture) -> Result<(ArmContext, Register, MemoryAccess), String> {
    let (mut owner, base) = configured(arch)?;
    owner.write_register(&base, &256u32.into(), false)?;
    owner.write_byte(264, 9, false)?;
    owner.write_byte(528, 77, false)?;
    let mut memory = MemoryAccess::new(0, 1)?;
    *memory.base_mut() = base.clone();
    memory.displacement_mut().set_value(8, base.get_size())?;
    owner.init_lea_ast(&mut memory, true)?;
    Ok((owner, base, memory))
}

#[test]
fn memory_clear_preserves_callback_then_refresh_then_anchor_order() -> Result<(), String> {
    for arch in ARCHES {
        // Distinguish a callback failure before refresh from a failure inside refresh.
        for failure in 0..3 {
            let (mut owner, base, mut memory) = memory_fixture(arch)?;
            let held = memory.lea().ok_or("Missing initial LEA")?.clone();
            let life = Rc::new(());
            let weak = Rc::downgrade(&life);
            let probe = weak.clone();
            let visits = Rc::new(RefCell::new(Vec::new()));
            let trace = visits.clone();
            let captured_base = base.clone();
            owner.on_memory_read_mut(CallbackId(0), move |owner, cell| {
                let _keep_alive = &life;
                trace.borrow_mut().push(0);
                cell.displacement_mut()
                    .set_value(16, captured_base.get_size())?;
                owner.write_register(&captured_base, &512u32.into(), false)?;
                owner.clear_callbacks();
                let nested_trace = trace.clone();
                let nested_probe = probe.clone();
                let first_refresh = Cell::new(true);
                owner.on_register_read(CallbackId(1), move |_, _| {
                    nested_trace.borrow_mut().push(1);
                    assert_eq!(
                        nested_probe.upgrade().is_some(),
                        first_refresh.replace(false)
                    );
                    if failure == 2 {
                        Err("clear refresh failed".into())
                    } else {
                        Ok(())
                    }
                });
                let nested_trace = trace.clone();
                owner.on_memory_read(CallbackId(0), move |_, _| {
                    nested_trace.borrow_mut().push(3);
                    Ok(())
                });
                trace.borrow_mut().push(2);
                if failure == 1 {
                    Err("clear callback failed".into())
                } else {
                    Ok(())
                }
            });
            owner.on_memory_read(CallbackId(2), |_, _| Err("cleared memory tail ran".into()));
            let result = owner.read_memory_with_lea(&mut memory, true);
            assert!(weak.upgrade().is_none());
            assert_eq!(held.evaluate(), 264u32.into());
            if failure == 0 {
                assert_eq!(result?, 77u32.into());
                assert_eq!(memory.address(), 528);
                assert_eq!(
                    memory.lea().ok_or("Missing refreshed LEA")?.evaluate(),
                    528u32.into()
                );
                assert_eq!(*visits.borrow(), [0, 2, 1]);
                assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 77u32.into());
                assert_eq!(*visits.borrow(), [0, 2, 1, 3, 1]);
            } else {
                assert_eq!(
                    result.err().as_deref(),
                    Some(if failure == 1 {
                        "clear callback failed"
                    } else {
                        "clear refresh failed"
                    })
                );
                assert_eq!(memory.address(), 264);
                assert!(
                    memory
                        .lea()
                        .ok_or("Missing failed-refresh LEA")?
                        .ptr_eq(&held)
                );
                assert_eq!(
                    *visits.borrow(),
                    if failure == 1 {
                        vec![0, 2]
                    } else {
                        vec![0, 2, 1]
                    }
                );
                assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 9u32.into());
                assert_eq!(visits.borrow().len(), if failure == 1 { 2 } else { 3 });
            }
        }
    }
    Ok(())
}

#[test]
fn clear_during_lea_keeps_both_active_owners_until_their_paths_finish() -> Result<(), String> {
    for arch in ARCHES {
        for failure in [false, true] {
            let (mut owner, base, mut memory) = memory_fixture(arch)?;
            let (memory_life, register_life, tail) = (Rc::new(()), Rc::new(()), Rc::new(()));
            let (memory_weak, register_weak, tail_weak) = (
                Rc::downgrade(&memory_life),
                Rc::downgrade(&register_life),
                Rc::downgrade(&tail),
            );
            let visits = Rc::new(RefCell::new(Vec::new()));
            let trace = visits.clone();
            let captured_base = base.clone();
            owner.on_memory_read_mut(CallbackId(0), move |owner, cell| {
                let _keep_alive = &memory_life;
                trace.borrow_mut().push(0);
                cell.displacement_mut()
                    .set_value(16, captured_base.get_size())?;
                owner.write_register(&captured_base, &512u32.into(), false)
            });
            let trace = visits.clone();
            let (memory_probe, register_probe) = (memory_weak.clone(), register_weak.clone());
            owner.on_register_read(CallbackId(1), move |owner, _| {
                let _keep_alive = &register_life;
                trace.borrow_mut().push(1);
                owner.clear_callbacks();
                assert!(memory_probe.upgrade().is_some());
                assert!(register_probe.upgrade().is_some());
                assert!(tail_weak.upgrade().is_none());
                let nested_trace = trace.clone();
                owner.on_memory_read(CallbackId(0), move |_, _| {
                    nested_trace.borrow_mut().push(3);
                    Ok(())
                });
                let nested_trace = trace.clone();
                owner.on_register_read(CallbackId(1), move |_, _| {
                    nested_trace.borrow_mut().push(4);
                    Ok(())
                });
                if failure {
                    Err("clear refresh failed".into())
                } else {
                    Ok(())
                }
            });
            owner.on_memory_read(CallbackId(2), move |_, _| {
                let _keep_alive = &tail;
                Err("cleared LEA tail ran".into())
            });
            let result = owner.read_memory_with_lea(&mut memory, true);
            assert_eq!(*visits.borrow(), [0, 1]);
            assert!(memory_weak.upgrade().is_none());
            assert!(register_weak.upgrade().is_none());
            if failure {
                assert_eq!(result.err().as_deref(), Some("clear refresh failed"));
                assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 9u32.into());
                assert_eq!(*visits.borrow(), [0, 1]);
                owner.read_register(&base, true)?;
                assert_eq!(*visits.borrow(), [0, 1]);
            } else {
                assert_eq!(result?, 77u32.into());
                assert_eq!(memory.address(), 528);
                assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 77u32.into());
                assert_eq!(*visits.borrow(), [0, 1, 3, 4]);
            }
        }
    }
    Ok(())
}

#[test]
fn scoped_clear_exposes_empty_defined_guard_without_architecture() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    owner.on_symbolic_simplification(CallbackId(0), |owner, node| {
        owner.clear_callbacks();
        let empty = owner.process_ast_callbacks(CallbackKind::MemoryRead, node)?;
        assert!(
            empty
                .as_ref()
                .zip(node)
                .is_some_and(|(left, right)| left.ptr_eq(right))
        );
        assert!(
            owner
                .process_ast_callbacks(CallbackKind::MemoryRead, None)?
                .is_none()
        );
        owner.on_register_read(CallbackId(1), |_, _| Ok(()));
        assert_eq!(
            owner
                .process_ast_callbacks(CallbackKind::MemoryRead, node)
                .err()
                .as_deref(),
            Some(
                "Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism."
            )
        );
        Ok(node.cloned())
    });
    owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?;
    assert_eq!(owner.architecture(), None);
    Ok(())
}
