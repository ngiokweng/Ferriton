//! Instruction memory allocation order, prefix failures and callback-local ownership.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, OperandWrapper};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn context(arch: Architecture) -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    owner.set_mode(Mode::AstOptimizations, true);
    owner
}

fn instruction() -> InstructionHandle {
    Rc::new(RefCell::new(Instruction::default()))
}

#[test]
fn zero_size_keeps_aligned_allocation_and_store_effect_before_raw_validation() -> Result<(), String>
{
    for arch in ARCHES {
        for aligned in [false, true] {
            for array in [false, true] {
                let mut owner = context(arch);
                owner.set_mode(Mode::AlignedMemory, aligned);
                owner.set_mode(Mode::MemoryArray, array);
                owner.on_memory_write(CallbackId(0), |_, _, _| {
                    Err("unexpected raw callback".into())
                });
                let target = instruction();
                let input = AstContext::bitvector(&owner.ast_context(), 0u32.into(), 8)?;
                let error = owner
                    .create_memory_expression(
                        &target,
                        &input,
                        &MemoryAccess::default(),
                        String::new(),
                    )
                    .err()
                    .ok_or("Expected raw width error")?;
                assert_eq!(
                    error,
                    if arch == Architecture::Arm32 {
                        "Arm32Cpu::setConcreteMemoryValue(): Invalid size memory."
                    } else {
                        "AArch64Cpu::setConcreteMemoryValue(): Invalid size memory."
                    }
                );
                let reserved = u64::from(aligned && !array);
                assert_eq!(owner.symbolic_registry()?.next_expression_id(), reserved);
                assert_eq!(
                    owner.symbolic_registry()?.expression_exists(0),
                    reserved == 1
                );
                assert_eq!(target.borrow().stores().len(), 1);
                assert!(target.borrow().expressions().is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn configuration_precedes_operand_checks_and_scoped_routes_share_the_allocator()
-> Result<(), String> {
    let mut empty = ArmContext::new();
    let input = AstContext::bitvector(&empty.ast_context(), 2u32.into(), 8)?;
    let error = empty
        .create_expression(
            &instruction(),
            &input,
            &OperandWrapper::from_memory(&MemoryAccess::new(0, 2)?),
            String::new(),
        )
        .err()
        .ok_or("Expected engine error")?;
    assert!(error.starts_with("Context::checkSymbolic():"));
    for arch in ARCHES {
        for wrapper in [false, true] {
            let mut owner = context(arch);
            let target = instruction();
            let shared = target.clone();
            owner.on_memory_read(CallbackId(0), move |scoped, _| {
                let input = AstContext::bitvector(&scoped.ast_context(), 0x702u32.into(), 16)?;
                let memory = MemoryAccess::new(u64::MAX, 2)?;
                let result = if wrapper {
                    scoped.create_expression(
                        &shared,
                        &input,
                        &OperandWrapper::from_memory(&memory),
                        String::new(),
                    )?
                } else {
                    scoped.create_memory_expression(&shared, &input, &memory, String::new())?
                };
                assert_eq!(result.id(), 2);
                Ok(())
            });
            owner.read_byte(0x3000, true)?;
            assert_eq!(owner.read_byte(u64::MAX, false)?, 2);
            assert_eq!(owner.read_byte(0, false)?, 7);
            assert_eq!(
                target
                    .borrow()
                    .expressions()
                    .iter()
                    .map(|e| e.id())
                    .collect::<Vec<_>>(),
                [0, 1, 2]
            );
        }
    }
    Ok(())
}

#[test]
fn aligned_start_reset_excludes_nested_ids_and_final_nesting_returns_the_actual_tail()
-> Result<(), String> {
    for arch in ARCHES {
        for aligned in [false, true] {
            let mut owner = context(arch);
            owner.set_mode(Mode::AlignedMemory, aligned);
            let target = instruction();
            let shared = target.clone();
            let fired = Cell::new(false);
            owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
                let selected = if aligned { 1 } else { 2 };
                if scoped.symbolic_registry()?.next_expression_id() == selected
                    && !fired.replace(true)
                {
                    let root = AstContext::bitvector(&scoped.ast_context(), 9u32.into(), 8)?;
                    scoped.create_volatile_expression(&shared, Some(&root), "nested".into())?;
                }
                Ok(node.cloned())
            });
            let root = AstContext::bitvector(&owner.ast_context(), 2u32.into(), 8)?;
            let result = owner.create_memory_expression(
                &target,
                &root,
                &MemoryAccess::new(0x1000, 1)?,
                String::new(),
            )?;
            assert_eq!(result.id(), if aligned { 3 } else { 2 });
            assert_eq!(
                target
                    .borrow()
                    .expressions()
                    .iter()
                    .map(|e| e.id())
                    .collect::<Vec<_>>(),
                if aligned {
                    vec![1, 2, 3]
                } else {
                    vec![2, 0, 1, 2]
                }
            );
        }
    }
    Ok(())
}

#[test]
fn failed_allocations_consume_ids_and_leave_only_completed_byte_prefixes() -> Result<(), String> {
    for arch in ARCHES {
        for array in [false, true] {
            let allocations = if array { 4 } else { 3 };
            for selected in 0..allocations {
                let mut owner = context(arch);
                owner.set_mode(Mode::MemoryArray, array);
                owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
                    if scoped.symbolic_registry()?.next_expression_id() == selected + 1 {
                        return Err("selected allocation failure".into());
                    }
                    Ok(node.cloned())
                });
                let target = instruction();
                let root = AstContext::bitvector(&owner.ast_context(), 0x702u32.into(), 16)?;
                let memory = MemoryAccess::new(0x1000, 2)?;
                assert_eq!(
                    owner
                        .create_memory_expression(&target, &root, &memory, String::new())
                        .err()
                        .as_deref(),
                    Some("selected allocation failure")
                );
                assert_eq!(
                    owner.symbolic_registry()?.next_expression_id(),
                    selected + 1
                );
                let complete = selected.saturating_sub(u64::from(array)).min(2) as usize;
                let addresses = owner
                    .symbolic_registry()?
                    .symbolic_memory()
                    .into_keys()
                    .collect::<Vec<_>>();
                assert_eq!(
                    addresses,
                    match complete {
                        0 => vec![],
                        1 => vec![0x1001],
                        _ => vec![0x1000, 0x1001],
                    }
                );
                let final_stage = selected == allocations - 1;
                assert_eq!(
                    owner.read_memory(&memory, false)?,
                    if final_stage { 0x702u32 } else { 0 }.into()
                );
                assert_eq!(target.borrow().stores().len(), usize::from(final_stage));
                assert!(target.borrow().expressions().is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn captured_raw_write_survives_source_mutation_and_owner_removal() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = context(arch);
        let ast = owner.ast_context();
        let input = AstContext::concat(
            &ast,
            &AstContext::bitvector(&ast, 7u32.into(), 8)?,
            &AstContext::bitvector(&ast, 2u32.into(), 8)?,
        )?;
        let source = input.clone();
        owner.on_memory_write(CallbackId(0), move |scoped, _, value| {
            assert_eq!(*value, 0x702u32.into());
            source.set_child(
                1,
                Some(&AstContext::bitvector(
                    &scoped.ast_context(),
                    5u32.into(),
                    8,
                )?),
            )?;
            scoped.symbolic_registry_mut()?.concretize_all_memory();
            Ok(())
        });
        let memory = MemoryAccess::new(0x1000, 2)?;
        let result =
            owner.create_memory_expression(&instruction(), &input, &memory, String::new())?;
        assert_eq!(owner.read_memory(&memory, false)?, 0x702u32.into());
        assert_eq!(result.root()?.evaluate(), 0x705u32.into());
        assert!(owner.symbolic_registry()?.symbolic_memory().is_empty());
    }
    Ok(())
}

#[test]
fn failed_raw_set_preserves_suppression_on_retry_without_rolling_back_owners() -> Result<(), String>
{
    for arch in ARCHES {
        let mut owner = context(arch);
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        owner.on_memory_write(CallbackId(0), move |_, _, _| {
            count.set(count.get() + 1);
            Err("selected raw write failure".into())
        });
        let target = instruction();
        let memory = MemoryAccess::new(0x1000, 2)?;
        let root = AstContext::bitvector(&owner.ast_context(), 0x702u32.into(), 16)?;
        assert_eq!(
            owner
                .create_memory_expression(&target, &root, &memory, String::new())
                .err()
                .as_deref(),
            Some("selected raw write failure")
        );
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), 2);
        assert_eq!(owner.symbolic_registry()?.symbolic_memory().len(), 2);
        assert_eq!(target.borrow().stores().len(), 1);
        assert!(target.borrow().expressions().is_empty());
        assert_eq!(owner.read_memory(&memory, false)?, 0u32.into());
        owner.write_memory(&memory, &3u32.into(), true)?;
        assert_eq!(calls.get(), 1);
        assert_eq!(owner.read_memory(&memory, false)?, 3u32.into());
    }
    Ok(())
}

#[test]
fn previous_byte_expression_survives_callbacks_until_successful_replacement() -> Result<(), String>
{
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.on_symbolic_simplification(CallbackId(0), |scoped, node| {
            match scoped.symbolic_registry()?.next_expression_id() {
                2 => {
                    scoped.symbolic_registry_mut()?.concretize_all_memory();
                    assert!(scoped.symbolic_registry()?.expression_exists(0));
                }
                3 => {
                    assert!(!scoped.symbolic_registry()?.expression_exists(0));
                    assert!(scoped.symbolic_registry()?.expression_exists(1));
                }
                _ => {}
            }
            Ok(node.cloned())
        });
        let root = AstContext::bitvector(&owner.ast_context(), 0x702u32.into(), 16)?;
        let target = instruction();
        owner.create_memory_expression(
            &target,
            &root,
            &MemoryAccess::new(0x1000, 2)?,
            String::new(),
        )?;
        assert_eq!(
            target
                .borrow()
                .expressions()
                .iter()
                .map(|e| e.id())
                .collect::<Vec<_>>(),
            [1, 2]
        );
    }
    Ok(())
}
