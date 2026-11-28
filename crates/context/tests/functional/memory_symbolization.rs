//! Native staging, failure and ownership boundaries for direct memory symbolization.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn context(arch: Architecture, size: u32) -> Result<(ArmContext, MemoryAccess), String> {
    let mut context = ArmContext::new();
    context.set_architecture(arch);
    let memory = MemoryAccess::new(u64::MAX, size)?;
    context.write_memory(&memory, &0x7fu32.into(), false)?;
    Ok((context, memory))
}

fn probe_variable_id(context: &mut ArmContext) -> Result<usize, String> {
    let (variable, _node) = context
        .symbolic_registry_mut()?
        .begin_memory_symbolization(0, 1, String::new())?;
    let id = variable.borrow().get_id();
    Ok(id)
}

#[test]
fn variable_publication_and_one_raw_write_precede_expression_reservation() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        let stages = Rc::new(RefCell::new(Vec::new()));
        let seen = stages.clone();
        context.on_memory_read(CallbackId(1), move |owner, _| {
            assert!(owner.symbolic_registry_mut()?.variables().is_empty());
            assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
            seen.borrow_mut().push("read");
            Ok(())
        });
        let seen = stages.clone();
        context.on_memory_write(CallbackId(1), move |owner, cell, value| {
            assert_eq!(cell.address(), u64::MAX);
            assert_eq!(*value, 0x7fu32.into());
            assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
            let variable = owner.symbolic_registry()?.variable(0)?;
            assert_eq!(
                owner
                    .symbolic_registry()?
                    .concrete_variable_value(&variable)?,
                *value
            );
            assert!(owner.symbolic_registry()?.symbolic_memory().is_empty());
            seen.borrow_mut().push("write");
            Ok(())
        });
        let seen = stages.clone();
        context.on_symbolic_simplification(CallbackId(1), move |owner, node| {
            assert_eq!(owner.symbolic_registry()?.next_expression_id(), 1);
            assert!(!owner.symbolic_registry()?.expression_exists(0));
            seen.borrow_mut().push("symbolic");
            Ok(node.cloned())
        });
        let variable = context.symbolize_memory(&mut memory, "雪".into())?;
        assert_eq!(variable.borrow().get_origin(), u64::MAX);
        assert_eq!(*stages.borrow(), ["read", "write", "symbolic"]);
    }
    Ok(())
}

#[test]
fn mutable_and_immutable_reads_share_order_and_preserve_captured_origin() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 2)?;
        let stages = Rc::new(RefCell::new(Vec::new()));
        let seen = stages.clone();
        context.on_memory_read(CallbackId(1), move |_, cell| {
            assert_eq!(cell.address(), u64::MAX);
            seen.borrow_mut().push(1);
            Ok(())
        });
        context.write_byte(0x4000, 0x33, false)?;
        let seen = stages.clone();
        context.on_memory_read_mut(CallbackId(2), move |_, cell| {
            *cell = MemoryAccess::new(0x4000, 1)?;
            seen.borrow_mut().push(2);
            Ok(())
        });
        let seen = stages.clone();
        context.on_memory_read(CallbackId(3), move |_, cell| {
            assert_eq!(cell.address(), 0x4000);
            seen.borrow_mut().push(3);
            Ok(())
        });
        let variable = context.symbolize_memory(&mut memory, String::new())?;
        assert_eq!(*stages.borrow(), [1, 2, 3]);
        assert_eq!((memory.address(), memory.size()), (0x4000, 1));
        assert_eq!(
            (variable.borrow().get_origin(), variable.borrow().get_size()),
            (u64::MAX, 16)
        );
        assert_eq!(
            context.read_memory(&MemoryAccess::new(u64::MAX, 2)?, false)?,
            0x33u32.into()
        );
        assert_eq!(
            context
                .symbolic_registry()?
                .symbolic_memory()
                .into_keys()
                .collect::<Vec<_>>(),
            [0, u64::MAX]
        );
    }
    Ok(())
}

#[test]
fn oversized_refreshed_read_consumes_variable_without_writing_or_allocating_expression()
-> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        context.write_memory(&MemoryAccess::new(0x4000, 2)?, &0x1234u32.into(), false)?;
        context.on_memory_read_mut(CallbackId(1), |_, cell| {
            *cell = MemoryAccess::new(0x4000, 2)?;
            Ok(())
        });
        context.on_memory_write(CallbackId(1), |_, _, _| Err("unexpected write".into()));
        assert_eq!(
            context
                .symbolize_memory(&mut memory, String::new())
                .err()
                .as_deref(),
            Some(
                "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable."
            )
        );
        assert_eq!(probe_variable_id(&mut context)?, 1);
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 0);
        assert_eq!(context.read_byte(u64::MAX, false)?, 0x7f);
        assert!(context.symbolic_registry_mut()?.variables().is_empty());
    }
    Ok(())
}

#[test]
fn read_failure_precedes_ids_and_leaves_its_kind_suppressed() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        let calls = Rc::new(Cell::new(0));
        let seen = calls.clone();
        context.on_memory_read_mut(CallbackId(1), move |_, cell| {
            seen.set(seen.get() + 1);
            cell.set_address(3);
            Err("read failed".into())
        });
        assert_eq!(
            context
                .symbolize_memory(&mut memory, String::new())
                .err()
                .as_deref(),
            Some("read failed")
        );
        assert_eq!(memory.address(), 3);
        assert_eq!(probe_variable_id(&mut context)?, 0);
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 0);
        context.read_byte(u64::MAX, true)?;
        assert_eq!(calls.get(), 1);
    }
    Ok(())
}

