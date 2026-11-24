//! Binding-free concretization boundaries, lifetime, isolation and callback failure prefixes.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{cell::Cell, rc::Rc};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];
const NO_SYMBOLIC: &str = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.";

fn seed(arch: Architecture, storage: u8) -> Result<(ArmContext, Register, Register), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    let first = owner.register(if arch == Architecture::Arm32 {
        "r0"
    } else {
        "x0"
    })?;
    let second = owner.register(if arch == Architecture::Arm32 {
        "r1"
    } else {
        "x1"
    })?;
    owner.write_register(&first, &19u32.into(), false)?;
    owner.write_register(&second, &23u32.into(), false)?;
    owner.write_memory_area(4096, &[48, 49, 50, 51], false)?;
    owner.set_mode(Mode::AlignedMemory, storage & 1 != 0);
    owner.set_mode(Mode::MemoryArray, storage & 2 != 0);
    drop(owner.symbolize_register(&first, "first".into())?);
    drop(owner.symbolize_register(&second, "second".into())?);
    drop(owner.symbolize_memory(&mut MemoryAccess::new(4096, 4)?, "bytes".into())?);
    Ok((owner, first, second))
}

#[test]
fn explicit_unconfigured_controls_check_symbolic_before_metadata() {
    let mut owner = ArmContext::new();
    assert_eq!(
        owner.concretize_register(&Register::default()),
        Err(NO_SYMBOLIC.into())
    );
    assert_eq!(owner.concretize_all_registers(), Err(NO_SYMBOLIC.into()));
    assert_eq!(owner.concretize_all_memory(), Err(NO_SYMBOLIC.into()));
    assert_eq!(
        owner.write_register(&Register::default(), &0u32.into(), false),
        Err("Context::checkArchitecture(): You must define an architecture.".into())
    );
}

#[test]
fn aliases_clear_only_the_parent_and_invalid_or_foreign_parents_do_nothing() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, first, second) = seed(arch, 0)?;
        let mut other = ArmContext::new();
        other.set_architecture(if arch == Architecture::Arm32 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        });
        let foreign = other.register(if arch == Architecture::Arm32 {
            "x0"
        } else {
            "r0"
        })?;
        owner.concretize_register(&Register::default())?;
        owner.concretize_register(&foreign)?;
        assert!(owner.symbolic_register(&first)?.is_some());
        let alias = owner.register(if arch == Architecture::Arm32 {
            "r0"
        } else {
            "w0"
        })?;
        owner.concretize_register(&alias)?;
        assert!(owner.symbolic_register(&first)?.is_none());
        assert!(owner.symbolic_register(&second)?.is_some());
        assert_eq!(owner.symbolic_registry()?.symbolic_memory().len(), 4);
        assert_eq!(owner.read_register(&first, false)?, 19u32.into());
    }
    Ok(())
}

#[test]
fn all_controls_do_not_read_allocate_dispatch_or_change_other_domains() -> Result<(), String> {
    for arch in ARCHES {
        for storage in 0..4 {
            for memory in [false, true] {
                let (mut owner, first, second) = seed(arch, storage)?;
                owner.set_register_taint(&first, true)?;
                owner.set_memory_taint(&MemoryAccess::new(4096, 1)?, true)?;
                let before = owner.symbolic_registry()?.next_expression_id();
                owner.on_register_read(CallbackId(0), |_, _| Err("unexpected GET register".into()));
                owner.on_memory_read(CallbackId(0), |_, _| Err("unexpected GET memory".into()));
                owner.on_register_write(CallbackId(0), |_, _, _| {
                    Err("unexpected SET register".into())
                });
                owner.on_memory_write(CallbackId(0), |_, _, _| Err("unexpected SET memory".into()));
                owner.on_symbolic_simplification(CallbackId(0), |_, _| {
                    Err("unexpected allocation".into())
                });
                for _ in 0..2 {
                    if memory {
                        owner.concretize_all_memory()?;
                    } else {
                        owner.concretize_all_registers()?;
                    }
                }
                assert_eq!(owner.symbolic_registry()?.next_expression_id(), before);
                assert_eq!(owner.symbolic_register(&first)?.is_some(), memory);
                assert_eq!(owner.symbolic_register(&second)?.is_some(), memory);
                assert_eq!(
                    owner.symbolic_registry()?.symbolic_memory().is_empty(),
                    memory
                );
                assert_eq!(
                    owner.symbolic_registry()?.current_memory_array().is_some(),
                    storage & 2 != 0 && !memory
                );
                assert_eq!(owner.read_register(&first, false)?, 19u32.into());
                assert_eq!(
                    owner.read_memory_area(4096, 4, false)?,
                    vec![48, 49, 50, 51]
                );
                assert!(owner.taint_engine()?.is_register_tainted(&first));
                assert!(owner.taint_engine()?.is_memory_range_tainted(4096, 1));
                assert_eq!(owner.is_mode_enabled(Mode::MemoryArray), storage & 2 != 0);
                assert_eq!(owner.is_mode_enabled(Mode::AlignedMemory), storage & 1 != 0);
                owner.clear_callbacks();
                let next = owner.symbolize_register(&first, "next".into())?;
                assert_eq!(next.borrow().get_id(), 3);
                assert_eq!(owner.symbolic_registry()?.next_expression_id(), before + 1);
            }
        }
    }
    Ok(())
}

