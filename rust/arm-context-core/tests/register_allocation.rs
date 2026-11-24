//! Callback-safe register allocation, weak lifetimes and cross-callback continuations.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, Instruction, OperandWrapper};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn instruction() -> InstructionHandle {
    Rc::new(RefCell::new(Instruction::default()))
}

fn context(architecture: Architecture) -> Result<(ArmContext, Register), String> {
    let mut context = ArmContext::new();
    context.set_architecture(architecture);
    let register = context.register(if architecture == Architecture::Arm32 {
        "r0"
    } else {
        "x0"
    })?;
    Ok((context, register))
}

#[test]
fn register_callbacks_run_between_reservation_and_publication() -> Result<(), String> {
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut context, register) = context(architecture)?;
        let instruction = instruction();
        context.on_symbolic_simplification(CallbackId(1), |owner, node| {
            assert_eq!(owner.symbolic_registry()?.next_expression_id(), 1);
            assert!(!owner.symbolic_registry_mut()?.expression_exists(0));
            let width = node.ok_or("Missing callback node")?.bitvector_size();
            Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                42u32.into(),
                width,
            )?))
        });
        let root =
            AstContext::bitvector(&context.ast_context(), 3u32.into(), register.get_bit_size())?;
        let expression = context.create_expression(
            &instruction,
            &root,
            &OperandWrapper::from_register(&register),
            "register".into(),
        )?;
        assert_eq!(expression.id(), 0);
        assert_eq!(expression.root()?.evaluate(), 42u32.into());
        assert_eq!(context.read_register(&register, false)?, 42u32.into());
        let instruction = instruction.borrow();
        assert!(
            instruction
                .writes()
                .groups()
                .flat_map(|group| group.members())
                .any(|entry| entry.node().is_some_and(|node| node.ptr_eq(&root)))
        );
    }
    Ok(())
}

#[test]
fn write_root_replacement_expires_extension_auxiliaries_before_attachment() -> Result<(), String> {
    let (mut context, parent) = context(Architecture::Aarch64)?;
    let register = context.register("w0")?;
    let instruction = instruction();
    context.set_mode(Mode::AstOptimizations, true);
    context.on_register_write(CallbackId(1), move |owner, _, value| {
        assert_eq!(*value, 1u32.into());
        assert_eq!(owner.read_register(&parent, false)?, 0u32.into());
        assert!(owner.symbolic_registry()?.expression_exists(0));
        let expression = owner
            .symbolic_register(&parent)?
            .ok_or("Missing installed owner")?;
        assert_eq!(expression.id(), 1);
        let replacement = AstContext::bitvector(&owner.ast_context(), 0u32.into(), 64)?;
        expression.set_root(&replacement)
    });
    let root = AstContext::bitvector(&context.ast_context(), 1u32.into(), 32)?;
    let expression =
        context.create_register_expression(&instruction, &root, &register, "outer".into())?;
    assert_eq!(expression.id(), 1);
    assert_eq!(expression.root()?.evaluate(), 0u32.into());
    assert_eq!(context.read_register(&register, false)?, 1u32.into());
    assert!(!context.symbolic_registry()?.expression_exists(0));
    assert_eq!(instruction.borrow().expressions().len(), 1);
    Ok(())
}

#[test]
fn nested_allocations_keep_duplicate_attachments_and_return_the_actual_tail() -> Result<(), String>
{
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut context, register) = context(architecture)?;
        let instruction = instruction();
        let nested_instruction = instruction.clone();
        let fired = Cell::new(false);
        context.on_symbolic_simplification(CallbackId(1), move |owner, node| {
            if !fired.replace(true) {
                nested_instruction.borrow_mut().set_address(0x500);
                let nested = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
                owner.create_volatile_expression(
                    &nested_instruction,
                    Some(&nested),
                    "nested".into(),
                )?;
            }
            Ok(node.cloned())
        });
        let root =
            AstContext::bitvector(&context.ast_context(), 3u32.into(), register.get_bit_size())?;
        let returned =
            context.create_register_expression(&instruction, &root, &register, "outer".into())?;
        assert_eq!(returned.id(), 1);
        assert_eq!(
            context
                .symbolic_register(&register)?
                .ok_or("Missing register")?
                .id(),
            0
        );
        let instruction = instruction.borrow();
        assert_eq!(
            instruction
                .expressions()
                .iter()
                .map(|value| value.id())
                .collect::<Vec<_>>(),
            [1, 0, 1]
        );
        assert!(
            instruction
                .expressions()
                .iter()
                .all(|value| value.address() == 0x500)
        );
    }
    Ok(())
}

