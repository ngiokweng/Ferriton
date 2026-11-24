//! Range order, lifetime and failure contracts independent of the verification transport.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn context(arch: Architecture) -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(arch);
    context
}

#[test]
fn empty_area_checks_engine_before_skipping_all_callbacks() -> Result<(), String> {
    let mut empty = ArmContext::new();
    assert_eq!(
        empty.symbolize_memory_area(u64::MAX, 0).err().as_deref(),
        Some(
            "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
        )
    );
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.on_memory_read(CallbackId(1), |_, _| Err("unexpected read".into()));
        owner.on_memory_write(CallbackId(1), |_, _, _| Err("unexpected write".into()));
        owner.on_symbolic_simplification(CallbackId(1), |_, _| {
            Err("unexpected simplification".into())
        });
        owner.symbolize_memory_area(u64::MAX, 0)?;
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
        assert!(owner.symbolic_registry_mut()?.variables().is_empty());
    }
    Ok(())
}

#[test]
fn ranges_exceed_operand_width_and_wrap_u64_on_both_targets() -> Result<(), String> {
    for arch in ARCHES {
        for storage in 0..4 {
            let mut owner = context(arch);
            owner.set_mode(Mode::AlignedMemory, storage == 1 || storage == 3);
            owner.set_mode(Mode::MemoryArray, storage >= 2);
            let reads = Rc::new(RefCell::new(Vec::new()));
            let seen = reads.clone();
            owner.on_memory_read(CallbackId(1), move |_, mem| {
                seen.borrow_mut().push((mem.address(), mem.size()));
                Ok(())
            });
            owner.symbolize_memory_area(u64::MAX - 1, 65)?;
            assert_eq!(
                *reads.borrow(),
                (0..65)
                    .map(|i| ((u64::MAX - 1).wrapping_add(i), 1))
                    .collect::<Vec<_>>()
            );
            let variables = owner.symbolic_registry_mut()?.variables();
            assert_eq!(variables.len(), 65);
            for (id, variable) in variables {
                let metadata = variable.borrow();
                assert_eq!(
                    metadata.get_origin(),
                    (u64::MAX - 1).wrapping_add(id as u64)
                );
                assert_eq!(metadata.get_size(), 8);
                assert!(metadata.get_alias().is_empty());
                drop(metadata);
                assert_eq!(
                    owner
                        .symbolic_registry()?
                        .concrete_variable_value(&variable)?,
                    0u32.into()
                );
            }
        }
    }
    Ok(())
}

#[test]
fn each_iteration_uses_a_fresh_operand_and_reads_later_callback_changes() -> Result<(), String> {
    for arch in ARCHES {
        for storage in 0..4 {
            let mut owner = context(arch);
            owner.set_mode(Mode::AlignedMemory, storage == 1 || storage == 3);
            owner.set_mode(Mode::MemoryArray, storage >= 2);
            owner.write_byte(0x4000, 0x70, false)?;
            let seen = Rc::new(RefCell::new(Vec::new()));
            let reads = seen.clone();
            owner.on_memory_read_mut(CallbackId(1), move |scoped, memory| {
                reads.borrow_mut().push((memory.address(), memory.size()));
                if memory.address() == 0x1000 {
                    scoped.write_memory(&MemoryAccess::new(0x1001, 1)?, &0xa5u32.into(), false)?;
                    *memory = MemoryAccess::new(0x4000, 1)?;
                }
                Ok(())
            });
            owner.symbolize_memory_area(0x1000, 3)?;
            assert_eq!(*seen.borrow(), [(0x1000, 1), (0x1001, 1), (0x1002, 1)]);
            assert_eq!(owner.read_byte(0x1000, false)?, 0x70);
            assert_eq!(owner.read_byte(0x1001, false)?, 0xa5);
            for (id, value) in [(0, 0x70u32), (1, 0xa5), (2, 0)] {
                let variable = owner.symbolic_registry()?.variable(id)?;
                assert_eq!(
                    owner
                        .symbolic_registry()?
                        .concrete_variable_value(&variable)?,
                    value.into()
                );
            }
        }
    }
    Ok(())
}