#[test]
fn scoped_clears_remain_committed_after_callback_error_and_suppressed_retry() -> Result<(), String>
{
    for arch in ARCHES {
        for memory in [false, true] {
            let (mut owner, first, _) = seed(arch, 3)?;
            let calls = Rc::new(Cell::new(0));
            let seen = calls.clone();
            owner.on_register_read(CallbackId(0), move |scoped, _| {
                seen.set(seen.get() + 1);
                assert!(scoped.is_mode_enabled(Mode::MemoryArray));
                assert!(!scoped.taint_engine()?.is_memory_range_tainted(4096, 1));
                if memory {
                    scoped.concretize_all_memory()?;
                } else {
                    scoped.concretize_all_registers()?;
                }
                Err("after clear".into())
            });
            assert_eq!(owner.read_register(&first, true), Err("after clear".into()));
            assert_eq!(owner.read_register(&first, true)?, 19u32.into());
            assert_eq!(calls.get(), 1);
            assert_eq!(owner.symbolic_register(&first)?.is_some(), memory);
            assert_eq!(
                owner.symbolic_registry()?.symbolic_memory().is_empty(),
                memory
            );
        }
    }
    Ok(())
}

#[test]
fn copied_expression_and_reference_owners_survive_clear_then_expire_on_release()
-> Result<(), String> {
    for arch in ARCHES {
        for memory in [false, true] {
            let (mut owner, first, _) = seed(arch, 2)?;
            let expression = if memory {
                owner
                    .symbolic_registry()?
                    .current_memory_array()
                    .ok_or("Missing array")?
            } else {
                owner.symbolic_register(&first)?.ok_or("Missing register")?
            };
            let id = expression.id();
            let reference = AstContext::reference(&owner.ast_context(), expression.clone())?;
            if memory {
                owner.concretize_all_memory()?;
            } else {
                owner.concretize_all_registers()?;
            }
            assert!(owner.symbolic_registry()?.expression_exists(id));
            drop(expression);
            assert!(owner.symbolic_registry()?.expression_exists(id));
            drop(reference);
            assert!(!owner.symbolic_registry()?.expression_exists(id));
        }
    }
    Ok(())
}

#[test]
fn cleared_aligned_cache_cannot_override_subsequent_symbolic_bytes() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, _, _) = seed(arch, 1)?;
        owner.concretize_all_memory()?;
        owner.write_memory_area(4096, &[1, 2, 3, 4], false)?;
        let variable = owner.symbolize_memory(&mut MemoryAccess::new(4096, 4)?, "new".into())?;
        owner.set_concrete_memory_variable(&variable, 0x88776655u32.into())?;
        let root = owner.memory_ast(&mut MemoryAccess::new(4096, 4)?)?;
        assert_eq!(root.evaluate(), 0x88776655u32.into());
    }
    Ok(())
}
