//! Typed instruction-read boundaries on both actual ARM CPU implementations.

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, OperandWrapper};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn setup(arch: Architecture) -> Result<(ArmContext, Register, Register), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    let arm = arch == Architecture::Arm32;
    let base = ctx.register(if arm { "r0" } else { "x0" })?;
    let index = ctx.register(if arm { "r1" } else { "x1" })?;
    ctx.write_register(&base, &0xfcu32.into(), false)?;
    ctx.write_register(&index, &4u32.into(), false)?;
    ctx.write_memory(&MemoryAccess::new(0x100, 4)?, &0x44332211u32.into(), false)?;
    ctx.write_memory(&MemoryAccess::new(0x200, 4)?, &0xaabbccddu32.into(), false)?;
    Ok((ctx, base, index))
}

#[test]
fn refresh_combines_old_symbolic_byte_and_new_concrete_bytes_once() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        for wrapped in [false, true] {
            let (mut ctx, base, index) = setup(arch)?;
            let old = ctx
                .symbolize_memory_without_callbacks(&MemoryAccess::new(0x101, 1)?, "old".into())?;
            let mut memory = MemoryAccess::new(0x100, 4)?;
            *memory.base_mut() = base.clone();
            *memory.index_mut() = index;
            *memory.scale_mut() = Immediate::new(1, base.get_size())?;
            ctx.init_lea_ast(&mut memory, true)?;
            let calls = Rc::new(RefCell::new(0));
            let seen = calls.clone();
            ctx.on_memory_read(CallbackId(0), move |owner, _| {
                *seen.borrow_mut() += 1;
                owner.write_register(&base, &0x1fcu32.into(), false)
            });
            let mut inst = Instruction::default();
            let node = if wrapped {
                let mut operand = OperandWrapper::from_memory(&memory);
                let node = ctx.operand_ast_for_instruction(&mut inst, &mut operand)?;
                memory = operand.memory().clone();
                node
            } else {
                ctx.memory_ast_for_instruction(&mut inst, &mut memory)?
            };
            assert_eq!(*calls.borrow(), 1);
            assert_eq!(memory.address(), 0x200);
            assert_eq!(node.evaluate(), BigUint::from(0xaabb22ddu32));
            let load = inst
                .loads()
                .groups()
                .flat_map(|g| g.members())
                .next()
                .ok_or("missing load")?;
            assert_eq!(load.value().address(), 0x200);
            assert!(load.node().ok_or("missing node")?.ptr_eq(&node));
            ctx.set_concrete_memory_variable(&old, 0x99u32.into())?;
            ctx.write_memory(&MemoryAccess::new(0x200, 4)?, &0x01020304u32.into(), false)?;
            assert_eq!(node.evaluate(), BigUint::from(0xaabb99ddu32));
        }
    }
    Ok(())
}

#[test]
fn implicit_failures_preserve_load_earlier_inputs_and_existing_state() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        for fail in 0..3 {
            let (mut ctx, base, index) = setup(arch)?;
            let segment = ctx.register(if arch == Architecture::Arm32 {
                "r2"
            } else {
                "x2"
            })?;
            let mut memory = MemoryAccess::new(0x100, 4)?;
            *memory.segment_mut() = segment.clone();
            *memory.base_mut() = base.clone();
            *memory.index_mut() = index.clone();
            let ids = [segment.get_id(), base.get_id(), index.get_id()];
            let trace = Rc::new(RefCell::new(Vec::new()));
            let seen = trace.clone();
            ctx.on_register_read(CallbackId(0), move |_, r| {
                seen.borrow_mut().push(r.get_id());
                if r.get_id() == ids[fail] {
                    Err("input failure".into())
                } else {
                    Ok(())
                }
            });
            let mut inst = Instruction::default();
            inst.set_address(0x1234);
            inst.set_taint(true);
            let seed = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
            inst.immediates_mut()
                .insert(&Immediate::new(7, 1)?, Some(&seed));
            assert_eq!(
                ctx.memory_ast_for_instruction(&mut inst, &mut memory)
                    .err()
                    .as_deref(),
                Some("input failure")
            );
            assert_eq!(&*trace.borrow(), &ids[..=fail]);
            assert_eq!(inst.loads().len(), 1);
            assert_eq!(inst.reads().len(), fail);
            assert_eq!(inst.immediates().len(), 1);
            assert_eq!(inst.address(), 0x1234);
            assert!(inst.is_tainted());
            assert!(memory.lea().is_none());
            ctx.read_register(&index, true)?;
            assert_eq!(trace.borrow().len(), fail + 1);
        }
    }
    Ok(())
}

#[test]
fn failed_refresh_publishes_nothing_and_keeps_both_read_kinds_suppressed() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, base, index) = setup(arch)?;
        let mut memory = MemoryAccess::new(0x100, 4)?;
        *memory.base_mut() = base.clone();
        *memory.index_mut() = index;
        *memory.scale_mut() = Immediate::new(1, base.get_size())?;
        ctx.init_lea_ast(&mut memory, true)?;
        let old = memory.lea().ok_or("missing LEA")?;
        let calls = Rc::new(RefCell::new([0, 0]));
        let seen = calls.clone();
        let source = base.clone();
        ctx.on_memory_read(CallbackId(0), move |owner, _| {
            seen.borrow_mut()[0] += 1;
            owner.write_register(&source, &0x1fcu32.into(), false)
        });
        let seen = calls.clone();
        ctx.on_register_read(CallbackId(0), move |_, _| {
            seen.borrow_mut()[1] += 1;
            Err("refresh failure".into())
        });
        let mut inst = Instruction::default();
        assert_eq!(
            ctx.memory_ast_for_instruction(&mut inst, &mut memory)
                .err()
                .as_deref(),
            Some("refresh failure")
        );
        assert_eq!(memory.address(), 0x100);
        assert!(old.ptr_eq(&memory.lea().ok_or("missing old LEA")?));
        assert!(inst.loads().is_empty() && inst.reads().is_empty());
        ctx.read_memory(&memory, true)?;
        ctx.read_register(&base, true)?;
        assert_eq!(*calls.borrow(), [1, 1]);
    }
    Ok(())
}

