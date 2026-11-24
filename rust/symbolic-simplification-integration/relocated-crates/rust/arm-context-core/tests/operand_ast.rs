//! Typed checks of decorated operand construction and callback ownership transitions.

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn setup(arch: Architecture) -> Result<(ArmContext, Register, Register), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    let arm = arch == Architecture::Arm32;
    let base = ctx.register(if arm { "r0" } else { "x0" })?;
    let count = ctx.register(if arm { "r1" } else { "x1" })?;
    ctx.write_register(&base, &0x8000_0081u32.into(), false)?;
    ctx.write_register(&count, &257u32.into(), false)?;
    Ok((ctx, base, count))
}

#[test]
fn extension_precedes_shift_and_lane_while_immediates_only_shift() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, mut base, _) = setup(arch)?;
        let width = base.get_bit_size();
        let p = base.properties_mut();
        p.set_extend_type(5)?;
        p.set_extended_size(width)?;
        p.set_shift_type(10)?;
        p.set_shift_immediate(1);
        p.set_vas_type(4)?;
        p.set_vector_index(9);
        let node = ctx.register_ast(&base)?;
        assert_eq!(node.bitvector_size(), width);
        assert_eq!(node.evaluate(), (BigUint::from(1u32) << width) - 254u32);
        let mut imm = Immediate::new(0x81, 1)?;
        *imm.properties_mut() = *base.properties();
        imm.properties_mut().set_shift_type(2)?;
        assert_eq!(ctx.immediate_ast(&imm)?.evaluate(), BigUint::from(2u32));
        base.properties_mut().set_extend_type(0)?;
        base.properties_mut().set_shift_type(2)?;
        assert_eq!(ctx.register_ast(&base)?.bitvector_size(), width);
        base.properties_mut().set_shift_type(0)?;
        assert!(ctx.register_ast(&base).is_err());
    }
    Ok(())
}

#[test]
fn rotation_modes_distinguish_frozen_and_live_low_byte_counts() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        for live in [false, true] {
            let (mut ctx, mut base, count) = setup(arch)?;
            let width = base.get_bit_size();
            ctx.write_register(&base, &1u32.into(), false)?;
            ctx.symbolize_register_without_callbacks(&base, "source".into())?;
            let variable = ctx.symbolize_register_without_callbacks(&count, "count".into())?;
            ctx.set_mode(Mode::SymbolizeIndexRotation, live);
            base.properties_mut().set_shift_type(9)?;
            base.properties_mut().set_shift_register(count.get_id().0);
            let node = ctx.register_ast(&base)?;
            assert_eq!(node.evaluate(), BigUint::from(1u32) << (width - 1));
            ctx.set_concrete_register_variable(&variable, 258u32.into())?;
            ctx.concretize_register(&base)?;
            ctx.concretize_register(&count)?;
            assert_eq!(
                node.evaluate(),
                BigUint::from(1u32) << (width - if live { 2 } else { 1 })
            );
        }
    }
    Ok(())
}

#[test]
fn source_materializes_before_count_callback_and_scoped_reentry_is_suppressed() -> Result<(), String>
{
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, mut base, count) = setup(arch)?;
        base.properties_mut().set_shift_type(7)?;
        base.properties_mut().set_shift_register(count.get_id().0);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let (trace, source) = (seen.clone(), base.clone());
        ctx.on_register_read(CallbackId(0), move |owner, read| {
            trace.borrow_mut().push(read.get_id());
            let nested = owner.register_ast(read)?;
            assert_eq!(nested.evaluate(), owner.register_ast(read)?.evaluate());
            let immediate = Immediate::new(3, 1)?;
            assert_eq!(
                owner.immediate_ast(&immediate)?.evaluate(),
                BigUint::from(3u32)
            );
            if read.get_id() == count.get_id() {
                owner.write_register(&source, &7u32.into(), false)?;
                owner.write_register(read, &2u32.into(), false)?;
                owner.symbolize_register_without_callbacks(read, "callback-count".into())?;
            }
            Ok(())
        });
        let node = ctx.register_ast(&base)?;
        let width = base.get_bit_size();
        let mask = (BigUint::from(1u32) << width) - 1u32;
        assert_eq!(node.evaluate(), (BigUint::from(0x8000_0081u32) << 2) & mask);
        assert!(node.is_symbolized());
        assert_eq!(ctx.read_register(&base, false)?, BigUint::from(7u32));
        assert_eq!(seen.borrow().len(), 2);
    }
    Ok(())
}

