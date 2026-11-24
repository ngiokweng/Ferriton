//! Scoped registration preserves live traversal, nested dispatch and committed failures.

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

fn invoke(owner: &mut ArmContext, register: &Register, kind: usize) -> Result<(), String> {
    match kind {
        0 => {
            owner.read_byte(4096, true)?;
        }
        1 => {
            owner.read_register(register, true)?;
        }
        2 => owner.write_byte(4096, 19, true)?,
        _ => owner.write_register(register, &19u32.into(), true)?,
    }
    Ok(())
}

macro_rules! concrete_hook {
    ($owner:expr, $kind:expr, $id:expr, $hook:expr) => {{
        let hook = $hook;
        match $kind {
            0 => $owner.on_memory_read(CallbackId($id), move |owner, _| hook(owner)),
            1 => $owner.on_register_read(CallbackId($id), move |owner, _| hook(owner)),
            2 => $owner.on_memory_write(CallbackId($id), move |owner, _, _| hook(owner)),
            _ => $owner.on_register_write(CallbackId($id), move |owner, _, _| hook(owner)),
        }
    }};
}

#[test]
fn all_concrete_kinds_visit_appends_after_the_existing_tail_and_suppress_reentry()
-> Result<(), String> {
    for arch in ARCHES {
        for kind in 0..4 {
            let (mut owner, register) = configured(arch)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let trace = visits.clone();
            let nested_register = register.clone();
            let armed = Cell::new(true);
            concrete_hook!(owner, kind, 0, move |owner: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(0);
                if armed.replace(false) {
                    for token in 2..4 {
                        let trace = trace.clone();
                        concrete_hook!(owner, kind, 1, move |_: &mut CallbackContext<'_>| {
                            trace.borrow_mut().push(token);
                            Ok(())
                        });
                    }
                    match kind {
                        0 => {
                            owner.read_byte(4096, true)?;
                        }
                        1 => {
                            owner.read_register(&nested_register, true)?;
                        }
                        2 => owner.write_byte(4096, 7, true)?,
                        _ => owner.write_register(&nested_register, &7u32.into(), true)?,
                    }
                }
                Ok(())
            });
            let trace = visits.clone();
            concrete_hook!(owner, kind, 1, move |_: &mut CallbackContext<'_>| {
                trace.borrow_mut().push(1);
                Ok(())
            });
            invoke(&mut owner, &register, kind)?;
            assert_eq!(*visits.borrow(), [0, 1, 2, 3]);
            invoke(&mut owner, &register, kind)?;
            assert_eq!(*visits.borrow(), [0, 1, 2, 3, 0, 1, 2, 3]);
        }
    }
    Ok(())
}

#[test]
fn guarded_symbolic_reentry_includes_chained_equal_identity_appends() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    let visits = Rc::new(RefCell::new(Vec::new()));
    let trace = visits.clone();
    let armed = Cell::new(true);
    owner.on_symbolic_simplification(CallbackId(0), move |owner, node| {
        trace.borrow_mut().push(0);
        if armed.replace(false) {
            let trace = trace.clone();
            let once = Cell::new(true);
            owner.on_symbolic_simplification(CallbackId(1), move |owner, node| {
                trace.borrow_mut().push(2);
                if once.replace(false) {
                    let trace = trace.clone();
                    owner.on_symbolic_simplification(CallbackId(1), move |_, node| {
                        trace.borrow_mut().push(3);
                        Ok(node.cloned())
                    });
                }
                Ok(node.cloned())
            });
            owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, node)?;
        }
        Ok(node.cloned())
    });
    let trace = visits.clone();
    owner.on_symbolic_simplification(CallbackId(1), move |_, node| {
        trace.borrow_mut().push(1);
        Ok(node.cloned())
    });
    assert!(
        owner
            .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?
            .ok_or("Missing node")?
            .ptr_eq(&node)
    );
    assert_eq!(*visits.borrow(), [0, 0, 1, 2, 3, 1, 2, 3]);
    assert_eq!(owner.architecture(), None);
    Ok(())
}