#[test]
fn scoped_callback_dispatch_records_completed_operands_without_count_inputs() -> Result<(), String>
{
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let (mut ctx, mut base, index) = setup(arch)?;
        base.properties_mut().set_shift_type(7)?;
        base.properties_mut().set_shift_register(index.get_id().0);
        let count = Rc::new(RefCell::new(0));
        let seen = count.clone();
        ctx.on_register_read(CallbackId(0), move |_, _| {
            *seen.borrow_mut() += 1;
            Ok(())
        });
        let nested = Rc::new(RefCell::new(Instruction::default()));
        let effects = nested.clone();
        ctx.on_memory_read(CallbackId(0), move |owner, _| {
            let mut inst = effects.borrow_mut();
            let node = owner.register_ast_for_instruction(&mut inst, &base)?;
            assert_eq!(node.evaluate(), BigUint::from(0xfc0u32));
            let zero = owner.immediate_ast_for_instruction(&mut inst, &Immediate::default())?;
            assert_eq!(zero.bitvector_size(), 1);
            let mut operand = OperandWrapper::from_memory(&MemoryAccess::new(0x200, 4)?);
            let load = owner.operand_ast_for_instruction(&mut inst, &mut operand)?;
            assert_eq!(load.evaluate(), BigUint::from(0xaabbccddu32));
            assert_eq!(
                owner
                    .memory_ast(&mut MemoryAccess::new(0x100, 4)?)?
                    .evaluate(),
                BigUint::from(0x44332211u32)
            );
            let mut immediate = OperandWrapper::from_immediate(&Immediate::new(9, 1)?);
            assert_eq!(
                owner.operand_ast(&mut immediate)?.evaluate(),
                BigUint::from(9u32)
            );
            Ok(())
        });
        ctx.read_memory(&MemoryAccess::new(0x100, 4)?, true)?;
        let inst = nested.borrow();
        assert_eq!(inst.reads().len(), 1);
        assert_eq!(inst.immediates().len(), 1);
        assert_eq!(inst.loads().len(), 1);
        assert_eq!(*count.borrow(), 2);
    }
    Ok(())
}

#[test]
fn published_array_load_remains_live_after_a_later_failing_input() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        for live in [false, true] {
            let (mut ctx, base, _) = setup(arch)?;
            ctx.write_register(&base, &0x100u32.into(), false)?;
            ctx.set_mode(Mode::MemoryArray, true);
            ctx.set_mode(Mode::SymbolizeLoad, live);
            let address = ctx.symbolize_register_without_callbacks(&base, "address".into())?;
            let mut memory = MemoryAccess::new(0x100, 4)?;
            *memory.base_mut() = base;
            ctx.init_lea_ast(&mut memory, true)?;
            ctx.write_memory(&memory, &0x44332211u32.into(), false)?;
            ctx.write_memory(&MemoryAccess::new(0x200, 4)?, &0xaabbccddu32.into(), false)?;
            ctx.on_register_read(CallbackId(0), move |owner, _| {
                owner.set_concrete_register_variable(&address, 0x200u32.into())?;
                Err("later failure".into())
            });
            let mut inst = Instruction::default();
            assert!(
                ctx.memory_ast_for_instruction(&mut inst, &mut memory)
                    .is_err()
            );
            let load = inst
                .loads()
                .groups()
                .flat_map(|g| g.members())
                .next()
                .ok_or("missing load")?;
            assert_eq!(
                load.node().ok_or("missing node")?.evaluate(),
                BigUint::from(if live { 0xaabbccddu32 } else { 0x44332211 })
            );
            assert!(inst.reads().is_empty());
        }
    }
    Ok(())
}

#[test]
fn undefined_engine_precedes_every_new_dispatch_path() {
    let mut ctx = ArmContext::new();
    let mut inst = Instruction::default();
    let mut memory = MemoryAccess::default();
    let mut op = OperandWrapper::from_memory(&memory);
    let wanted = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.";
    assert_eq!(ctx.memory_ast(&mut memory).err().as_deref(), Some(wanted));
    assert_eq!(ctx.operand_ast(&mut op).err().as_deref(), Some(wanted));
    assert_eq!(
        ctx.memory_ast_for_instruction(&mut inst, &mut memory)
            .err()
            .as_deref(),
        Some(wanted)
    );
    assert_eq!(
        ctx.operand_ast_for_instruction(&mut inst, &mut op)
            .err()
            .as_deref(),
        Some(wanted)
    );
    assert_eq!(
        ctx.register_ast_for_instruction(&mut inst, &Register::default())
            .err()
            .as_deref(),
        Some(wanted)
    );
    assert_eq!(
        ctx.immediate_ast_for_instruction(&mut inst, &Immediate::default())
            .err()
            .as_deref(),
        Some(wanted)
    );
    assert!(inst.loads().is_empty() && inst.reads().is_empty() && inst.immediates().is_empty());
}
