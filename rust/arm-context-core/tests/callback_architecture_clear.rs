//! Physical clearing through scoped callbacks, with real CPU/engine state observations.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackContext, CallbackId, CallbackKind,
};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, NodeHandle};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn setup(arch: Architecture) -> Result<(ArmContext, [Register; 2], NodeHandle), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    owner.set_thumb(arch == Architecture::Arm32);
    let names = if arch == Architecture::Arm32 {
        ["r0", "r1"]
    } else {
        ["x0", "x1"]
    };
    let registers = [owner.register(names[0])?, owner.register(names[1])?];
    owner.write_register(&registers[0], &19u32.into(), false)?;
    owner.write_register(&registers[1], &23u32.into(), false)?;
    owner.write_byte(4096, 48, false)?;
    drop(owner.symbolize_register(&registers[0], "retained register".into())?);
    drop(owner.symbolize_memory(&mut MemoryAccess::new(4096, 1)?, "retained memory".into())?);
    owner.set_register_taint(&registers[0], true)?;
    owner.set_memory_taint(&MemoryAccess::new(4096, 1)?, true)?;
    let held = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
    Ok((owner, registers, held))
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
                .write_register(&$registers[1], &71u32.into(), true)
                .map(|()| "write".to_owned()),
            _ => $owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some($node))
                .map(|node| node.map_or_else(|| "null".into(), |node| node.evaluate().to_string())),
        }
    }};
}

#[test]
fn clear_preserves_tail_captures_engines_seeds_taint_and_thumb() -> Result<(), String> {
    for arch in ARCHES {
        for kind in 0..6 {
            for clearing_slot in 0..2 {
                let (mut owner, registers, held) = setup(arch)?;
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
                    hook!(owner, kind, 0, move |ctx: &mut CallbackContext<'_>| {
                        let _keep_alive = &life;
                        trace.borrow_mut().push(slot);
                        if slot == clearing_slot {
                            ctx.clear_architecture()?;
                            ctx.clear_architecture()?;
                            assert_eq!(ctx.read_register(&registers[0], false)?, 0u32.into());
                            assert_eq!(ctx.read_byte(4096, false)?, 0);
                            assert!(Rc::ptr_eq(&ast, &ctx.ast_context()));
                            assert!(
                                seed.ptr_eq(
                                    &ctx.symbolic_register(&registers[0])?
                                        .ok_or("Missing retained seed")?
                                )
                            );
                            assert_eq!(seed.root()?.evaluate(), 19u32.into());
                            assert_eq!(ctx.symbolic_registry()?.next_expression_id(), next);
                            assert!(ctx.taint_engine()?.is_register_tainted(&registers[0]));
                            assert!(ctx.taint_engine()?.is_memory_range_tainted(4096, 1));
                            assert!(weak.iter().all(|life| life.upgrade().is_some()));
                        }
                        Ok(())
                    });
                }
                let value = invoke!(owner, registers, &held, kind)?;
                assert_eq!(*trace.borrow(), [0, 1]);
                assert_eq!(
                    value,
                    match kind {
                        0 | 1 | 5 => "0",
                        4 => "7",
                        _ => "write",
                    }
                );
                assert_eq!(
                    owner.read_register(&registers[1], false)?,
                    (if kind == 3 { 71u32 } else { 0 }).into()
                );
                assert_eq!(
                    owner.read_byte(8192, false)?,
                    if kind == 2 { 71 } else { 0 }
                );
                assert_eq!(owner.is_thumb(), arch == Architecture::Arm32);
                assert!(weak.iter().all(|life| life.upgrade().is_some()));
                owner.clear_callbacks();
                assert!(weak.iter().all(|life| life.upgrade().is_none()));
                assert_eq!(held.evaluate(), 7u32.into());
            }
        }
    }
    Ok(())
}

