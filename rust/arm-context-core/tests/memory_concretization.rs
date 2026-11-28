//! Concretization entry points, callback sequencing, failure prefixes and captured byte reads.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn context(arch: Architecture) -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    owner
}

#[test]
fn unconfigured_and_empty_operations_keep_native_precedence() -> Result<(), String> {
    let mut owner = ArmContext::new();
    assert!(
        owner
            .concretize_memory(&MemoryAccess::default())
            .err()
            .ok_or("Missing error")?
            .starts_with("Context::checkSymbolic():")
    );
    assert!(
        owner
            .write_memory_area(0, &[], true)
            .err()
            .ok_or("Missing error")?
            .starts_with("Context::checkArchitecture():")
    );
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.set_mode(Mode::MemoryArray, true);
        owner.on_memory_read(CallbackId(0), |_, _| Err("unexpected read".into()));
        owner.on_symbolic_simplification(CallbackId(0), |_, _| Err("unexpected allocation".into()));
        owner.concretize_memory(&MemoryAccess::default())?;
        owner.write_memory_area(u64::MAX, &[], false)?;
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
        assert!(owner.symbolic_registry()?.current_memory_array().is_none());
    }
    Ok(())
}

#[test]
fn memory_sync_skips_empty_tables_and_invalidates_overlapping_symbolic_owners() -> Result<(), String>
{
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.new_symbolic_variable(8, "register-only".into())?;
        owner.write_memory_area(0x1000, &[0x11, 0x22, 0x33, 0x44], false)?;
        assert!(!owner.symbolic_registry()?.has_symbolic_memory_entries());
        owner.write_memory_area(0x1001, &[0xaa], false)?;
        assert!(!owner.symbolic_registry()?.has_symbolic_memory_entries());
        assert_eq!(
            owner.read_memory_area(0x1000, 4, false)?,
            [0x11, 0xaa, 0x33, 0x44]
        );

        owner.set_mode(Mode::AlignedMemory, true);
        drop(owner.symbolize_memory(&mut MemoryAccess::new(0x1000, 4)?, "aligned".into())?);
        assert!(owner.symbolic_registry()?.has_symbolic_memory_entries());
        assert!(
            owner
                .symbolic_registry()?
                .symbolic_memory_byte(0x1001)
                .is_some()
        );

        owner.write_memory_area(0x1001, &[0xbb], false)?;
        let registry = owner.symbolic_registry()?;
        assert!(registry.has_symbolic_memory_entries());
        assert!(registry.symbolic_memory_byte(0x1000).is_some());
        assert!(registry.symbolic_memory_byte(0x1001).is_none());
        assert!(registry.symbolic_memory_byte(0x1002).is_some());
        assert!(registry.symbolic_memory_byte(0x1003).is_some());

        let mut full = MemoryAccess::new(0x1000, 4)?;
        assert_eq!(
            owner.symbolic_memory_value(&mut full)?,
            0x4433bb11u32.into()
        );
    }
    Ok(())
}

#[test]
fn scoped_paths_share_allocation_and_outer_callback_flag_does_not_disable_sync()
-> Result<(), String> {
    for arch in ARCHES {
        for route in 0..4 {
            let mut owner = context(arch);
            owner.write_memory_area(u64::MAX, &[2, 7], false)?;
            owner.set_mode(Mode::MemoryArray, true);
            let hits = Rc::new(Cell::new(0));
            let seen = hits.clone();
            owner.on_symbolic_simplification(CallbackId(0), move |_, node| {
                seen.set(seen.get() + 1);
                Ok(node.cloned())
            });
            owner.on_memory_read(CallbackId(0), move |scoped, _| match route {
                0 => scoped.concretize_memory(&MemoryAccess::new(u64::MAX, 2)?),
                1 => scoped.write_byte(u64::MAX, 3, false),
                2 => {
                    scoped.write_memory(&MemoryAccess::new(u64::MAX, 2)?, &0x0403u32.into(), false)
                }
                _ => scoped.write_memory_area(u64::MAX, &[3, 4], false),
            });
            owner.read_byte(0x3000, true)?;
            let bytes = if route == 1 { 1 } else { 2 };
            assert_eq!(owner.symbolic_registry()?.next_expression_id(), bytes + 1);
            assert!(hits.get() > bytes);
            assert!(owner.symbolic_registry()?.symbolic_memory().is_empty());
            let array = owner
                .symbolic_registry()?
                .current_memory_array()
                .ok_or("Missing array")?;
            assert_eq!(
                array.origin_memory().address(),
                if bytes == 1 { u64::MAX } else { 0 }
            );
        }
    }
    Ok(())
}