#[test]
fn raw_write_failure_preserves_callback_changes_and_suppresses_retries() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        context.on_memory_write(CallbackId(1), |owner, cell, _| {
            owner.write_byte(cell.address(), 9, false)?;
            Err("write failed".into())
        });
        assert_eq!(
            context
                .symbolize_memory(&mut memory, String::new())
                .err()
                .as_deref(),
            Some("write failed")
        );
        assert_eq!(context.read_byte(u64::MAX, false)?, 9);
        assert_eq!(probe_variable_id(&mut context)?, 1);
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 0);
        context.write_byte(u64::MAX, 3, true)?;
        assert_eq!(context.read_byte(u64::MAX, false)?, 3);
    }
    Ok(())
}

#[test]
fn callback_variable_mutation_does_not_replace_the_captured_physical_write() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        context.on_memory_write(CallbackId(1), |owner, _, _| {
            let variable = owner.symbolic_registry()?.variable(0)?;
            owner.set_concrete_memory_variable(&variable, 1u32.into())
        });
        let variable = context.symbolize_memory(&mut memory, String::new())?;
        assert_eq!(context.read_byte(u64::MAX, false)?, 0x7f);
        assert_eq!(
            context
                .symbolic_registry()?
                .concrete_variable_value(&variable)?,
            1u32.into()
        );
        assert_eq!(
            context
                .symbolic_registry()?
                .symbolic_memory_byte(u64::MAX)
                .ok_or("Missing byte")?
                .root()?
                .evaluate(),
            1u32.into()
        );
    }
    Ok(())
}

#[test]
fn late_failure_keeps_completed_high_byte_and_consumed_expression_id() -> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 2)?;
        context.on_symbolic_simplification(CallbackId(1), |owner, node| {
            if owner.symbolic_registry()?.next_expression_id() == 2 {
                Err("second byte".into())
            } else {
                Ok(node.cloned())
            }
        });
        assert_eq!(
            context
                .symbolize_memory(&mut memory, String::new())
                .err()
                .as_deref(),
            Some("second byte")
        );
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 2);
        let bytes = context.symbolic_registry()?.symbolic_memory();
        assert_eq!(bytes.len(), 1);
        assert_eq!(bytes.get(&0).ok_or("Missing high byte")?.id(), 0);
        assert!(context.symbolic_registry()?.variable(0).is_ok());
    }
    Ok(())
}

#[test]
fn replacement_width_is_accepted_and_variable_handle_can_outlive_its_ast_value()
-> Result<(), String> {
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        context.on_symbolic_simplification(CallbackId(1), |owner, _| {
            Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                1u32.into(),
                1,
            )?))
        });
        let variable = context.symbolize_memory(&mut memory, "outer".into())?;
        assert_eq!(
            context
                .symbolic_registry()?
                .symbolic_memory_byte(u64::MAX)
                .ok_or("Missing byte")?
                .root()?
                .bitvector_size(),
            1
        );
        assert_eq!(
            context
                .symbolic_registry()?
                .concrete_variable_value(&variable)
                .err()
                .as_deref(),
            Some("AstContext::getVariableValue(): This symbolic variable is dead.")
        );
        assert_eq!(context.read_byte(u64::MAX, false)?, 0x7f);
    }
    Ok(())
}

#[test]
fn array_initialization_failure_retains_consumed_id_without_installing_bytes() -> Result<(), String>
{
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        context.set_mode(Mode::MemoryArray, true);
        context.on_symbolic_simplification(CallbackId(1), |_, _| Err("array failed".into()));
        assert_eq!(
            context
                .symbolize_memory(&mut memory, String::new())
                .err()
                .as_deref(),
            Some("array failed")
        );
        assert!(
            context
                .symbolic_registry()?
                .current_memory_array()
                .is_none()
        );
        assert!(context.symbolic_registry()?.symbolic_memory().is_empty());
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 1);
        assert_eq!(probe_variable_id(&mut context)?, 1);
    }
    Ok(())
}

#[test]
fn caller_held_variable_borrow_returns_error_and_configuration_is_checked_first()
-> Result<(), String> {
    let mut unconfigured = ArmContext::new();
    assert_eq!(
        unconfigured
            .symbolize_memory(&mut MemoryAccess::default(), String::new())
            .err()
            .as_deref(),
        Some(
            "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
        )
    );
    for arch in ARCHES {
        let (mut context, mut memory) = context(arch, 1)?;
        let variable = context.symbolize_memory(&mut memory, String::new())?;
        let held = variable.borrow_mut();
        assert_eq!(
            context
                .set_concrete_memory_variable(&variable, 2u32.into())
                .err()
                .as_deref(),
            Some("Symbolic variable is already borrowed during value update.")
        );
        drop(held);
        assert_eq!(
            context
                .symbolic_registry()?
                .concrete_variable_value(&variable)?,
            0x7fu32.into()
        );
    }
    Ok(())
}