#[test]
fn committed_clear_survives_callback_errors_and_concrete_retry_is_suppressed() -> Result<(), String>
{
    for arch in ARCHES {
        for kind in 0..6 {
            let (mut owner, registers, held) = setup(arch)?;
            let calls = Rc::new(Cell::new(0));
            let seen = calls.clone();
            hook!(owner, kind, 0, move |ctx: &mut CallbackContext<'_>| {
                seen.set(seen.get() + 1);
                ctx.clear_architecture()?;
                Err("failure after physical clear".into())
            });
            assert_eq!(
                invoke!(owner, registers, &held, kind).err().as_deref(),
                Some("failure after physical clear")
            );
            assert_eq!(owner.read_byte(8192, false)?, 0);
            assert_eq!(owner.read_register(&registers[1], false)?, 0u32.into());
            let retry = invoke!(owner, registers, &held, kind);
            if kind == 4 {
                assert_eq!(retry.err().as_deref(), Some("failure after physical clear"));
                assert_eq!(calls.get(), 2);
            } else {
                retry?;
                assert_eq!(calls.get(), 1);
            }
            assert_eq!(
                owner
                    .symbolic_register(&registers[0])?
                    .ok_or("Missing seed")?
                    .root()?
                    .evaluate(),
                19u32.into()
            );
        }
    }
    Ok(())
}

#[test]
fn symbolic_null_after_clear_keeps_its_error_and_allows_fresh_dispatch() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, registers, held) = setup(arch)?;
        let first = Rc::new(Cell::new(true));
        owner.on_symbolic_simplification(CallbackId(0), move |ctx, node| {
            ctx.clear_architecture()?;
            if first.replace(false) {
                Ok(None)
            } else {
                Ok(node.cloned())
            }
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
        assert_eq!(owner.read_register(&registers[0], false)?, 0u32.into());
        assert!(
            owner
                .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&held))?
                .ok_or("Missing retry node")?
                .ptr_eq(&held)
        );
    }
    Ok(())
}

#[test]
fn unconfigured_error_can_propagate_or_be_caught_without_replacing_ast() -> Result<(), String> {
    for caught in [false, true] {
        let mut owner = ArmContext::new();
        let ast = owner.ast_context();
        let held = AstContext::bitvector(&ast, 7u32.into(), 8)?;
        let retained = ast.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |ctx, node| {
            let error = ctx
                .clear_architecture()
                .err()
                .ok_or("Missing architecture error")?;
            assert_eq!(
                error,
                "Context::checkArchitecture(): You must define an architecture."
            );
            assert!(Rc::ptr_eq(&retained, &ctx.ast_context()));
            if caught {
                Ok(node.cloned())
            } else {
                Err(error)
            }
        });
        for _ in 0..2 {
            let result =
                owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&held));
            if caught {
                assert!(result?.ok_or("Missing node")?.ptr_eq(&held));
            } else {
                assert_eq!(
                    result.err().as_deref(),
                    Some("Context::checkArchitecture(): You must define an architecture.")
                );
            }
        }
        assert!(Rc::ptr_eq(&ast, &owner.ast_context()));
    }
    Ok(())
}

#[test]
fn nested_callbacks_see_zero_state_and_concrete_same_kind_stays_suppressed() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, registers, _) = setup(arch)?;
        let events = Rc::new(RefCell::new(Vec::new()));
        let (trace, reg) = (events.clone(), registers[0].clone());
        owner.on_memory_read(CallbackId(0), move |ctx, _| {
            trace.borrow_mut().push("memory");
            ctx.clear_architecture()?;
            assert_eq!(ctx.read_byte(4096, true)?, 0);
            assert_eq!(ctx.read_register(&reg, true)?, 0u32.into());
            Ok(())
        });
        let trace = events.clone();
        owner.on_register_read(CallbackId(0), move |ctx, _| {
            trace.borrow_mut().push("register");
            assert_eq!(ctx.read_byte(4096, true)?, 0);
            Ok(())
        });
        assert_eq!(owner.read_byte(4096, true)?, 0);
        assert_eq!(*events.borrow(), ["memory", "register"]);
    }
    Ok(())
}

