//! Scoped removal preserves live traversal; active erasure uses the approved safe extension.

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
            _ => $owner.on_symbolic_simplification(CallbackId($id), move |owner, node| {
                body(owner)?;
                Ok(node.cloned())
            }),
        }
    }};
}

macro_rules! invoke {
    ($owner:expr, $register:expr, $kind:expr) => {{
        match $kind {
            0 => $owner.read_byte(4096, true).map(|_| ()),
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
fn every_kind_relocates_same_id_anchors_and_releases_erased_captures() -> Result<(), String> {
    for arch in ARCHES {
        for (kind, callback_kind) in KINDS.into_iter().enumerate() {
            let (mut owner, register) = configured(arch)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let first = Rc::new(());
            let weak_first = Rc::downgrade(&first);
            let later = Rc::new(());
            let weak_later = Rc::downgrade(&later);
            let trace = visits.clone();
            hook!(owner, kind, 0, move |_: &mut CallbackContext<'_>| {
                let _keep_alive = &first;
                trace.borrow_mut().push(0);
                Ok(())
            });
            let trace = visits.clone();
            let armed = Cell::new(true);
            hook!(owner, kind, 0, move |owner: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(1);
                if armed.replace(false) {
                    owner.remove_callback(callback_kind, CallbackId(0))?;
                    owner.remove_callback(callback_kind, CallbackId(2))?;
                    assert!(weak_first.upgrade().is_none());
                    assert!(weak_later.upgrade().is_none());
                    let trace = trace.clone();
                    hook!(owner, kind, 4, move |_: &mut CallbackContext<'_>| {
                        trace.borrow_mut().push(4);
                        Ok(())
                    });
                }
                Ok(())
            });
            let trace = visits.clone();
            hook!(owner, kind, 2, move |_: &mut CallbackContext<'_>| {
                let _keep_alive = &later;
                trace.borrow_mut().push(2);
                Ok(())
            });
            let trace = visits.clone();
            hook!(owner, kind, 2, move |_: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(3);
                Ok(())
            });
            invoke!(owner, &register, kind)?;
            assert_eq!(*visits.borrow(), [0, 1, 3, 4]);
            invoke!(owner, &register, kind)?;
            assert_eq!(*visits.borrow(), [0, 1, 3, 4, 1, 3, 4]);
        }
    }
    Ok(())
}

#[test]
fn nested_removal_relocates_the_suspended_ancestor_cursor() -> Result<(), String> {
    for arch in ARCHES {
        for (outer, outer_kind) in KINDS.into_iter().enumerate() {
            let inner = (outer + 1) % 5;
            let (mut owner, register) = configured(arch)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let trace = visits.clone();
            hook!(owner, outer, 0, move |_: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(0);
                Ok(())
            });
            let trace = visits.clone();
            let nested_register = register.clone();
            hook!(owner, outer, 1, move |owner: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(1);
                invoke!(owner, &nested_register, inner)
            });
            let trace = visits.clone();
            hook!(owner, outer, 2, move |_: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(2);
                Ok(())
            });
            let trace = visits.clone();
            hook!(owner, inner, 9, move |owner: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(9);
                owner.remove_callback(outer_kind, CallbackId(0))?;
                owner.remove_callback(outer_kind, CallbackId(2))?;
                let trace = trace.clone();
                hook!(owner, outer, 3, move |_: &mut CallbackContext<'_>| {
                    trace.borrow_mut().push(3);
                    Ok(())
                });
                Ok(())
            });
            invoke!(owner, &register, outer)?;
            assert_eq!(*visits.borrow(), [0, 1, 9, 3]);
        }
    }
    Ok(())
}

#[test]
fn missing_removal_is_catchable_and_failure_suppression_survives_idle_clear() -> Result<(), String>
{
    for (kind, callback_kind) in KINDS.into_iter().enumerate() {
        for caught in [false, true] {
            let (mut owner, register) = configured(Architecture::Arm32)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let trace = visits.clone();
            hook!(owner, kind, 0, move |owner: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(0);
                let result = owner.remove_callback(callback_kind, CallbackId(99));
                assert_eq!(
                    result.as_ref().err().map(String::as_str),
                    Some("Unable to find callback for removal")
                );
                if caught { Ok(()) } else { result }
            });
            let trace = visits.clone();
            hook!(owner, kind, 1, move |_: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(1);
                Ok(())
            });
            let result = invoke!(owner, &register, kind);
            assert_eq!(result.is_ok(), caught);
            assert_eq!(*visits.borrow(), if caught { vec![0, 1] } else { vec![0] });
            owner.clear_callbacks();
            let trace = visits.clone();
            hook!(owner, kind, 2, move |_: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(2);
                Ok(())
            });
            invoke!(owner, &register, kind)?;
            assert_eq!(visits.borrow().last() == Some(&2), caught || kind == 4);
        }
    }
    Ok(())
}

