//! Typed callback ordering, reentry and publication boundaries for instruction creation.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, Instruction};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

#[test]
fn callback_removal_returns_previous_tail_without_restoring_owner() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, reg, instruction) = setup(arch)?;
        let input = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), reg.get_bit_size())?;
        let previous =
            ctx.create_volatile_expression(&instruction, Some(&input), "previous".into())?;
        ctx.on_register_write(CallbackId(6), |owner, parent, _| {
            let expression = owner
                .symbolic_register(parent)?
                .ok_or("missing new owner")?;
            owner.remove_symbolic_expression(&expression)
        });
        let returned =
            ctx.create_register_expression(&instruction, &input, &reg, "removed".into())?;
        assert!(returned.ptr_eq(&previous));
        assert!(ctx.symbolic_register(&reg)?.is_none());
        assert_eq!(ctx.read_register(&reg, false)?, BigUint::from(7u32));
        assert_eq!(instruction.borrow().expressions().len(), 1);
        assert_eq!(instruction.borrow().writes().len(), 1);
    }
    Ok(())
}

#[test]
fn immutable_parent_skips_write_callbacks_and_parent_read_errors_do_not_publish()
-> Result<(), String> {
    let (mut ctx, _, instruction) = setup(Architecture::Aarch64)?;
    let zero = ctx.register("wzr")?;
    ctx.on_register_write(CallbackId(7), |_, _, _| {
        Err("zero register must skip writes".into())
    });
    let node = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 32)?;
    let expression = ctx.create_register_expression(&instruction, &node, &zero, "zero".into())?;
    assert_eq!(expression.origin_register().get_name(), "xzr");
    assert!(ctx.symbolic_register(&zero)?.is_none());
    assert_eq!(ctx.read_register(&zero, false)?, BigUint::from(0u32));
    assert_eq!(instruction.borrow().writes().len(), 1);
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, parent, instruction) = setup(arch)?;
        let reg = Register::new(parent.get_id(), "byte".into(), parent.get_id(), 7, 0, true)?;
        let byte = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
        ctx.on_register_read(CallbackId(8), |_, _| Err("parent read failed".into()));
        assert_eq!(
            ctx.create_register_expression(&instruction, &byte, &reg, String::new())
                .err()
                .as_deref(),
            Some("parent read failed")
        );
        assert_eq!(ctx.symbolic_registry()?.next_expression_id(), 0);
        assert!(ctx.symbolic_register(&parent)?.is_none());
        assert!(instruction.borrow().writes().is_empty());
        assert!(instruction.borrow().expressions().is_empty());
    }
    Ok(())
}

fn setup(arch: Architecture) -> Result<(ArmContext, Register, InstructionHandle), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    let reg = ctx.register(if arch == Architecture::Arm32 {
        "r0"
    } else {
        "x0"
    })?;
    ctx.write_register(&reg, &0x12345678u32.into(), false)?;
    Ok((ctx, reg, Rc::new(RefCell::new(Instruction::default()))))
}

#[test]
fn assignment_zero_extends_but_symbolization_preserves_upper_bits() -> Result<(), String> {
    let (mut ctx, parent, instruction) = setup(Architecture::Aarch64)?;
    let reg = ctx.register("w0")?;
    let seed = BigUint::from(0x1122334455667788u64);
    ctx.write_register(&parent, &seed, false)?;
    ctx.symbolize_register_without_callbacks(&reg, "symbolized".into())?;
    let old = ctx
        .symbolic_register(&parent)?
        .ok_or("missing prior owner")?;
    assert_eq!(ctx.register_ast(&parent)?.evaluate(), seed);
    let node = AstContext::bitvector(&ctx.ast_context(), 9u32.into(), 32)?;
    let assigned = ctx.create_register_expression(&instruction, &node, &reg, String::new())?;
    assert!(!assigned.ptr_eq(&old));
    assert_eq!(ctx.read_register(&parent, false)?, BigUint::from(9u32));
    assert_eq!(assigned.root()?.bitvector_size(), 64);
    Ok(())
}

#[test]
fn reentry_returns_nested_tail_and_publishes_exact_shared_aliases() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, reg, instruction) = setup(arch)?;
        let ast = ctx.ast_context();
        let target = instruction.clone();
        let calls = Rc::new(RefCell::new(0));
        let seen = calls.clone();
        ctx.on_register_write(CallbackId(1), move |owner, parent, value| {
            *seen.borrow_mut() += 1;
            assert_eq!(value, &BigUint::from(7u32));
            assert_eq!(
                owner.read_register(parent, false)?,
                BigUint::from(0x12345678u32)
            );
            let installed = owner
                .symbolic_register(parent)?
                .ok_or("missing installed owner")?;
            assert_eq!(installed.root()?.evaluate(), BigUint::from(7u32));
            assert!(target.borrow().expressions().is_empty());
            target.borrow_mut().set_address(0x500);
            target
                .borrow_mut()
                .set_disassembly("callback metadata".into());
            installed.set_tainted(true);
            owner.create_volatile_expression(
                &target,
                Some(&AstContext::bitvector(&ast, 9u32.into(), 8)?),
                "nested".into(),
            )?;
            Ok(())
        });
        let input = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), reg.get_bit_size())?;
        let returned =
            ctx.create_register_expression(&instruction, &input, &reg, "outer".into())?;
        assert_eq!(*calls.borrow(), 1);
        let instruction = instruction.borrow();
        assert_eq!(
            instruction
                .expressions()
                .iter()
                .map(|e| e.id())
                .collect::<Vec<_>>(),
            [1, 0, 1]
        );
        assert!(instruction.expressions()[0].ptr_eq(&returned));
        assert!(instruction.expressions()[2].ptr_eq(&returned));
        assert!(instruction.expressions()[1].is_tainted());
        assert!(!instruction.is_tainted());
        assert_eq!(returned.disassembly(), "0x500: callback metadata");
        returned.set_comment("alias\0中文".into());
        assert_eq!(instruction.expressions()[0].comment(), "alias\0中文");
        assert_eq!(instruction.writes().len(), 1);
        assert!(instruction.reads().is_empty());
        assert_eq!(ctx.read_register(&reg, false)?, BigUint::from(7u32));
    }
    Ok(())
}