#[test]
fn operand_edits_and_lea_refresh_do_not_change_captured_byte_address() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.write_byte(0x1000, 0x42, false)?;
        owner.write_memory_area(0x3000, &[0xe1, 0xe2], false)?;
        owner.set_mode(Mode::MemoryArray, true);
        let width = owner.gpr_bit_size()?;
        let registers = Rc::new(Cell::new(0));
        let seen = registers.clone();
        owner.on_register_read(CallbackId(0), move |_, _| {
            seen.set(seen.get() + 1);
            Ok(())
        });
        owner.on_memory_read_mut(CallbackId(0), move |scoped, operand| {
            operand.set_address(0x3000);
            operand.range_mut().set_bits(15, 0)?;
            *operand.base_mut() = scoped.register(if width == 32 { "r1" } else { "x1" })?;
            operand.set_lea(Some(&AstContext::bitvector(
                &scoped.ast_context(),
                0u32.into(),
                width,
            )?));
            Ok(())
        });
        owner.concretize_memory(&MemoryAccess::new(0x1000, 1)?)?;
        assert_eq!(registers.get(), 1);
        let ast = owner.ast_context();
        let array = owner
            .symbolic_registry()?
            .current_memory_array()
            .ok_or("Missing array")?;
        assert_eq!(array.origin_memory().address(), 0x1000);
        let selected =
            AstContext::select(&ast, &AstContext::reference(&ast, array)?, 0x1000u32.into())?;
        assert_eq!(selected.evaluate(), 0x42u32.into());
    }
    Ok(())
}

#[test]
fn scalar_store_replacement_keeps_successful_prefix_and_all_physical_writes() -> Result<(), String>
{
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.write_memory_area(0x1000, &[2, 7], false)?;
        owner.set_mode(Mode::MemoryArray, true);
        drop(owner.symbolize_memory(&mut MemoryAccess::new(0x1000, 1)?, "first".into())?);
        drop(owner.symbolize_memory(&mut MemoryAccess::new(0x1001, 1)?, "second".into())?);
        let next = owner.symbolic_registry()?.next_expression_id();
        let reads = Rc::new(RefCell::new(Vec::new()));
        let seen = reads.clone();
        owner.on_memory_read(CallbackId(0), move |_, operand| {
            seen.borrow_mut().push(operand.address());
            Ok(())
        });
        owner.on_symbolic_simplification(CallbackId(0), |scoped, _| {
            Ok(Some(AstContext::bitvector(
                &scoped.ast_context(),
                3u32.into(),
                8,
            )?))
        });
        let error = owner
            .write_memory_area(0x1000, &[0x41, 0x42], false)
            .err()
            .ok_or("Expected next-byte sort error")?;
        assert!(error.contains("getIndexSize"));
        assert_eq!(&*reads.borrow(), &[0x1000, 0x1001]);
        assert_eq!(owner.read_memory_area(0x1000, 2, false)?, vec![0x41, 0x42]);
        assert!(
            owner
                .symbolic_registry()?
                .symbolic_memory_byte(0x1000)
                .is_none()
        );
        assert!(
            owner
                .symbolic_registry()?
                .symbolic_memory_byte(0x1001)
                .is_some()
        );
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), next + 1);
    }
    Ok(())
}

#[test]
fn physical_failure_prevents_sync_and_retains_suppression_on_retry() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.set_mode(Mode::MemoryArray, true);
        let writes = Rc::new(Cell::new(0));
        let seen = writes.clone();
        owner.on_memory_write(CallbackId(0), move |_, _operand, _value| {
            seen.set(seen.get() + 1);
            if seen.get() == 2 {
                return Err("physical failure".into());
            }
            Ok(())
        });
        assert_eq!(
            owner.write_memory_area(0x1000, &[3, 4, 5], true),
            Err("physical failure".into())
        );
        assert_eq!(owner.read_memory_area(0x1000, 3, false)?, vec![3, 0, 0]);
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), 0);
        owner.write_byte(0x1001, 9, true)?;
        assert_eq!(writes.get(), 2);
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), 2);
    }
    Ok(())
}

#[test]
fn outer_lazy_failure_retains_nested_state_and_consumed_ids() -> Result<(), String> {
    for arch in ARCHES {
        for fail in [false, true] {
            let mut owner = context(arch);
            owner.set_mode(Mode::MemoryArray, true);
            let fired = Rc::new(Cell::new(false));
            let guard = fired.clone();
            owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
                if !guard.replace(true) {
                    scoped.concretize_memory(&MemoryAccess::new(0x3000, 1)?)?;
                    if fail {
                        return Err("outer failure".into());
                    }
                }
                Ok(node.cloned())
            });
            let result = owner.concretize_memory(&MemoryAccess::new(0x1000, 1)?);
            assert_eq!(
                result,
                if fail {
                    Err("outer failure".into())
                } else {
                    Ok(())
                }
            );
            let array = owner
                .symbolic_registry()?
                .current_memory_array()
                .ok_or("Missing nested/outer array")?;
            assert_eq!(array.id(), if fail { 2 } else { 3 });
            assert_eq!(
                array.origin_memory().address(),
                if fail { 0x3000 } else { 0x1000 }
            );
            assert_eq!(
                owner.symbolic_registry()?.next_expression_id(),
                if fail { 3 } else { 4 }
            );
        }
    }
    Ok(())
}

#[test]
fn callback_free_registry_path_stays_independent() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = context(arch);
        owner.set_mode(Mode::MemoryArray, true);
        owner
            .on_symbolic_simplification(CallbackId(0), |_, _| Err("Context allocator only".into()));
        let before = owner.symbolic_registry()?.next_expression_id();
        owner.symbolic_registry_mut()?.erase_memory_byte(0x1000);
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), before);
        assert_eq!(
            owner.concretize_memory(&MemoryAccess::new(0x1000, 1)?),
            Err("Context allocator only".into())
        );
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), before + 1);
    }
    Ok(())
}
