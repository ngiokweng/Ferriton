//! Real scoped Thumb observations and their ordering around pending access and LEA work.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, NodeHandle};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn setup(arch: Architecture) -> Result<(ArmContext, [Register; 3], NodeHandle), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    let names = if arch == Architecture::Arm32 {
        ["r0", "r1"]
    } else {
        ["x0", "x1"]
    };
    let registers = [
        owner.register(names[0])?,
        owner.register(names[1])?,
        owner.register("pc")?,
    ];
    owner.write_register(&registers[0], &19u32.into(), false)?;
    owner.write_register(&registers[1], &23u32.into(), false)?;
    owner.write_byte(4096, 48, false)?;
    owner.write_byte(27, 77, false)?;
    drop(owner.symbolize_register(&registers[0], "retained register".into())?);
    drop(owner.symbolize_memory(&mut MemoryAccess::new(4096, 1)?, "retained memory".into())?);
    owner.set_register_taint(&registers[0], true)?;
    owner.set_memory_taint(&MemoryAccess::new(4096, 1)?, true)?;
    let held = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    Ok((owner, registers, held))
}

macro_rules! hook {
    ($owner:expr, $kind:expr, $body:expr) => {{
        let body = $body;
        match $kind {
            0 => $owner.on_memory_read(CallbackId(0), move |owner, _| body(owner)),
            1 => $owner.on_register_read(CallbackId(0), move |owner, _| body(owner)),
            2 => $owner.on_memory_write(CallbackId(0), move |owner, _, _| body(owner)),
            3 => $owner.on_register_write(CallbackId(0), move |owner, _, _| body(owner)),
            4 => $owner.on_symbolic_simplification(CallbackId(0), move |owner, node| {
                body(owner)?;
                Ok(node.cloned())
            }),
            _ => $owner.on_memory_read_mut(CallbackId(0), move |owner, _| body(owner)),
        }
    }};
}

macro_rules! invoke {
    ($owner:expr, $registers:expr, $node:expr, $kind:expr) => {{
        match $kind {
            0 | 5 => $owner.read_byte(4096, true).map(|value| value.to_string()),
            1 => $owner
                .read_register(&$registers[0], true)
                .map(|value| value.to_string()),
            2 => $owner
                .write_byte(8192, 71, true)
                .map(|()| "write".to_owned()),
            3 => $owner
                .write_register(&$registers[2], &4096u32.into(), true)
                .map(|()| "write".to_owned()),
            _ => $owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some($node))
                .map(|node| node.map_or_else(|| "null".into(), |node| node.evaluate().to_string())),
        }
    }};
}