#[test]
fn callback_owner_replacement_and_prepared_value_survive() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, reg, instruction) = setup(arch)?;
        let variable = ctx.symbolize_register_without_callbacks(&reg, "source".into())?;
        let input = AstContext::variable(&ctx.ast_context(), variable.clone())?;
        let ast = ctx.ast_context();
        let source = ctx
            .symbolic_variables()?
            .into_values()
            .next()
            .ok_or("missing variable")?;
        let name = source.borrow().get_name().to_owned();
        ctx.on_register_write(CallbackId(2), move |owner, parent, _| {
            AstContext::update_variable(&ast, &name, 99u32.into())?;
            owner.symbolize_register_without_callbacks(parent, "replacement".into())?;
            Ok(())
        });
        let returned =
            ctx.create_register_expression(&instruction, &input, &reg, "outer".into())?;
        let owner = ctx.symbolic_register(&reg)?.ok_or("missing replacement")?;
        assert!(returned.ptr_eq(&owner));
        assert_eq!(returned.id(), 2);
        assert_eq!(input.evaluate(), BigUint::from(99u32));
        assert_eq!(
            ctx.read_register(&reg, false)?,
            BigUint::from(0x12345678u32)
        );
        assert_eq!(instruction.borrow().expressions().len(), 2);
    }
    Ok(())
}

#[test]
fn callback_error_keeps_owner_and_sticky_suppression_without_publication() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, reg, instruction) = setup(arch)?;
        let writes = Rc::new(RefCell::new(0));
        let seen = writes.clone();
        ctx.on_register_write(CallbackId(3), move |_, _, _| {
            *seen.borrow_mut() += 1;
            Err("write failed".into())
        });
        let node = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), reg.get_bit_size())?;
        assert_eq!(
            ctx.create_register_expression(&instruction, &node, &reg, String::new())
                .err()
                .as_deref(),
            Some("write failed")
        );
        assert!(ctx.symbolic_register(&reg)?.is_some());
        assert!(instruction.borrow().writes().is_empty());
        assert!(instruction.borrow().expressions().is_empty());
        assert_eq!(
            ctx.read_register(&reg, false)?,
            BigUint::from(0x12345678u32)
        );
        ctx.write_register(&reg, &9u32.into(), true)?;
        assert_eq!(*writes.borrow(), 1);
        let reads = Rc::new(RefCell::new(0));
        let seen = reads.clone();
        ctx.on_register_read(CallbackId(4), move |_, _| {
            *seen.borrow_mut() += 1;
            Ok(())
        });
        ctx.read_register(&reg, true)?;
        assert_eq!(*reads.borrow(), 1);
    }
    Ok(())
}

#[test]
fn parent_read_allocations_precede_primary_and_borrow_conflicts_return_errors() -> Result<(), String>
{
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, parent, instruction) = setup(arch)?;
        let byte = Register::new(parent.get_id(), "byte".into(), parent.get_id(), 7, 0, true)?;
        let ast = ctx.ast_context();
        let retained = Rc::new(RefCell::new(None));
        let save = retained.clone();
        ctx.on_register_read(CallbackId(5), move |owner, _| {
            *save.borrow_mut() = Some(owner.symbolic_registry_mut()?.new_expression(
                Some(&AstContext::bitvector(&ast, 1u32.into(), 8)?),
                2,
                "read callback".into(),
            )?);
            Ok(())
        });
        let input = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
        ctx.create_register_expression(&instruction, &input, &byte, String::new())?;
        assert_eq!(
            instruction
                .borrow()
                .expressions()
                .iter()
                .map(|e| e.id())
                .collect::<Vec<_>>(),
            [0, 1]
        );
        let held = instruction.borrow();
        let first = ctx.symbolic_registry()?.next_expression_id();
        assert!(
            ctx.create_volatile_expression(&instruction, Some(&input), String::new())
                .is_err()
        );
        assert_eq!(ctx.symbolic_registry()?.next_expression_id(), first);
        let full = AstContext::bitvector(&ctx.ast_context(), 42u32.into(), parent.get_bit_size())?;
        assert!(
            ctx.create_register_expression(&instruction, &full, &parent, String::new())
                .is_err()
        );
        assert_eq!(ctx.read_register(&parent, false)?, BigUint::from(42u32));
        assert_eq!(held.writes().len(), 1);
        drop(held);
    }
    Ok(())
}
