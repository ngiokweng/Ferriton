//! Binding-free checks of callback ordering, retained graphs and LEA mutation.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn setup(arch: Architecture) -> Result<(ArmContext, Register, Register, MemoryAccess), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    let (base, index) = if arch == Architecture::Arm32 {
        ("r0", "r1")
    } else {
        ("x0", "x1")
    };
    let (base, index) = (ctx.register(base)?, ctx.register(index)?);
    ctx.write_register(&base, &256u32.into(), false)?;
    ctx.write_register(&index, &3u32.into(), false)?;
    let mut memory = MemoryAccess::new(8192, 4)?;
    *memory.base_mut() = base.clone();
    *memory.index_mut() = index.clone();
    memory.scale_mut().set_value(4, base.get_size())?;
    memory.displacement_mut().set_value(8, base.get_size())?;
    Ok((ctx, base, index, memory))
}

#[test]
fn each_hook_refreshes_before_the_next_hook_and_physical_read() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, base, index, mut memory) = setup(arch)?;
        ctx.init_lea_ast(&mut memory, false)?;
        assert_eq!(memory.address(), 276);
        let retained = memory.lea().ok_or("Missing LEA")?;
        ctx.write_byte(540, 170, false)?;
        ctx.write_byte(800, 187, false)?;
        let seen = Rc::new(RefCell::new(Vec::new()));
        for hook in 0..2u32 {
            let (seen, base, index) = (seen.clone(), base.clone(), index.clone());
            ctx.on_memory_read(CallbackId(hook.into()), move |owner, cell| {
                seen.borrow_mut().push(cell.address());
                // A nested read of the active kind bypasses hooks and refresh.
                let mut nested = cell.clone();
                owner.read_memory_with_lea(&mut nested, true)?;
                assert_eq!(nested.address(), cell.address());
                owner.write_register(&base, &(512 + hook * 256).into(), false)?;
                owner.write_register(&index, &(5 + hook).into(), false)
            });
        }
        assert_eq!(
            ctx.read_memory_with_lea(&mut memory, true)?,
            BigUint::from(187u32)
        );
        assert_eq!(*seen.borrow(), [276, 540]);
        assert_eq!(memory.address(), 800);
        assert_eq!(retained.evaluate(), BigUint::from(276u32));
        assert!(!retained.ptr_eq(&memory.lea().ok_or("Missing refreshed LEA")?));
    }
    Ok(())
}

#[test]
fn refresh_register_error_keeps_the_old_operand_and_both_suppression_flags() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, base, _, mut memory) = setup(arch)?;
        ctx.init_lea_ast(&mut memory, true)?;
        let retained = memory.lea().ok_or("Missing LEA")?;
        let memory_calls = Rc::new(RefCell::new(0));
        let calls = memory_calls.clone();
        ctx.on_memory_read(CallbackId(0), move |_, _| {
            *calls.borrow_mut() += 1;
            Ok(())
        });
        ctx.on_register_read(CallbackId(1), |_, _| Err("register callback failed".into()));
        assert_eq!(
            ctx.read_memory_with_lea(&mut memory, true),
            Err("register callback failed".into())
        );
        assert_eq!(memory.address(), 276);
        assert!(retained.ptr_eq(&memory.lea().ok_or("Missing retained LEA")?));
        ctx.read_memory_with_lea(&mut memory, true)?;
        assert_eq!(ctx.read_register(&base, true)?, BigUint::from(256u32));
        assert_eq!(*memory_calls.borrow(), 1);
    }
    Ok(())
}

#[test]
fn operands_materialize_in_read_order_and_force_modes_keep_native_behavior() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, base, index, mut memory) = setup(arch)?;
        let written = base.clone();
        ctx.on_register_read(CallbackId(0), move |owner, register| {
            if register.get_id() == index.get_id() {
                owner.write_register(&written, &512u32.into(), false)?;
            }
            Ok(())
        });
        ctx.init_lea_ast_engine(&mut memory, false)?;
        assert_eq!(memory.address(), 8192);
        assert_eq!(
            memory.lea().ok_or("Missing LEA")?.evaluate(),
            BigUint::from(276u32)
        );
        assert_eq!(ctx.read_register(&base, false)?, BigUint::from(512u32));
        memory.set_pc_relative(1024);
        memory.index_mut().properties_mut().set_subtracted(true);
        ctx.init_lea_ast(&mut memory, false)?;
        assert_eq!(memory.address(), 1020);
        let mut empty = MemoryAccess::default();
        let sentinel = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
        empty.set_lea(Some(&sentinel));
        ctx.init_lea_ast_engine(&mut empty, true)?;
        assert!(sentinel.ptr_eq(&empty.lea().ok_or("Missing sentinel")?));
    }
    Ok(())
}