#[test]
fn first_middle_last_failures_preserve_prefix_ids_and_concrete_suppression() -> Result<(), String> {
    for arch in ARCHES {
        for selected in 0..3u64 {
            for kind in 0..3 {
                let mut owner = context(arch);
                let calls = Rc::new(Cell::new(0));
                let observed = calls.clone();
                if kind == 0 {
                    owner.on_memory_read(CallbackId(1), move |_, memory| {
                        observed.set(observed.get() + 1);
                        if memory.address() == 0x1000 + selected {
                            return Err("selected failure".into());
                        }
                        Ok(())
                    });
                } else if kind == 1 {
                    owner.on_memory_write(CallbackId(1), move |_, memory, _| {
                        observed.set(observed.get() + 1);
                        if memory.address() == 0x1000 + selected {
                            return Err("selected failure".into());
                        }
                        Ok(())
                    });
                } else {
                    owner.on_symbolic_simplification(CallbackId(1), move |_, node| {
                        let visit = observed.get();
                        observed.set(visit + 1);
                        if visit == selected {
                            return Err("selected failure".into());
                        }
                        Ok(node.cloned())
                    });
                }
                assert_eq!(
                    owner.symbolize_memory_area(0x1000, 3).err().as_deref(),
                    Some("selected failure")
                );
                assert_eq!(
                    owner
                        .symbolic_registry()?
                        .symbolic_memory()
                        .into_keys()
                        .collect::<Vec<_>>(),
                    (0..selected).map(|i| 0x1000 + i).collect::<Vec<_>>()
                );
                assert_eq!(
                    owner.symbolic_registry()?.next_expression_id(),
                    selected + u64::from(kind == 2)
                );
                let (variable, _node) = owner.symbolic_registry_mut()?.begin_memory_symbolization(
                    0,
                    1,
                    String::new(),
                )?;
                assert_eq!(
                    variable.borrow().get_id(),
                    selected as usize + usize::from(kind != 0)
                );
                if kind == 0 {
                    owner.read_byte(0x1000, true)?;
                }
                if kind == 1 {
                    owner.write_byte(0x1000, 3, true)?;
                }
                assert_eq!(calls.get(), selected + 1);
            }
        }
    }
    Ok(())
}

#[test]
fn replaced_variable_expires_before_the_next_byte_and_after_return() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.on_memory_read(CallbackId(1), |scoped, _| {
            assert!(scoped.symbolic_registry_mut()?.variables().is_empty());
            Ok(())
        });
        owner.on_symbolic_simplification(CallbackId(1), |scoped, _| {
            Ok(Some(AstContext::bitvector(
                &scoped.ast_context(),
                2u32.into(),
                8,
            )?))
        });
        owner.symbolize_memory_area(0x1000, 3)?;
        assert!(owner.symbolic_registry_mut()?.variables().is_empty());
        assert_eq!(owner.symbolic_registry()?.symbolic_memory().len(), 3);
    }
    Ok(())
}

#[test]
fn scoped_nested_area_releases_borrows_and_suppresses_only_its_concrete_kind() -> Result<(), String>
{
    for arch in ARCHES {
        let mut owner = context(arch);
        let reads = Rc::new(Cell::new(0));
        let seen = reads.clone();
        owner.on_memory_read(CallbackId(1), move |scoped, _| {
            seen.set(seen.get() + 1);
            if seen.get() == 1 {
                scoped.symbolize_memory_area(0x8000, 2)?;
            }
            Ok(())
        });
        owner.symbolize_memory_area(0x1000, 3)?;
        assert_eq!(reads.get(), 3);
        assert_eq!(
            owner
                .symbolic_registry()?
                .symbolic_memory()
                .into_keys()
                .collect::<Vec<_>>(),
            [0x1000, 0x1001, 0x1002, 0x8000, 0x8001]
        );
        assert_eq!(owner.symbolic_registry_mut()?.variables().len(), 5);
    }
    Ok(())
}

#[test]
fn scalar_store_replacement_fails_on_next_byte_without_rolling_back_owner() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.set_mode(Mode::MemoryArray, true);
        owner.on_symbolic_simplification(CallbackId(1), |scoped, node| {
            let node = node.ok_or("missing root")?;
            if node.node_type() == ferriton_ast_foundation_core::NodeType::Store {
                return Ok(Some(AstContext::bitvector(
                    &scoped.ast_context(),
                    2u32.into(),
                    8,
                )?));
            }
            Ok(Some(node.clone()))
        });
        assert_eq!(
            owner.symbolize_memory_area(0x1000, 3).err().as_deref(),
            Some("triton::ast::getIndexSize(): The given node is not an array.")
        );
        assert_eq!(
            owner
                .symbolic_registry()?
                .symbolic_memory()
                .into_keys()
                .collect::<Vec<_>>(),
            [0x1000]
        );
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), 2);
        let (next, _node) =
            owner
                .symbolic_registry_mut()?
                .begin_memory_symbolization(0, 1, String::new())?;
        assert_eq!(next.borrow().get_id(), 2);
    }
    Ok(())
}