#[test]
fn symbolic_throw_and_null_keep_appends_for_the_unsuppressed_retry() -> Result<(), String> {
    for null_return in [false, true] {
        let mut owner = ArmContext::new();
        let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
        let visits = Rc::new(RefCell::new(Vec::new()));
        let trace = visits.clone();
        let armed = Cell::new(true);
        owner.on_symbolic_simplification(CallbackId(0), move |owner, node| {
            trace.borrow_mut().push(0);
            if armed.replace(false) {
                let trace = trace.clone();
                owner.on_symbolic_simplification(CallbackId(2), move |_, node| {
                    trace.borrow_mut().push(2);
                    Ok(node.cloned())
                });
                return if null_return {
                    Ok(None)
                } else {
                    Err("registration failed".into())
                };
            }
            Ok(node.cloned())
        });
        let trace = visits.clone();
        owner.on_symbolic_simplification(CallbackId(1), move |_, node| {
            trace.borrow_mut().push(1);
            Ok(node.cloned())
        });
        let expected = if null_return {
            "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
        } else {
            "registration failed"
        };
        assert_eq!(
            owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))
                .err()
                .as_deref(),
            Some(expected)
        );
        assert_eq!(*visits.borrow(), [0]);
        owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?;
        assert_eq!(*visits.borrow(), [0, 0, 1, 2]);
    }
    Ok(())
}

#[test]
fn concrete_failure_commits_registration_and_keeps_the_kind_suppressed() -> Result<(), String> {
    for arch in ARCHES {
        for kind in 0..4 {
            let (mut owner, register) = configured(arch)?;
            let visits = Rc::new(Cell::new(0));
            let count = visits.clone();
            concrete_hook!(owner, kind, 0, move |owner: &mut CallbackContext<'_>| {
                count.set(count.get() + 1);
                concrete_hook!(owner, kind, 2, |_: &mut CallbackContext<'_>| Err(
                    "appended callback ran".into()
                ));
                Err("registration failed".into())
            });
            assert_eq!(
                invoke(&mut owner, &register, kind).err().as_deref(),
                Some("registration failed")
            );
            invoke(&mut owner, &register, kind)?;
            assert_eq!(visits.get(), 1);
            let callback_kind = [
                CallbackKind::MemoryRead,
                CallbackKind::RegisterRead,
                CallbackKind::MemoryWrite,
                CallbackKind::RegisterWrite,
            ][kind];
            owner.remove_callback(callback_kind, CallbackId(2))?;
            if kind == 2 {
                assert_eq!(owner.read_byte(4096, false)?, 19);
            }
            if kind == 3 {
                assert_eq!(owner.read_register(&register, false)?, 19u32.into());
            }
        }
    }
    Ok(())
}

#[test]
fn unconfigured_symbolic_callback_can_register_every_typed_delegate() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = ArmContext::new();
        let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
        let visits = Rc::new(RefCell::new(Vec::new()));
        let trace = visits.clone();
        let armed = Cell::new(true);
        owner.on_symbolic_simplification(CallbackId(0), move |owner, node| {
            if armed.replace(false) {
                let (a, b, c, d, e, f) = (
                    trace.clone(),
                    trace.clone(),
                    trace.clone(),
                    trace.clone(),
                    trace.clone(),
                    trace.clone(),
                );
                owner.on_memory_read(CallbackId(1), move |_, _| {
                    a.borrow_mut().push(1);
                    Ok(())
                });
                owner.on_memory_read_mut(CallbackId(1), move |_, mem| {
                    b.borrow_mut().push(2);
                    mem.set_address(4097);
                    Ok(())
                });
                owner.on_register_read(CallbackId(1), move |_, _| {
                    c.borrow_mut().push(3);
                    Ok(())
                });
                owner.on_memory_write(CallbackId(1), move |_, _, _| {
                    d.borrow_mut().push(4);
                    Ok(())
                });
                owner.on_register_write(CallbackId(1), move |_, _, _| {
                    e.borrow_mut().push(5);
                    Ok(())
                });
                owner.on_symbolic_simplification(CallbackId(1), move |_, node| {
                    f.borrow_mut().push(6);
                    Ok(node.cloned())
                });
            }
            Ok(node.cloned())
        });
        owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&node))?;
        assert_eq!(*visits.borrow(), [6]);
        owner.set_architecture(arch);
        let register = owner.register(if arch == Architecture::Arm32 {
            "r0"
        } else {
            "x0"
        })?;
        owner.write_byte(4097, 23, false)?;
        let mut memory = MemoryAccess::new(4096, 1)?;
        assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 23u32.into());
        owner.read_register(&register, true)?;
        owner.write_byte(4096, 19, true)?;
        owner.write_register(&register, &19u32.into(), true)?;
        assert_eq!(*visits.borrow(), [6, 1, 2, 3, 4, 5]);
    }
    Ok(())
}

