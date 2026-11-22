use std::{cell::Cell, rc::Rc};

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn context(arch: Architecture) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    ctx
}

#[test]
fn cross_kind_recursion_uses_the_same_physical_state() {
    for arch in ARCHES {
        let mut ctx = context(arch);
        let name = if arch == Architecture::Arm32 {
            "r0"
        } else {
            "w0"
        };
        let register = ctx.register(name).unwrap();
        let memory_reads = Rc::new(Cell::new(0));
        let register_reads = Rc::new(Cell::new(0));
        let register_writes = Rc::new(Cell::new(0));
        let memory_writes = Rc::new(Cell::new(0));
        let reads = memory_reads.clone();
        ctx.on_memory_read(CallbackId(0), move |owner, mem| {
            reads.set(reads.get() + 1);
            let reg = owner.register(name)?;
            let value = owner.read_register(&reg, true)?;
            owner.write_register(&reg, &value, true)?;
            owner.write_byte(mem.address(), u8::try_from(&value).unwrap(), true)
        });
        let reads = register_reads.clone();
        ctx.on_register_read(CallbackId(1), move |owner, reg| {
            reads.set(reads.get() + 1);
            let prior = owner.read_register(reg, true)?;
            assert_eq!(prior, BigUint::from(0u8));
            let replacement = BigUint::from(owner.read_byte(2, true)?);
            owner.write_register(reg, &replacement, false)
        });
        let writes = register_writes.clone();
        ctx.on_register_write(CallbackId(2), move |owner, reg, _| {
            writes.set(writes.get() + 1);
            owner.write_register(reg, &BigUint::from(91u8), true)
        });
        let writes = memory_writes.clone();
        ctx.on_memory_write(CallbackId(3), move |owner, mem, _| {
            writes.set(writes.get() + 1);
            owner.write_byte(mem.address() + 1, 83, true)
        });

        ctx.write_byte(2, 17, false).unwrap();
        assert_eq!(ctx.read_byte(0, true).unwrap(), 17);
        assert_eq!(ctx.read_memory_area(0, 3, false).unwrap(), [17, 83, 17]);
        assert_eq!(
            ctx.read_register(&register, false).unwrap(),
            BigUint::from(17u8)
        );
        assert_eq!(
            [
                memory_reads.get(),
                register_reads.get(),
                memory_writes.get(),
                register_writes.get()
            ],
            [1; 4]
        );
    }
}

#[test]
fn write_and_sync_failures_leave_different_commits_at_wrapped_addresses() {
    let base = u64::MAX;
    let cells = [base, 0, 1].map(|address| MemoryAccess::new(address, 1).unwrap());
    for arch in ARCHES {
        let mut ctx = context(arch);
        ctx.set_mode(Mode::MemoryArray, true);
        ctx.write_memory_area(base, &[10, 20, 30], false).unwrap();
        for cell in &cells {
            ctx.symbolize_memory_without_callbacks(cell, String::new())
                .unwrap();
        }
        ctx.on_memory_write(CallbackId(10), |_, mem, _| {
            if mem.address() == 0 {
                Err("write failed".into())
            } else {
                Ok(())
            }
        });
        ctx.on_memory_read(CallbackId(11), |owner, mem| {
            assert_eq!(owner.read_memory_area(u64::MAX, 3, false)?[1..], [5, 6]);
            if mem.address() == 0 {
                Err("sync failed".into())
            } else {
                owner.write_raw_byte(mem.address(), 91)
            }
        });

        assert_eq!(
            ctx.write_memory_area(base, &[1, 2, 3], true).unwrap_err(),
            "write failed"
        );
        assert_eq!(ctx.read_memory_area(base, 3, false).unwrap(), [1, 20, 30]);
        let prior = ctx.symbolic_registry().unwrap();
        assert!(cells.iter().all(|mem| prior.is_memory_symbolized(mem)));

        assert_eq!(
            ctx.write_memory_area(base, &[4, 5, 6], false).unwrap_err(),
            "sync failed"
        );
        assert_eq!(ctx.read_memory_area(base, 3, false).unwrap(), [91, 5, 6]);
        let after = ctx.symbolic_registry().unwrap();
        assert!(!after.is_memory_symbolized(&cells[0]));
        assert!(after.is_memory_symbolized(&cells[1]));
        assert!(after.is_memory_symbolized(&cells[2]));

        ctx.remove_callback(CallbackKind::MemoryRead, CallbackId(11))
            .unwrap();
        ctx.clear_architecture().unwrap();
        ctx.reset();
        ctx.set_architecture(arch);
        ctx.on_memory_write(CallbackId(10), |_, _, _| Err("suppressed write".into()));
        ctx.on_memory_read(CallbackId(11), |_, _| Err("suppressed read".into()));
        ctx.write_byte(0, 31, true).unwrap();
        assert_eq!(ctx.read_byte(0, true).unwrap(), 31);
    }
}

#[test]
fn register_alias_preserves_the_saved_symbol_and_clear_preserves_the_new_owner() {
    for arch in ARCHES {
        let mut ctx = context(arch);
        let (alias, parent) = match arch {
            Architecture::Arm32 => ("r0", "r0"),
            Architecture::Aarch64 => ("w0", "x0"),
        };
        let alias = ctx.register(alias).unwrap();
        let parent = ctx.register(parent).unwrap();
        ctx.write_register(&alias, &BigUint::from(7u8), false)
            .unwrap();
        let variable = ctx
            .symbolize_register_without_callbacks(&alias, String::new())
            .unwrap();
        let old = ctx.symbolic_register(&parent).unwrap().unwrap();
        let alias_name = alias.get_name().to_owned();
        let parent_probe = parent.clone();
        ctx.on_register_write(CallbackId(0), move |owner, register, value| {
            assert_eq!(register.get_name(), alias_name);
            assert_eq!(*value, BigUint::from(31u8));
            assert!(owner.is_register_symbolized(&parent_probe)?);
            Ok(())
        });
        ctx.write_register(&alias, &(BigUint::from(1u8) << alias.get_bit_size()), true)
            .unwrap_err();
        ctx.write_register(&alias, &BigUint::from(31u8), true)
            .unwrap();
        assert!(!ctx.is_register_symbolized(&parent).unwrap());
        assert_eq!(old.root().unwrap().evaluate(), BigUint::from(7u8));
        assert_eq!(
            ctx.symbolic_registry()
                .unwrap()
                .concrete_variable_value(&variable)
                .unwrap(),
            BigUint::from(7u8)
        );

        ctx.symbolize_register_without_callbacks(&alias, String::new())
            .unwrap();
        ctx.set_mode(Mode::AlignedMemory, true);
        ctx.set_thumb(true);
        let ast = ctx.ast_context();
        let node = AstContext::bitvector(&ast, BigUint::from(97u8), 8).unwrap();
        ctx.clear_architecture().unwrap();
        assert!(Rc::ptr_eq(&ast, &ctx.ast_context()));
        assert!(ctx.is_register_symbolized(&parent).unwrap());
        ctx.reset();
        assert!(!Rc::ptr_eq(&ast, &ctx.ast_context()));
        assert_eq!(node.evaluate(), BigUint::from(97u8));
        assert_eq!(ctx.is_thumb(), arch == Architecture::Arm32);
        assert!(!ctx.is_mode_enabled(Mode::AlignedMemory));
        assert!(!ctx.is_mode_enabled(Mode::PcTrackingSymbolic));
        assert!(!ctx.is_register_symbolized(&parent).unwrap());
        ctx.set_architecture(arch);
        assert!(!ctx.is_thumb());
    }
}