#[test]
fn wrong_width_replacement_fails_after_reservation_without_installing_an_owner()
-> Result<(), String> {
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut context, register) = context(architecture)?;
        let instruction = instruction();
        context.on_symbolic_simplification(CallbackId(1), |owner, _| {
            Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                1u32.into(),
                1,
            )?))
        });
        let root =
            AstContext::bitvector(&context.ast_context(), 3u32.into(), register.get_bit_size())?;
        let error = context
            .create_register_expression(&instruction, &root, &register, "outer".into())
            .err()
            .ok_or("Expected width error")?;
        assert_eq!(
            error,
            "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register."
        );
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 1);
        assert!(!context.symbolic_registry()?.expression_exists(0));
        assert!(context.symbolic_register(&register)?.is_none());
        assert!(instruction.borrow().writes().is_empty());
        assert_eq!(context.read_register(&register, false)?, 0u32.into());
    }
    Ok(())
}

#[test]
fn insertion_reads_the_owner_replaced_by_its_implicit_read_callback() -> Result<(), String> {
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut context, parent) = context(architecture)?;
        let instruction = instruction();
        let prior_instruction = Rc::new(RefCell::new(Instruction::default()));
        let ast = context.ast_context();
        let old = AstContext::bitvector(&ast, 0x7700u32.into(), parent.get_bit_size())?;
        let _prior =
            context.create_register_expression(&prior_instruction, &old, &parent, "old".into())?;
        let byte = Register::new(
            parent.get_id(),
            "low-byte".into(),
            parent.get_parent(),
            7,
            0,
            true,
        )?;
        let replacement_parent = parent.clone();
        context.on_register_read(CallbackId(1), move |owner, _| {
            let root = AstContext::bitvector(
                &owner.ast_context(),
                0xab00u32.into(),
                replacement_parent.get_bit_size(),
            )?;
            owner.create_register_expression(
                &prior_instruction,
                &root,
                &replacement_parent,
                "read replacement".into(),
            )?;
            Ok(())
        });
        context.on_symbolic_simplification(CallbackId(1), |_, node| Ok(node.cloned()));
        let root = AstContext::bitvector(&ast, 1u32.into(), 8)?;
        let result =
            context.create_register_expression(&instruction, &root, &byte, "outer".into())?;
        assert_eq!(result.id(), 2);
        assert_eq!(result.root()?.evaluate(), 0xab01u32.into());
        assert_eq!(context.read_register(&parent, false)?, 0xab01u32.into());
        assert_eq!(
            instruction
                .borrow()
                .expressions()
                .iter()
                .map(|value| value.id())
                .collect::<Vec<_>>(),
            [1, 2]
        );
    }
    Ok(())
}