#[test]
fn appended_mutable_read_observes_refresh_between_each_callback() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, base) = configured(arch)?;
        owner.write_register(&base, &256u32.into(), false)?;
        let mut memory = MemoryAccess::new(0, 1)?;
        *memory.base_mut() = base.clone();
        memory.displacement_mut().set_value(8, base.get_size())?;
        owner.init_lea_ast(&mut memory, true)?;
        let held = memory.lea().ok_or("Missing LEA")?;
        owner.write_byte(792, 77, false)?;
        let first_base = base.clone();
        owner.on_memory_read_mut(CallbackId(0), move |owner, mem| {
            assert_eq!(mem.address(), 264);
            let base = first_base.clone();
            owner.on_memory_read_mut(CallbackId(2), move |owner, mem| {
                assert_eq!(mem.address(), 528);
                assert_eq!(
                    mem.lea().ok_or("Missing added LEA")?.evaluate(),
                    528u32.into()
                );
                mem.displacement_mut().set_value(24, base.get_size())?;
                owner.write_register(&base, &768u32.into(), false)
            });
            mem.displacement_mut()
                .set_value(16, first_base.get_size())?;
            owner.write_register(&first_base, &512u32.into(), false)
        });
        owner.on_memory_read(CallbackId(1), |_, mem| {
            assert_eq!(mem.address(), 528);
            assert_eq!(
                mem.lea().ok_or("Missing tail LEA")?.evaluate(),
                528u32.into()
            );
            Ok(())
        });
        assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 77u32.into());
        assert_eq!(memory.address(), 792);
        assert_eq!(held.evaluate(), 264u32.into());
        assert!(!held.ptr_eq(&memory.lea().ok_or("Missing final LEA")?));
    }
    Ok(())
}

#[test]
fn memory_registration_survives_callback_and_lea_refresh_failures() -> Result<(), String> {
    for arch in ARCHES {
        for refresh_error in [false, true] {
            let (mut owner, base) = configured(arch)?;
            owner.write_register(&base, &256u32.into(), false)?;
            let mut memory = MemoryAccess::new(0, 1)?;
            *memory.base_mut() = base.clone();
            memory.displacement_mut().set_value(8, base.get_size())?;
            owner.init_lea_ast(&mut memory, true)?;
            owner.write_byte(264, 9, false)?;
            let held = memory.lea().ok_or("Missing LEA")?;
            owner.on_memory_read_mut(CallbackId(1), move |owner, mem| {
                owner.on_memory_read(CallbackId(2), |_, _| Err("appended callback ran".into()));
                mem.displacement_mut().set_value(16, base.get_size())?;
                if refresh_error {
                    Ok(())
                } else {
                    Err("callback failed".into())
                }
            });
            if refresh_error {
                owner.on_register_read(CallbackId(3), |_, _| Err("refresh failed".into()));
            }
            let expected = if refresh_error {
                "refresh failed"
            } else {
                "callback failed"
            };
            assert_eq!(
                owner
                    .read_memory_with_lea(&mut memory, true)
                    .err()
                    .as_deref(),
                Some(expected)
            );
            assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 9u32.into());
            assert_eq!(memory.address(), 264);
            assert_eq!(memory.displacement().get_value(), 16);
            assert!(memory.lea().ok_or("Missing retained LEA")?.ptr_eq(&held));
            owner.remove_callback(CallbackKind::MemoryRead, CallbackId(2))?;
        }
    }
    Ok(())
}
