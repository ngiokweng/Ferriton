//! Callback-visible memory creation, captured values and partial publication on both ARM CPUs.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, OperandWrapper};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn setup(arch: Architecture) -> Result<(ArmContext, MemoryAccess, InstructionHandle), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    let mut memory = MemoryAccess::new(0x1000, 4)?;
    ctx.write_memory(&memory, &0x11u32.into(), false)?;
    *memory.base_mut() = ctx.register(if arch == Architecture::Arm32 {
        "r1"
    } else {
        "x1"
    })?;
    *memory.index_mut() = ctx.register(if arch == Architecture::Arm32 {
        "r2"
    } else {
        "x2"
    })?;
    Ok((ctx, memory, Rc::new(RefCell::new(Instruction::default()))))
}

#[test]
fn callbacks_observe_stages_mutate_live_input_and_concretization_survives() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, memory, inst) = setup(arch)?;
        let ast = ctx.ast_context();
        let variable = ctx.symbolize_memory_without_callbacks(&memory, "source".into())?;
        let input = AstContext::variable(&ast, variable.clone())?;
        let target = inst.clone();
        let source = variable.clone();
        let read_ast = ast.clone();
        let reads = Rc::new(RefCell::new(0));
        let count = reads.clone();
        ctx.on_register_read(CallbackId(0), move |owner, _| {
            let mut count = count.borrow_mut();
            assert_eq!(target.borrow().reads().len(), *count);
            assert!(target.borrow().stores().is_empty());
            assert!(target.borrow().expressions().is_empty());
            assert_eq!(owner.symbolic_registry()?.symbolic_memory().len(), 4);
            AstContext::update_variable(
                &read_ast,
                source.borrow().get_name(),
                0x12345678u32.into(),
            )?;
            *count += 1;
            Ok(())
        });
        let target = inst.clone();
        let calls = Rc::new(RefCell::new(0));
        let count = calls.clone();
        ctx.on_memory_write(CallbackId(0), move |owner, memory, value| {
            *count.borrow_mut() += 1;
            assert_eq!(target.borrow().reads().len(), 2);
            assert_eq!(target.borrow().stores().len(), 1);
            assert!(target.borrow().expressions().is_empty());
            assert_eq!(value, &BigUint::from(0x12345678u32));
            assert_eq!(owner.read_memory(memory, false)?, BigUint::from(0x11u32));
            AstContext::update_variable(&ast, variable.borrow().get_name(), 1u32.into())?;
            owner.concretize_memory(memory)?;
            target.borrow_mut().set_address(0x600);
            target
                .borrow_mut()
                .set_disassembly("callback metadata".into());
            Ok(())
        });
        let returned = ctx.create_memory_expression(&inst, &input, &memory, "outer".into())?;
        assert_eq!(*reads.borrow(), 2);
        assert_eq!(*calls.borrow(), 1);
        assert_eq!(
            ctx.read_memory(&memory, false)?,
            BigUint::from(0x12345678u32)
        );
        assert!(ctx.symbolic_registry()?.symbolic_memory().is_empty());
        assert!(returned.root()?.ptr_eq(&input));
        assert_eq!(input.evaluate(), BigUint::from(1u32));
        assert_eq!(returned.disassembly(), "0x600: callback metadata");
        assert_eq!(inst.borrow().expressions().len(), 1);
    }
    Ok(())
}

#[test]
fn scoped_memory_and_wrapper_reentry_share_instruction_and_suppress_only_active_kind()
-> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, memory, inst) = setup(arch)?;
        let ast = ctx.ast_context();
        let target = inst.clone();
        let calls = Rc::new(RefCell::new(0));
        let count = calls.clone();
        ctx.on_memory_write(CallbackId(1), move |owner, _, _| {
            *count.borrow_mut() += 1;
            let node = AstContext::bitvector(&ast, 9u32.into(), 8)?;
            let nested = MemoryAccess::new(0x2000, 1)?;
            owner.create_memory_expression(&target, &node, &nested, "nested memory".into())?;
            let nested = MemoryAccess::new(0x2001, 1)?;
            owner.create_expression(
                &target,
                &node,
                &OperandWrapper::from_memory(&nested),
                "nested wrapper".into(),
            )?;
            target.borrow_mut().set_taint(true);
            owner
                .symbolic_registry()?
                .symbolic_memory_byte(0x1000)
                .ok_or("missing outer byte")?
                .set_tainted(true);
            Ok(())
        });
        let input = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 32)?;
        let returned = ctx.create_expression(
            &inst,
            &input,
            &OperandWrapper::from_memory(&memory),
            "outer".into(),
        )?;
        assert_eq!(*calls.borrow(), 1);
        assert_eq!(inst.borrow().stores().len(), 3);
        assert_eq!(
            inst.borrow()
                .expressions()
                .iter()
                .map(|e| e.id())
                .collect::<Vec<_>>(),
            [4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert!(returned.ptr_eq(inst.borrow().expressions().last().ok_or("missing tail")?));
        assert_eq!(returned.id(), 8);
        assert!(inst.borrow().is_tainted());
        assert!(
            ctx.symbolic_registry()?
                .symbolic_memory_byte(0x1000)
                .ok_or("missing owner")?
                .is_tainted()
        );
    }
    Ok(())
}

