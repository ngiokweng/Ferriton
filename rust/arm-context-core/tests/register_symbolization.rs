//! Callback stages, failure timing and weak ownership in direct register symbolization.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, Instruction};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn context(arch: Architecture) -> Result<(ArmContext, Register), String> {
    let mut context = ArmContext::new();
    context.set_architecture(arch);
    let register = context.register(if arch == Architecture::Arm32 {
        "r0"
    } else {
        "x0"
    })?;
    context.write_register(&register, &3u32.into(), false)?;
    Ok((context, register))
}

fn instruction() -> InstructionHandle {
    Rc::new(RefCell::new(Instruction::default()))
}

#[test]
fn variable_publication_precedes_both_writes_and_expression_reservation() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, register) = context(arch)?;
        let stages = Rc::new(RefCell::new(Vec::new()));
        let seen = stages.clone();
        context.on_register_read(CallbackId(1), move |owner, _| {
            assert!(owner.symbolic_registry_mut()?.variables().is_empty());
            assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
            seen.borrow_mut().push("read");
            Ok(())
        });
        let (seen, target) = (stages.clone(), register.clone());
        context.on_register_write(CallbackId(1), move |owner, _, value| {
            assert_eq!(*value, 3u32.into());
            let variable = owner.symbolic_registry()?.variable(0)?;
            assert_eq!(
                owner
                    .symbolic_registry()?
                    .concrete_variable_value(&variable)?,
                3u32.into()
            );
            assert_eq!(owner.read_register(&target, false)?, 3u32.into());
            if owner.symbolic_register(&target)?.is_none() {
                assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
                seen.borrow_mut().push("variable-write");
            } else {
                assert!(owner.symbolic_registry()?.expression_exists(0));
                seen.borrow_mut().push("assignment-write");
            }
            Ok(())
        });
        let seen = stages.clone();
        context.on_symbolic_simplification(CallbackId(1), move |owner, node| {
            assert_eq!(owner.symbolic_registry()?.next_expression_id(), 1);
            assert!(!owner.symbolic_registry()?.expression_exists(0));
            seen.borrow_mut().push("symbolic");
            Ok(node.cloned())
        });
        let variable = context.symbolize_register(&register, "雪".into())?;
        assert_eq!(variable.borrow().get_alias(), "雪");
        assert_eq!(
            *stages.borrow(),
            ["read", "variable-write", "symbolic", "assignment-write"]
        );
    }
    Ok(())
}

#[test]
fn preservation_read_sees_zero_variable_and_selects_callback_replacement_owner()
-> Result<(), String> {
    for arch in ARCHES {
        let (mut context, scalar) = context(arch)?;
        let child = if arch == Architecture::Arm32 {
            Register::new(
                scalar.get_id(),
                "low-byte".into(),
                scalar.get_parent(),
                7,
                0,
                true,
            )?
        } else {
            context.register("b0")?
        };
        let parent = context.register_by_id(child.get_parent())?;
        context.write_register(&parent, &0x7fu32.into(), false)?;
        let (count, target, inst) = (Cell::new(0), parent.clone(), instruction());
        let effects = inst.clone();
        context.on_register_read(CallbackId(1), move |owner, _| {
            count.set(count.get() + 1);
            if count.get() == 2 {
                let variable = owner.symbolic_registry()?.variable(0)?;
                assert_eq!(
                    owner
                        .symbolic_registry()?
                        .concrete_variable_value(&variable)?,
                    0u32.into()
                );
                assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
                let root = AstContext::bitvector(
                    &owner.ast_context(),
                    0xab03u32.into(),
                    target.get_bit_size(),
                )?;
                owner.create_register_expression(&effects, &root, &target, "replacement".into())?;
            }
            Ok(())
        });
        let variable = context.symbolize_register(&child, "outer".into())?;
        assert_eq!(variable.borrow().get_id(), 0);
        assert_eq!(context.read_register(&parent, false)?, 0xab7fu32.into());
        assert_eq!(
            context
                .symbolic_register(&parent)?
                .ok_or("Missing parent")?
                .id(),
            1
        );
        assert!(context.symbolic_registry()?.expression_exists(0));
        assert_eq!(inst.borrow().expressions().len(), 1);
    }
    Ok(())
}

#[test]
fn first_write_failure_consumes_only_the_variable_and_suppresses_retries() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, register) = context(arch)?;
        context.on_register_write(CallbackId(1), |owner, _, _| {
            assert!(owner.symbolic_registry()?.variable(0).is_ok());
            Err("first write".into())
        });
        assert_eq!(
            context
                .symbolize_register(&register, String::new())
                .err()
                .as_deref(),
            Some("first write")
        );
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 0);
        assert!(context.symbolic_registry_mut()?.variables().is_empty());
        let variable = context.symbolize_register(&register, "retry".into())?;
        assert_eq!(variable.borrow().get_id(), 1);
        assert_eq!(
            context
                .symbolic_register(&register)?
                .ok_or("Missing parent")?
                .id(),
            0
        );
    }
    Ok(())
}