#[test]
fn symbolic_throw_and_null_commit_prior_erasure_for_unsuppressed_retry() -> Result<(), String> {
    for null in [false, true] {
        let mut owner = ArmContext::new();
        let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
        let visits = Rc::new(RefCell::new(Vec::new()));
        let trace = visits.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |_, node| {
            trace.borrow_mut().push(0);
            Ok(node.cloned())
        });
        let trace = visits.clone();
        let armed = Cell::new(true);
        owner.on_symbolic_simplification(CallbackId(1), move |owner, node| {
            trace.borrow_mut().push(1);
            if armed.replace(false) {
                owner.remove_callback(CallbackKind::SymbolicSimplification, CallbackId(0))?;
                return if null {
                    Ok(None)
                } else {
                    Err("removal failed".into())
                };
            }
            Ok(node.cloned())
        });
        let trace = visits.clone();
        owner.on_symbolic_simplification(CallbackId(2), move |_, node| {
            trace.borrow_mut().push(2);
            Ok(node.cloned())
        });
        let error = owner
            .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))
            .err()
            .ok_or("Missing failure")?;
        assert_eq!(
            error,
            if null {
                "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
            } else {
                "removal failed"
            }
        );
        let result = owner
            .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?
            .ok_or("Missing result")?;
        assert!(result.ptr_eq(&node));
        assert_eq!(*visits.borrow(), [0, 1, 1, 2]);
        assert_eq!(owner.architecture(), None);
    }
    Ok(())
}

#[test]
fn refresh_erasure_preserves_memory_tail_lea_and_failure_retry() -> Result<(), String> {
    for arch in ARCHES {
        for failure in [false, true] {
            let (mut owner, base) = configured(arch)?;
            owner.write_register(&base, &256u32.into(), false)?;
            owner.write_byte(264, 9, false)?;
            owner.write_byte(528, 77, false)?;
            let mut memory = MemoryAccess::new(0, 1)?;
            *memory.base_mut() = base.clone();
            memory.displacement_mut().set_value(8, base.get_size())?;
            owner.init_lea_ast(&mut memory, true)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let ready = Rc::new(Cell::new(false));
            let trace = visits.clone();
            owner.on_memory_read(CallbackId(0), move |_, _| {
                trace.borrow_mut().push(0);
                Ok(())
            });
            let (trace, captured_base, refresh) = (visits.clone(), base.clone(), ready.clone());
            let armed = Cell::new(true);
            owner.on_memory_read_mut(CallbackId(1), move |owner, cell| {
                trace.borrow_mut().push(1);
                if armed.replace(false) {
                    cell.displacement_mut()
                        .set_value(16, captured_base.get_size())?;
                    owner.write_register(&captured_base, &512u32.into(), false)?;
                    refresh.set(true);
                }
                Ok(())
            });
            let trace = visits.clone();
            owner.on_memory_read(CallbackId(2), move |_, cell| {
                assert_eq!(cell.address(), 528);
                trace.borrow_mut().push(2);
                Ok(())
            });
            let trace = visits.clone();
            owner.on_register_read(CallbackId(9), move |owner, _| {
                if !ready.replace(false) {
                    return Ok(());
                }
                trace.borrow_mut().push(9);
                owner.remove_callback(CallbackKind::MemoryRead, CallbackId(0))?;
                let trace = trace.clone();
                owner.on_memory_read(CallbackId(3), move |_, _| {
                    trace.borrow_mut().push(3);
                    Ok(())
                });
                if failure {
                    Err("refresh removal failed".into())
                } else {
                    Ok(())
                }
            });
            let result = owner.read_memory_with_lea(&mut memory, true);
            if failure {
                assert_eq!(result.err().as_deref(), Some("refresh removal failed"));
                assert_eq!(*visits.borrow(), [0, 1, 9]);
                assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 9u32.into());
                assert_eq!(*visits.borrow(), [0, 1, 9]);
            } else {
                assert_eq!(result?, 77u32.into());
                assert_eq!(*visits.borrow(), [0, 1, 9, 2, 3]);
                assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 77u32.into());
                assert_eq!(*visits.borrow(), [0, 1, 9, 2, 3, 1, 2, 3]);
            }
        }
    }
    Ok(())
}