#[test]
fn failed_implicit_read_preserves_bytes_and_preceding_read_without_store() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, memory, inst) = setup(arch)?;
        let index = memory.index().get_id();
        ctx.on_register_read(CallbackId(2), move |_, register| {
            if register.get_id() == index {
                Err("index failure".into())
            } else {
                Ok(())
            }
        });
        let input = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 32)?;
        assert_eq!(
            ctx.create_memory_expression(&inst, &input, &memory, String::new())
                .err()
                .as_deref(),
            Some("index failure")
        );
        assert_eq!(inst.borrow().reads().len(), 1);
        assert!(inst.borrow().stores().is_empty());
        assert!(inst.borrow().expressions().is_empty());
        assert_eq!(ctx.symbolic_registry()?.symbolic_memory().len(), 4);
        assert_eq!(ctx.read_memory(&memory, false)?, BigUint::from(0x11u32));
        ctx.read_register(memory.index(), true)?;
    }
    Ok(())
}

#[test]
fn failed_write_keeps_store_and_nested_changes_with_sticky_suppression() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, memory, inst) = setup(arch)?;
        let target = inst.clone();
        let calls = Rc::new(RefCell::new(0));
        let count = calls.clone();
        ctx.on_memory_write(CallbackId(3), move |owner, memory, _| {
            *count.borrow_mut() += 1;
            target.borrow_mut().set_address(0x700);
            owner.concretize_memory(memory)?;
            Err("write failure".into())
        });
        let input = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 32)?;
        assert_eq!(
            ctx.create_memory_expression(&inst, &input, &memory, String::new())
                .err()
                .as_deref(),
            Some("write failure")
        );
        assert_eq!(inst.borrow().stores().len(), 1);
        assert_eq!(inst.borrow().reads().len(), 2);
        assert!(inst.borrow().expressions().is_empty());
        assert_eq!(inst.borrow().address(), 0x700);
        assert!(ctx.symbolic_registry()?.symbolic_memory().is_empty());
        assert_eq!(ctx.read_memory(&memory, false)?, BigUint::from(0x11u32));
        ctx.write_memory(&memory, &3u32.into(), true)?;
        assert_eq!(*calls.borrow(), 1);
    }
    Ok(())
}

#[test]
fn late_validation_and_borrow_conflicts_return_errors_with_partial_effects() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, memory, inst) = setup(arch)?;
        ctx.on_memory_write(CallbackId(4), |_, _, _| {
            Err("must fail before callback".into())
        });
        let input = AstContext::bitvector(&ctx.ast_context(), BigUint::from(1u32) << 32, 40)?;
        let error = ctx
            .create_memory_expression(&inst, &input, &memory, String::new())
            .err()
            .ok_or("missing overflow")?;
        assert!(error.contains("too big"));
        assert_eq!(inst.borrow().stores().len(), 1);
        assert_eq!(inst.borrow().reads().len(), 2);
        assert!(inst.borrow().expressions().is_empty());
        let held = inst.borrow();
        let input = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 32)?;
        assert_eq!(
            ctx.create_memory_expression(&inst, &input, &memory, String::new())
                .err()
                .as_deref(),
            Some("Instruction is already borrowed during expression creation.")
        );
        drop(held);
    }
    Ok(())
}

#[test]
fn custom_ranges_missing_engine_and_wrapper_errors_preserve_precedence() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, mut memory, inst) = setup(arch)?;
        ctx.set_mode(Mode::AlignedMemory, true);
        memory.range_mut().set_bits(23, 3)?;
        let input = AstContext::bitvector(&ctx.ast_context(), 0x1abcdeu32.into(), 24)?;
        let result = ctx.create_memory_expression(&inst, &input, &memory, String::new())?;
        assert_eq!(ctx.read_memory(&memory, false)?, BigUint::from(0xbcdeu32));
        assert_eq!(result.origin_memory().bit_size(), 21);
        let immediate = OperandWrapper::from_immediate(&Immediate::new(7, 1)?);
        let mut empty = ArmContext::new();
        assert!(
            empty
                .create_expression(&inst, &input, &immediate, String::new())
                .err()
                .ok_or("missing engine error")?
                .starts_with("Context::checkSymbolic():")
        );
        let first = ctx.symbolic_registry()?.next_expression_id();
        assert_eq!(
            ctx.create_expression(&inst, &input, &immediate, String::new())
                .err()
                .as_deref(),
            Some("SymbolicEngine::createSymbolicExpression(): Invalid operand.")
        );
        assert_eq!(ctx.symbolic_registry()?.next_expression_id(), first);
    }
    Ok(())
}