#[test]
fn all_callback_facades_observe_immediate_thumb_and_preserve_unrelated_state() -> Result<(), String>
{
    for arch in ARCHES {
        for kind in 0..6 {
            for initial in [false, true] {
                for target in [false, true] {
                    for changing_slot in 0..2 {
                        let (mut owner, registers, held) = setup(arch)?;
                        owner.set_thumb(initial);
                        let ast = owner.ast_context();
                        let seed = owner
                            .symbolic_register(&registers[0])?
                            .ok_or("Missing seed")?;
                        let next = owner.symbolic_registry()?.next_expression_id();
                        let trace = Rc::new(RefCell::new(Vec::new()));
                        let lives = [Rc::new(()), Rc::new(())];
                        let weak = lives.each_ref().map(Rc::downgrade);
                        for (slot, life) in lives.into_iter().enumerate() {
                            let (trace, registers, ast, seed, weak) = (
                                trace.clone(),
                                registers.clone(),
                                ast.clone(),
                                seed.clone(),
                                weak.clone(),
                            );
                            hook!(owner, kind, move |ctx: &mut CallbackContext<'_>| {
                                let _keep_alive = &life;
                                let before = if slot <= changing_slot {
                                    initial
                                } else {
                                    target
                                };
                                assert_eq!(ctx.is_thumb(), arch == Architecture::Arm32 && before);
                                trace.borrow_mut().push(slot);
                                if slot == changing_slot {
                                    for _ in 0..2 {
                                        ctx.set_thumb(target);
                                        assert_eq!(
                                            ctx.is_thumb(),
                                            arch == Architecture::Arm32 && target
                                        );
                                        assert_eq!(
                                            ctx.read_register(&registers[2], false)?,
                                            0u32.into()
                                        );
                                    }
                                }
                                assert!(Rc::ptr_eq(&ast, &ctx.ast_context()));
                                assert!(
                                    seed.ptr_eq(
                                        &ctx.symbolic_register(&registers[0])?
                                            .ok_or("Missing retained seed")?
                                    )
                                );
                                assert_eq!(seed.root()?.evaluate(), 19u32.into());
                                assert_eq!(ctx.symbolic_registry()?.next_expression_id(), next);
                                assert!(ctx.is_mode_enabled(Mode::PcTrackingSymbolic));
                                assert!(ctx.taint_engine()?.is_register_tainted(&registers[0]));
                                assert!(ctx.taint_engine()?.is_memory_range_tainted(4096, 1));
                                assert_eq!(ctx.read_register(&registers[1], false)?, 23u32.into());
                                assert_eq!(ctx.read_byte(4096, false)?, 48);
                                assert!(weak.iter().all(|life| life.upgrade().is_some()));
                                Ok(())
                            });
                        }
                        let result = invoke!(owner, registers, &held, kind)?;
                        assert_eq!(*trace.borrow(), [0, 1]);
                        assert_eq!(owner.is_thumb(), arch == Architecture::Arm32 && target);
                        assert_eq!(
                            result,
                            match kind {
                                0 | 5 => "48",
                                1 => "19",
                                4 => "7",
                                _ => "write",
                            }
                        );
                        assert_eq!(
                            owner.read_register(&registers[2], false)?,
                            (if kind == 3 { 4096u32 } else { 0 }).into()
                        );
                        assert_eq!(
                            owner.read_byte(8192, false)?,
                            if kind == 2 { 71 } else { 0 }
                        );
                        assert_eq!(held.evaluate(), 7u32.into());
                        owner.clear_callbacks();
                        assert!(weak.iter().all(|life| life.upgrade().is_none()));
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn pending_pc_write_uses_the_last_callback_flag_and_arm32_bit_zero_rule() -> Result<(), String> {
    for arch in ARCHES {
        for initial in [false, true] {
            for first in [false, true] {
                for last in [false, true] {
                    for odd in [0u32, 1] {
                        let (mut owner, registers, _) = setup(arch)?;
                        owner.set_thumb(initial);
                        let trace = Rc::new(RefCell::new(Vec::new()));
                        for value in [first, last] {
                            let (trace, pc) = (trace.clone(), registers[2].clone());
                            owner.on_register_write(
                                CallbackId(0),
                                move |ctx, register, pending| {
                                    assert_eq!(register.get_id(), pc.get_id());
                                    assert_eq!(*pending, (4096 + odd).into());
                                    assert_eq!(ctx.read_register(&pc, false)?, 0u32.into());
                                    ctx.set_thumb(value);
                                    trace.borrow_mut().push(ctx.is_thumb());
                                    Ok(())
                                },
                            );
                        }
                        owner.write_register(&registers[2], &(4096 + odd).into(), true)?;
                        assert_eq!(
                            *trace.borrow(),
                            [
                                arch == Architecture::Arm32 && first,
                                arch == Architecture::Arm32 && last
                            ]
                        );
                        assert_eq!(
                            owner.is_thumb(),
                            arch == Architecture::Arm32 && (last || odd == 1)
                        );
                        assert_eq!(
                            owner.read_register(&registers[2], false)?,
                            (4096 + if arch == Architecture::Arm32 { 0 } else { odd }).into()
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn committed_setter_survives_errors_and_existing_concrete_suppression() -> Result<(), String> {
    for arch in ARCHES {
        for kind in 0..6 {
            let (mut owner, registers, held) = setup(arch)?;
            let calls = Rc::new(Cell::new(0));
            let seen = calls.clone();
            hook!(owner, kind, move |ctx: &mut CallbackContext<'_>| {
                seen.set(seen.get() + 1);
                ctx.set_thumb(true);
                assert_eq!(ctx.is_thumb(), arch == Architecture::Arm32);
                Err("after Thumb update".into())
            });
            assert_eq!(
                invoke!(owner, registers, &held, kind).err().as_deref(),
                Some("after Thumb update")
            );
            assert_eq!(owner.is_thumb(), arch == Architecture::Arm32);
            assert_eq!(owner.read_register(&registers[2], false)?, 0u32.into());
            assert_eq!(owner.read_byte(8192, false)?, 0);
            let retry = invoke!(owner, registers, &held, kind);
            if kind == 4 {
                assert_eq!(retry.err().as_deref(), Some("after Thumb update"));
                assert_eq!(calls.get(), 2);
            } else {
                retry?;
                assert_eq!(calls.get(), 1);
            }
        }
        let (mut owner, registers, _) = setup(arch)?;
        owner.set_thumb(true);
        let calls = Rc::new(Cell::new(0));
        let seen = calls.clone();
        owner.on_register_write(CallbackId(0), move |ctx, _, _| {
            seen.set(seen.get() + 1);
            ctx.set_thumb(false);
            Err("before odd PC commit".into())
        });
        assert!(
            owner
                .write_register(&registers[2], &4097u32.into(), true)
                .is_err()
        );
        assert!(!owner.is_thumb());
        assert_eq!(owner.read_register(&registers[2], false)?, 0u32.into());
        owner.write_register(&registers[2], &4097u32.into(), true)?;
        assert_eq!(owner.is_thumb(), arch == Architecture::Arm32);
        assert_eq!(calls.get(), 1);
    }
    Ok(())
}

#[test]
fn unconfigured_symbolic_callbacks_query_false_and_ignore_repeated_setters() -> Result<(), String> {
    for failure in 0..3 {
        let mut owner = ArmContext::new();
        let held = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
        let ast = owner.ast_context();
        owner.set_thumb(true);
        assert!(!owner.is_thumb());
        let calls = Rc::new(Cell::new(0));
        let seen = calls.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |ctx, node| {
            seen.set(seen.get() + 1);
            assert!(!ctx.is_thumb());
            for value in [true, true, false] {
                ctx.set_thumb(value);
                assert!(!ctx.is_thumb());
            }
            assert!(Rc::ptr_eq(&ast, &ctx.ast_context()));
            match failure {
                1 => Err("unconfigured callback failure".into()),
                2 => Ok(None),
                _ => Ok(node.cloned()),
            }
        });
        for _ in 0..2 {
            let result =
                owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&held));
            match failure {
                1 => assert_eq!(
                    result.err().as_deref(),
                    Some("unconfigured callback failure")
                ),
                2 => assert_eq!(
                    result.err().as_deref(),
                    Some(
                        "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
                    )
                ),
                _ => assert!(result?.ok_or("Missing node")?.ptr_eq(&held)),
            }
        }
        assert_eq!(calls.get(), 2);
        assert_eq!(owner.architecture(), None);
        assert!(!owner.is_thumb());
    }
    Ok(())
}

#[test]
fn symbolic_null_keeps_flag_change_and_allows_a_new_dispatch() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, _, held) = setup(arch)?;
        let first = Rc::new(Cell::new(true));
        let seen = first.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |ctx, node| {
            let initial = seen.replace(false);
            ctx.set_thumb(initial);
            assert_eq!(ctx.is_thumb(), arch == Architecture::Arm32 && initial);
            Ok(if initial { None } else { node.cloned() })
        });
        assert_eq!(
            owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&held))
                .err()
                .as_deref(),
            Some(
                "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
            )
        );
        assert_eq!(owner.is_thumb(), arch == Architecture::Arm32);
        assert!(
            owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&held))?
                .ok_or("Missing node")?
                .ptr_eq(&held)
        );
        assert!(!owner.is_thumb());
    }
    Ok(())
}