#[test]
fn rust_extension_self_erasure_ends_only_the_current_successful_traversal() -> Result<(), String> {
    for (kind, callback_kind) in KINDS.into_iter().enumerate() {
        let (mut owner, register) = configured(Architecture::Aarch64)?;
        let visits = Rc::new(RefCell::new(Vec::new()));
        let life = Rc::new(());
        let weak = Rc::downgrade(&life);
        let captured_weak = weak.clone();
        let trace = visits.clone();
        hook!(owner, kind, 0, move |owner: &mut CallbackContext<'_>| {
            let _keep_alive = &life;
            trace.borrow_mut().push(0);
            owner.remove_callback(callback_kind, CallbackId(0))?;
            assert!(captured_weak.upgrade().is_some());
            let trace = trace.clone();
            hook!(owner, kind, 2, move |_: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(2);
                Ok(())
            });
            Ok(())
        });
        let trace = visits.clone();
        hook!(owner, kind, 1, move |_: &mut CallbackContext<'_>| {
            trace.borrow_mut().push(1);
            Ok(())
        });
        invoke!(owner, &register, kind)?;
        assert_eq!(*visits.borrow(), [0]);
        assert!(weak.upgrade().is_none());
        invoke!(owner, &register, kind)?;
        assert_eq!(*visits.borrow(), [0, 1, 2]);
    }
    Ok(())
}

#[test]
fn rust_extension_erased_memory_anchor_survives_through_lea_refresh() -> Result<(), String> {
    let (mut owner, base) = configured(Architecture::Arm32)?;
    owner.write_register(&base, &256u32.into(), false)?;
    owner.write_byte(528, 77, false)?;
    let mut memory = MemoryAccess::new(0, 1)?;
    *memory.base_mut() = base.clone();
    memory.displacement_mut().set_value(8, base.get_size())?;
    owner.init_lea_ast(&mut memory, true)?;
    let life = Rc::new(());
    let weak = Rc::downgrade(&life);
    let captured_base = base.clone();
    owner.on_memory_read_mut(CallbackId(0), move |owner, cell| {
        let _keep_alive = &life;
        cell.displacement_mut()
            .set_value(16, captured_base.get_size())?;
        owner.write_register(&captured_base, &512u32.into(), false)
    });
    let captured_weak = weak.clone();
    owner.on_register_read(CallbackId(9), move |owner, _| {
        owner.remove_callback(CallbackKind::MemoryRead, CallbackId(0))?;
        assert!(captured_weak.upgrade().is_some());
        Ok(())
    });
    owner.on_memory_read(CallbackId(1), |_, _| {
        Err("tail must wait for another traversal".into())
    });
    assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 77u32.into());
    assert_eq!(memory.address(), 528);
    assert!(weak.upgrade().is_none());
    Ok(())
}

#[test]
fn rust_extension_nested_erasure_ends_the_affected_ancestor_only() -> Result<(), String> {
    let (mut owner, register) = configured(Architecture::Aarch64)?;
    let visits = Rc::new(RefCell::new(Vec::new()));
    let trace = visits.clone();
    owner.on_register_read(CallbackId(0), move |owner, _| {
        trace.borrow_mut().push(0);
        owner.read_byte(4096, true).map(|_| ())
    });
    let trace = visits.clone();
    owner.on_register_read(CallbackId(1), move |_, _| {
        trace.borrow_mut().push(1);
        Ok(())
    });
    let trace = visits.clone();
    owner.on_memory_read(CallbackId(9), move |owner, _| {
        trace.borrow_mut().push(9);
        owner.remove_callback(CallbackKind::RegisterRead, CallbackId(0))?;
        Ok(())
    });
    let trace = visits.clone();
    owner.on_memory_read(CallbackId(10), move |_, _| {
        trace.borrow_mut().push(10);
        Ok(())
    });
    owner.read_register(&register, true)?;
    assert_eq!(*visits.borrow(), [0, 9, 10]);
    owner.read_register(&register, true)?;
    assert_eq!(*visits.borrow(), [0, 9, 10, 1]);
    Ok(())
}