#[test]
fn write_owner_removal_or_replacement_preserves_the_captured_physical_value() -> Result<(), String>
{
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        for replace in [false, true] {
            let (mut context, parent) = context(architecture)?;
            let instruction = instruction();
            let ast = context.ast_context();
            let prior = AstContext::bitvector(&ast, 0u32.into(), 8)?;
            context.create_volatile_expression(&instruction, Some(&prior), "prior".into())?;
            let other_instruction = Rc::new(RefCell::new(Instruction::default()));
            let callback_parent = parent.clone();
            let writes = Rc::new(Cell::new(0));
            let count = writes.clone();
            context.on_register_write(CallbackId(1), move |owner, _, value| {
                count.set(count.get() + 1);
                assert_eq!(*value, 3u32.into());
                let current = owner
                    .symbolic_register(&callback_parent)?
                    .ok_or("Missing installed owner")?;
                owner.remove_symbolic_expression(&current)?;
                if replace {
                    let node = AstContext::bitvector(
                        &owner.ast_context(),
                        9u32.into(),
                        callback_parent.get_bit_size(),
                    )?;
                    owner.create_register_expression(
                        &other_instruction,
                        &node,
                        &callback_parent,
                        "write replacement".into(),
                    )?;
                }
                Ok(())
            });
            context.on_symbolic_simplification(CallbackId(1), |_, node| Ok(node.cloned()));
            let root = AstContext::bitvector(&ast, 3u32.into(), parent.get_bit_size())?;
            let result =
                context.create_register_expression(&instruction, &root, &parent, "outer".into())?;
            assert_eq!(writes.get(), 1);
            assert_eq!(context.read_register(&parent, false)?, 3u32.into());
            assert!(!context.symbolic_registry()?.expression_exists(1));
            if replace {
                assert_eq!(result.id(), 2);
                let owner = context
                    .symbolic_register(&parent)?
                    .ok_or("Missing replacement owner")?;
                assert_eq!(owner.id(), 2);
                assert_eq!(owner.root()?.evaluate(), 9u32.into());
                assert_eq!(
                    instruction
                        .borrow()
                        .expressions()
                        .iter()
                        .map(|value| value.id())
                        .collect::<Vec<_>>(),
                    [0, 2]
                );
            } else {
                assert_eq!(result.id(), 0);
                assert!(context.symbolic_register(&parent)?.is_none());
                assert_eq!(instruction.borrow().expressions().len(), 1);
            }
        }
    }
    Ok(())
}

#[test]
fn conflicting_instruction_borrows_return_an_error_after_prior_assignment_effects()
-> Result<(), String> {
    let (mut context, register) = context(Architecture::Arm32)?;
    let instruction = instruction();
    let guard = instruction.borrow();
    context.on_symbolic_simplification(CallbackId(1), |_, node| Ok(node.cloned()));
    let root = AstContext::bitvector(&context.ast_context(), 3u32.into(), 32)?;
    let error = context
        .create_register_expression(&instruction, &root, &register, "outer".into())
        .err()
        .ok_or("Expected borrow error")?;
    assert_eq!(
        error,
        "Instruction is already borrowed during expression creation."
    );
    assert_eq!(context.read_register(&register, false)?, 3u32.into());
    assert_eq!(
        context
            .symbolic_register(&register)?
            .ok_or("Missing assigned owner")?
            .id(),
        0
    );
    assert!(guard.writes().is_empty());
    assert!(guard.expressions().is_empty());
    Ok(())
}

#[test]
fn symbolic_failure_keeps_nested_state_and_does_not_suppress_the_next_callback()
-> Result<(), String> {
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut context, register) = context(architecture)?;
        let instruction = instruction();
        let nested_instruction = instruction.clone();
        let fired = Cell::new(false);
        let visits = Rc::new(Cell::new(0));
        let count = visits.clone();
        context.on_symbolic_simplification(CallbackId(1), move |owner, node| {
            count.set(count.get() + 1);
            if !fired.replace(true) {
                let nested = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
                owner.create_volatile_expression(
                    &nested_instruction,
                    Some(&nested),
                    "nested".into(),
                )?;
                return Err("outer failure".into());
            }
            Ok(node.cloned())
        });
        let root =
            AstContext::bitvector(&context.ast_context(), 3u32.into(), register.get_bit_size())?;
        assert_eq!(
            context
                .create_register_expression(&instruction, &root, &register, "outer".into())
                .err()
                .as_deref(),
            Some("outer failure")
        );
        assert!(!context.symbolic_registry()?.expression_exists(0));
        assert!(context.symbolic_registry()?.expression_exists(1));
        assert!(context.symbolic_register(&register)?.is_none());
        assert!(instruction.borrow().writes().is_empty());
        let result =
            context.create_register_expression(&instruction, &root, &register, "retry".into())?;
        assert_eq!(result.id(), 2);
        assert_eq!(visits.get(), 3);
    }
    Ok(())
}