#[test]
fn callback_can_select_source_owner_and_later_update_retained_reference() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, mut base, count) = setup(arch)?;
        base.properties_mut().set_shift_type(7)?;
        base.properties_mut().set_shift_register(count.get_id().0);
        let source = base.clone();
        ctx.on_register_read(CallbackId(0), move |owner, read| {
            if read.get_id() == source.get_id() {
                owner.symbolize_register_without_callbacks(&source, "hook-source".into())?;
            } else {
                let variable = owner.symbolic_registry()?.variable(0)?;
                owner.set_concrete_register_variable(&variable, 9u32.into())?;
                owner.concretize_register(&source)?;
            }
            Ok(())
        });
        let node = ctx.register_ast(&base)?;
        assert!(node.is_symbolized());
        assert_eq!(node.evaluate(), BigUint::from(18u32));
        assert!(!ctx.is_register_symbolized(&base)?);
        let variable = ctx.symbolic_registry()?.variable(0)?;
        ctx.set_concrete_register_variable(&variable, 11u32.into())?;
        assert_eq!(node.evaluate(), BigUint::from(22u32));
    }
    Ok(())
}

#[test]
fn count_callback_failure_keeps_suppression_and_lea_publication_atomic() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, mut base, count) = setup(arch)?;
        base.properties_mut().set_shift_type(7)?;
        base.properties_mut().set_shift_register(count.get_id().0);
        let reads = Rc::new(RefCell::new(0));
        let calls = reads.clone();
        ctx.on_register_read(CallbackId(0), move |_, reg| {
            *calls.borrow_mut() += 1;
            if reg.get_id() == count.get_id() {
                return Err("count failure".into());
            }
            Ok(())
        });
        let mut memory = MemoryAccess::new(8192, 4)?;
        *memory.base_mut() = base;
        let sentinel = AstContext::bitvector(&ctx.ast_context(), 77u32.into(), 32)?;
        memory.set_lea(Some(&sentinel));
        assert_eq!(
            ctx.init_lea_ast(&mut memory, true),
            Err("count failure".into())
        );
        assert_eq!(memory.address(), 8192);
        assert!(sentinel.ptr_eq(&memory.lea().ok_or("Missing sentinel")?));
        ctx.init_lea_ast(&mut memory, true)?;
        assert_eq!(*reads.borrow(), 2);
        assert_ne!(memory.address(), 8192);
    }
    Ok(())
}

#[test]
fn carry_alias_widths_and_vector_arrangement_keep_native_contracts() -> Result<(), String> {
    let (mut arm, mut base, _) = setup(Architecture::Arm32)?;
    arm.write_register(&base, &2u32.into(), false)?;
    let carry = arm.register("c")?;
    arm.write_register(&carry, &1u32.into(), false)?;
    let variable = arm.symbolize_register_without_callbacks(&carry, "carry".into())?;
    base.properties_mut().set_shift_type(5)?;
    let node = arm.register_ast(&base)?;
    assert_eq!(node.evaluate(), BigUint::from(0x8000_0001u32));
    arm.set_concrete_register_variable(&variable, 0u32.into())?;
    assert_eq!(node.evaluate(), BigUint::from(1u32));
    let (mut a64, mut x0, count) = setup(Architecture::Aarch64)?;
    x0.properties_mut().set_shift_type(5)?;
    assert_eq!(
        a64.register_ast(&x0).err().as_deref(),
        Some("AArch64Cpu::getRegister(): Invalid register for this architecture.")
    );
    a64.symbolize_register_without_callbacks(&x0, "parent".into())?;
    let mut w0 = a64.register("w0")?;
    w0.properties_mut().set_shift_type(7)?;
    w0.properties_mut().set_shift_register(count.get_id().0);
    assert!(a64.register_ast(&w0).is_err());
    w0.properties_mut()
        .set_shift_register(a64.register("w1")?.get_id().0);
    assert_eq!(a64.register_ast(&w0)?.evaluate(), BigUint::from(258u32));
    let mut vector = a64.register("q0")?;
    a64.write_register(
        &vector,
        &((BigUint::from(7u32) << 64) | BigUint::from(5u32)),
        false,
    )?;
    vector.properties_mut().set_vas_type(14)?;
    vector.properties_mut().set_vector_index(1);
    let node = a64.register_ast(&vector)?;
    assert_eq!(node.bitvector_size(), 64);
    assert_eq!(node.evaluate(), BigUint::from(7u32));
    vector.properties_mut().set_vector_index(-2);
    assert!(a64.register_ast(&vector).is_err());
    Ok(())
}

#[test]
fn undefined_engine_errors_precede_operand_validation() {
    let mut ctx = ArmContext::new();
    let wanted = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.";
    assert_eq!(
        ctx.register_ast(&Register::default()).err().as_deref(),
        Some(wanted)
    );
    assert_eq!(
        ctx.immediate_ast(&Immediate::default()).err().as_deref(),
        Some(wanted)
    );
}