#[test]
fn nested_same_kind_is_suppressed_and_cross_kind_observes_current_flag() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, registers, _) = setup(arch)?;
        let trace = Rc::new(RefCell::new(Vec::new()));
        let (seen, register) = (trace.clone(), registers[0].clone());
        owner.on_memory_read(CallbackId(0), move |ctx, _| {
            ctx.set_thumb(true);
            seen.borrow_mut().push(("memory", ctx.is_thumb()));
            assert_eq!(ctx.read_byte(4096, true)?, 48);
            assert_eq!(ctx.read_register(&register, true)?, 19u32.into());
            assert!(!ctx.is_thumb());
            Ok(())
        });
        let seen = trace.clone();
        owner.on_register_read(CallbackId(0), move |ctx, _| {
            seen.borrow_mut().push(("register", ctx.is_thumb()));
            ctx.set_thumb(false);
            assert_eq!(ctx.read_byte(4096, true)?, 48);
            Ok(())
        });
        assert_eq!(owner.read_byte(4096, true)?, 48);
        assert_eq!(
            *trace.borrow(),
            [
                ("memory", arch == Architecture::Arm32),
                ("register", arch == Architecture::Arm32)
            ]
        );
        assert!(!owner.is_thumb());
    }
    Ok(())
}

#[test]
fn successful_lea_refresh_observes_real_thumb_between_memory_callbacks() -> Result<(), String> {
    for arch in ARCHES {
        for mutable in [false, true] {
            let (mut owner, registers, _) = setup(arch)?;
            let mut memory = MemoryAccess::new(0, 1)?;
            *memory.base_mut() = registers[1].clone();
            memory
                .displacement_mut()
                .set_value(4, registers[1].get_size())?;
            owner.init_lea_ast(&mut memory, true)?;
            let held = memory.lea().ok_or("Missing initial LEA")?;
            if mutable {
                owner.on_memory_read_mut(CallbackId(0), |ctx, _| {
                    ctx.set_thumb(true);
                    Ok(())
                });
            } else {
                owner.on_memory_read(CallbackId(0), |ctx, _| {
                    ctx.set_thumb(true);
                    Ok(())
                });
            }
            let calls = Rc::new(Cell::new(0));
            let seen = calls.clone();
            owner.on_register_read(CallbackId(0), move |ctx, _| {
                assert_eq!(
                    ctx.is_thumb(),
                    arch == Architecture::Arm32 && seen.get() == 0
                );
                seen.set(seen.get() + 1);
                ctx.set_thumb(false);
                Ok(())
            });
            let before = held.clone();
            owner.on_memory_read(CallbackId(0), move |ctx, memory| {
                assert!(!ctx.is_thumb());
                assert_eq!(memory.address(), 27);
                assert!(!before.ptr_eq(&memory.lea().ok_or("Missing refreshed LEA")?));
                Ok(())
            });
            assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 77u32.into());
            assert_eq!(calls.get(), 2);
            assert!(!owner.is_thumb());
            assert_eq!(held.evaluate(), 27u32.into());
        }
    }
    Ok(())
}