#[test]
fn successful_clear_refreshes_lea_and_numeric_address_before_the_next_callback()
-> Result<(), String> {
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
            assert_eq!(memory.address(), 27);
            if mutable {
                owner.on_memory_read_mut(CallbackId(0), |ctx, _| ctx.clear_architecture());
            } else {
                owner.on_memory_read(CallbackId(0), |ctx, _| ctx.clear_architecture());
            }
            let calls = Rc::new(Cell::new(0));
            let seen = calls.clone();
            owner.on_memory_read(CallbackId(1), move |_, memory| {
                seen.set(seen.get() + 1);
                assert_eq!(memory.address(), 4);
                assert_eq!(
                    memory.lea().ok_or("Missing refreshed LEA")?.evaluate(),
                    4u32.into()
                );
                Ok(())
            });
            assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 0u32.into());
            assert_eq!(memory.address(), 4);
            assert_eq!(held.evaluate(), 27u32.into());
            assert!(!held.ptr_eq(&memory.lea().ok_or("Missing final LEA")?));
            assert_eq!(calls.get(), 1);
            assert_eq!(owner.is_thumb(), arch == Architecture::Arm32);
        }
    }
    Ok(())
}

#[test]
fn callback_failure_skips_refresh_and_refresh_failure_keeps_both_suppression_flags()
-> Result<(), String> {
    for arch in ARCHES {
        for callback_fails in [false, true] {
            let (mut owner, registers, _) = setup(arch)?;
            let mut memory = MemoryAccess::new(0, 1)?;
            *memory.base_mut() = registers[1].clone();
            memory
                .displacement_mut()
                .set_value(4, registers[1].get_size())?;
            owner.init_lea_ast(&mut memory, true)?;
            let held = memory.lea().ok_or("Missing initial LEA")?;
            let memory_calls = Rc::new(Cell::new(0));
            let seen = memory_calls.clone();
            owner.on_memory_read(CallbackId(0), move |ctx, _| {
                seen.set(seen.get() + 1);
                ctx.clear_architecture()?;
                if callback_fails {
                    Err("memory error".into())
                } else {
                    Ok(())
                }
            });
            let register_calls = Rc::new(Cell::new(0));
            let seen = register_calls.clone();
            owner.on_register_read(CallbackId(0), move |_, _| {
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
            assert_eq!(memory.address(), 27);
            assert!(held.ptr_eq(&memory.lea().ok_or("Missing retained LEA")?));
            assert_eq!(owner.read_memory_with_lea(&mut memory, true)?, 0u32.into());
            assert_eq!(memory_calls.get(), 1);
            assert_eq!(register_calls.get(), u32::from(!callback_fails));
            assert_eq!(owner.read_register(&registers[1], false)?, 0u32.into());
            if !callback_fails {
                assert_eq!(owner.read_register(&registers[1], true)?, 0u32.into());
                assert_eq!(register_calls.get(), 1);
            }
        }
    }
    Ok(())
}

#[test]
fn both_real_cpu_cores_retain_exclusive_tags_when_physical_storage_is_cleared() {
    let mut arm = ferriton_arm32_core::Arm32Cpu::new();
    let mut aarch64 = ferriton_aarch64_core::Aarch64Cpu::new();
    arm.set_thumb(true);
    for address in [4096, u64::MAX] {
        arm.set_concrete_memory_area_value(address, &[1, 2]);
        aarch64.set_concrete_memory_area_value(address, &[1, 2]);
        arm.set_memory_exclusive_tag(address, 2, true);
        aarch64.set_memory_exclusive_tag(address, 2, true);
        arm.clear();
        aarch64.clear();
        assert!(arm.is_memory_exclusive(address, 2));
        assert!(aarch64.is_memory_exclusive(address, 2));
        assert_eq!(arm.get_concrete_memory_area_value(address, 2), [0, 0]);
        assert_eq!(aarch64.get_concrete_memory_area_value(address, 2), [0, 0]);
        assert!(arm.is_thumb());
    }
}