#[test]
fn second_write_failure_retains_the_installed_owner_and_variable() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, register) = context(arch)?;
        let writes = Cell::new(0);
        context.on_register_write(CallbackId(1), move |_, _, _| {
            writes.set(writes.get() + 1);
            if writes.get() == 2 {
                Err("second write".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(
            context
                .symbolize_register(&register, String::new())
                .err()
                .as_deref(),
            Some("second write")
        );
        assert_eq!(
            context
                .symbolic_register(&register)?
                .ok_or("Missing parent")?
                .id(),
            0
        );
        let variable = context.symbolic_registry()?.variable(0)?;
        assert_eq!(
            context
                .symbolic_registry()?
                .concrete_variable_value(&variable)?,
            3u32.into()
        );
        assert_eq!(context.read_register(&register, false)?, 3u32.into());
        let retry = context.symbolize_register(&register, "retry".into())?;
        assert_eq!(retry.borrow().get_id(), 1);
    }
    Ok(())
}

#[test]
fn read_failures_distinguish_initial_and_preservation_id_consumption() -> Result<(), String> {
    for fail_at in [1, 2] {
        let (mut context, _) = context(Architecture::Aarch64)?;
        let child = context.register("w0")?;
        let reads = Cell::new(0);
        context.on_register_read(CallbackId(1), move |_, _| {
            reads.set(reads.get() + 1);
            if reads.get() == fail_at {
                Err("read failure".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(
            context
                .symbolize_register(&child, String::new())
                .err()
                .as_deref(),
            Some("read failure")
        );
        assert!(context.symbolic_registry_mut()?.variables().is_empty());
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 0);
        let retry = context.symbolize_register(&child, String::new())?;
        assert_eq!(retry.borrow().get_id(), (fail_at - 1) as usize);
    }
    Ok(())
}

#[test]
fn immutable_checks_follow_reads_and_unconfigured_checks_precede_them() -> Result<(), String> {
    let (mut configured, register) = context(Architecture::Aarch64)?;
    let mut unconfigured = ArmContext::new();
    assert_eq!(
        unconfigured
            .symbolize_register(&register, String::new())
            .err()
            .as_deref(),
        Some(
            "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
        )
    );
    let immutable = configured.register("xzr")?;
    let seen = Rc::new(Cell::new(0));
    let reads = seen.clone();
    configured.on_register_read(CallbackId(1), move |_, _| {
        reads.set(reads.get() + 1);
        Ok(())
    });
    assert_eq!(
        configured
            .symbolize_register(&immutable, String::new())
            .err()
            .as_deref(),
        Some("SymbolicEngine::symbolizeRegister(): This register is immutable")
    );
    assert_eq!(seen.get(), 1);
    assert!(configured.symbolic_registry_mut()?.variables().is_empty());
    assert_eq!(configured.symbolic_registry()?.next_expression_id(), 0);
    Ok(())
}

#[test]
fn symbolic_errors_consume_both_ids_without_installing_an_owner() -> Result<(), String> {
    for arch in ARCHES {
        for null in [false, true] {
            let (mut context, register) = context(arch)?;
            context.on_symbolic_simplification(CallbackId(1), move |owner, _| {
                if null {
                    Ok(None)
                } else {
                    Ok(Some(AstContext::bitvector(
                        &owner.ast_context(),
                        1u32.into(),
                        1,
                    )?))
                }
            });
            let error = context
                .symbolize_register(&register, String::new())
                .err()
                .ok_or("Expected error")?;
            assert!(error.contains(if null {
                "nullptr"
            } else {
                "not equal to the target register"
            }));
            assert_eq!(context.symbolic_registry()?.next_expression_id(), 1);
            assert!(context.symbolic_register(&register)?.is_none());
            assert_eq!(
                context.symbolic_registry()?.variable(0).err().as_deref(),
                Some("SymbolicEngine::getSymbolicVariable(): This symbolic variable is dead.")
            );
            assert!(context.symbolic_registry_mut()?.variables().is_empty());
            assert_eq!(
                context.symbolic_registry()?.variable(0).err().as_deref(),
                Some("SymbolicEngine::getSymbolicVariable(): Unregistred symbolic variable.")
            );
        }
    }
    Ok(())
}

#[test]
fn caller_held_variable_borrow_is_an_explicit_value_update_error() -> Result<(), String> {
    let (mut context, register) = context(Architecture::Aarch64)?;
    let variable = context.symbolize_register(&register, String::new())?;
    let held = variable.borrow_mut();
    assert_eq!(
        context
            .set_concrete_register_variable(&variable, 5u32.into())
            .err()
            .as_deref(),
        Some("Symbolic variable is already borrowed during value update.")
    );
    drop(held);
    assert_eq!(
        context
            .symbolic_registry()?
            .concrete_variable_value(&variable)?,
        3u32.into()
    );
    assert_eq!(context.read_register(&register, false)?, 3u32.into());
    Ok(())
}

#[test]
fn insertion_temporary_retains_value_until_the_final_write_returns() -> Result<(), String> {
    for arch in ARCHES {
        for replace_before in [false, true] {
            let (mut context, register) = context(arch)?;
            if replace_before {
                context.on_symbolic_simplification(CallbackId(1), |owner, node| {
                    Ok(Some(AstContext::bitvector(
                        &owner.ast_context(),
                        2u32.into(),
                        node.ok_or("Missing node")?.bitvector_size(),
                    )?))
                });
            }
            let (count, target) = (Cell::new(0), register.clone());
            context.on_register_write(CallbackId(1), move |owner, _, value| {
                count.set(count.get() + 1);
                if count.get() == 2 {
                    let expression = owner.symbolic_register(&target)?.ok_or("Missing owner")?;
                    expression.set_root(&AstContext::bitvector(
                        &owner.ast_context(),
                        0u32.into(),
                        target.get_bit_size(),
                    )?)?;
                    let variable = owner.symbolic_registry()?.variable(0)?;
                    assert_eq!(
                        owner
                            .symbolic_registry()?
                            .concrete_variable_value(&variable)?,
                        3u32.into()
                    );
                    assert_eq!(
                        *value,
                        if replace_before {
                            2u32.into()
                        } else {
                            3u32.into()
                        }
                    );
                }
                Ok(())
            });
            let variable = context.symbolize_register(&register, String::new())?;
            assert_eq!(
                context
                    .symbolic_registry()?
                    .concrete_variable_value(&variable)
                    .err()
                    .as_deref(),
                Some("AstContext::getVariableValue(): This symbolic variable is dead.")
            );
            assert_eq!(
                context.read_register(&register, false)?,
                if replace_before {
                    2u32.into()
                } else {
                    3u32.into()
                }
            );
            assert_eq!(context.symbolic_registry_mut()?.variables().len(), 1);
            drop(variable);
            assert!(context.symbolic_registry_mut()?.variables().is_empty());
        }
    }
    Ok(())
}

#[test]
fn final_write_callback_owner_changes_do_not_change_returned_variable_or_captured_value()
-> Result<(), String> {
    for arch in ARCHES {
        for replace in [false, true] {
            let (mut context, register) = context(arch)?;
            let (writes, parent, inst) = (Cell::new(0), register.clone(), instruction());
            context.on_register_write(CallbackId(1), move |owner, _, _| {
                writes.set(writes.get() + 1);
                if writes.get() == 2 {
                    if replace {
                        let node = AstContext::bitvector(
                            &owner.ast_context(),
                            9u32.into(),
                            parent.get_bit_size(),
                        )?;
                        owner.create_register_expression(&inst, &node, &parent, "nested".into())?;
                    } else {
                        owner.concretize_register(&parent)?;
                    }
                }
                Ok(())
            });
            let variable = context.symbolize_register(&register, String::new())?;
            assert_eq!(variable.borrow().get_id(), 0);
            assert_eq!(context.read_register(&register, false)?, 3u32.into());
            let owner = context.symbolic_register(&register)?;
            assert_eq!(
                owner.as_ref().map(|expr| expr.id()),
                if replace { Some(1) } else { None }
            );
            if let Some(owner) = owner {
                assert_eq!(owner.root()?.evaluate(), 9u32.into());
            }
            assert!(
                context
                    .symbolic_registry()?
                    .concrete_variable_value(&variable)
                    .is_err()
            );
        }
    }
    Ok(())
}

#[test]
fn callback_free_seed_remains_separate_from_the_new_public_operation() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, register) = context(arch)?;
        context.on_register_read(CallbackId(1), |_, _| Err("read callback".into()));
        context.on_register_write(CallbackId(1), |_, _, _| Err("write callback".into()));
        context.on_symbolic_simplification(CallbackId(1), |_, _| Err("symbolic callback".into()));
        let seed = context.symbolize_register_without_callbacks(&register, "seed".into())?;
        assert_eq!(seed.borrow().get_id(), 0);
        assert_eq!(
            context
                .symbolize_register(&register, String::new())
                .err()
                .as_deref(),
            Some("read callback")
        );
    }
    Ok(())
}

#[test]
fn oversized_synthetic_register_values_consume_a_variable_before_the_first_write()
-> Result<(), String> {
    let (mut context, register) = context(Architecture::Arm32)?;
    context.write_register(&register, &0x12345678u32.into(), false)?;
    let byte = Register::new(
        register.get_id(),
        "byte".into(),
        register.get_parent(),
        7,
        0,
        true,
    )?;
    context.on_register_write(CallbackId(1), |_, _, _| Err("unexpected write".into()));
    assert_eq!(
        context
            .symbolize_register(&byte, String::new())
            .err()
            .as_deref(),
        Some(
            "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable."
        )
    );
    assert_eq!(context.symbolic_registry()?.next_expression_id(), 0);
    assert!(context.symbolic_registry_mut()?.variables().is_empty());
    context.symbolize_register_without_callbacks(&register, "probe".into())?;
    assert_eq!(
        context.symbolic_registry()?.variable(1)?.borrow().get_id(),
        1
    );
    Ok(())
}