#[test]
fn callback_and_lea_failures_preserve_thumb_with_existing_retry_flags() -> Result<(), String> {
    for arch in ARCHES {
        for mutable in [false, true] {
            for callback_fails in [false, true] {
                let (mut owner, registers, _) = setup(arch)?;
                let mut memory = MemoryAccess::new(0, 1)?;
                *memory.base_mut() = registers[1].clone();
                memory
                    .displacement_mut()
                    .set_value(4, registers[1].get_size())?;
                owner.init_lea_ast(&mut memory, true)?;
                let held = memory.lea().ok_or("Missing initial LEA")?;
                let calls = Rc::new(Cell::new(0));
                let seen = calls.clone();
                let body = move |ctx: &mut CallbackContext<'_>| {
                    seen.set(seen.get() + 1);
                    ctx.set_thumb(true);
                    if callback_fails {
                        Err("memory error".into())
                    } else {
                        Ok(())
                    }
                };
                if mutable {
                    owner.on_memory_read_mut(CallbackId(0), move |ctx, _| body(ctx));
                } else {
                    owner.on_memory_read(CallbackId(0), move |ctx, _| body(ctx));
                }
                let register_calls = Rc::new(Cell::new(0));
                let seen = register_calls.clone();
                owner.on_register_read(CallbackId(0), move |ctx, _| {
                    assert_eq!(ctx.is_thumb(), arch == Architecture::Arm32);
                    seen.set(seen.get() + 1);
                    Err("register error".into())
                });
                assert_eq!(
                    owner
                        .read_memory_with_lea(&mut memory, true)
                        .err()
                        .as_deref(),
                    Some(if callback_fails {
                        "memory error"
                    } else {
                        "register error"
                    })
                );
                assert_eq!(owner.is_thumb(), arch == Architecture::Arm32);
                assert_eq!(memory.address(), 27);
                assert!(held.ptr_eq(&memory.lea().ok_or("Missing retained LEA")?));
                assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 77u32.into());
                assert_eq!(calls.get(), 1);
                assert_eq!(register_calls.get(), u32::from(!callback_fails));
                if !callback_fails {
                    assert_eq!(owner.read_register(&registers[1], true)?, 23u32.into());
                    assert_eq!(register_calls.get(), 1);
                }
            }
        }
    }
    Ok(())
}
