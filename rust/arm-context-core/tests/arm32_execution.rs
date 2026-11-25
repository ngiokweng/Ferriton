//! Binding-free ARM/Thumb programs, conditional state and partial execution failures.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{cell::RefCell, rc::Rc};

fn context(thumb: bool) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Arm32);
    ctx.set_thumb(thumb);
    ctx
}

fn inst(code: &[u8], address: u64) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_opcode(code).unwrap();
    value.set_address(address);
    Rc::new(RefCell::new(value))
}

fn block(codes: &[&[u8]]) -> BasicBlock {
    BasicBlock::from_instructions(
        &codes
            .iter()
            .map(|code| inst(code, 0).borrow().clone())
            .collect::<Vec<_>>(),
    )
}

fn write(ctx: &mut ArmContext, name: &str, value: u32) {
    let reg = ctx.register(name).unwrap();
    ctx.write_register(&reg, &value.into(), false).unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u64 {
    let reg = ctx.register(name).unwrap();
    ctx.read_register(&reg, false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}

#[test]
fn arm_load_compute_store_keeps_symbolic_data_and_taint() {
    let mut ctx = context(false);
    write(&mut ctx, "r11", 0x1000);
    let mut mem = MemoryAccess::new(0x1000, 4).unwrap();
    ctx.write_memory(&mem, &37u32.into(), false).unwrap();
    ctx.symbolize_memory(&mut mem, "input".into()).unwrap();
    ctx.set_memory_taint(&mem, true).unwrap();
    let mut program = block(&[
        &0xe59b1000u32.to_le_bytes(),
        &0xe2812005u32.to_le_bytes(),
        &0xe58b2004u32.to_le_bytes(),
    ]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    assert_eq!(value(&mut ctx, "r2"), 42);
    assert_eq!(value(&mut ctx, "pc"), 0x400c);
    let dst = MemoryAccess::new(0x1004, 4).unwrap();
    assert_eq!(ctx.read_memory(&dst, false).unwrap(), 42u32.into());
    assert!(ctx.memory_ast(&mut dst.clone()).unwrap().is_symbolized());
    assert!(program.instructions().iter().all(Instruction::is_tainted));
}

#[test]
fn arm_thumb_call_and_return_runs_as_a_public_pc_driven_program() {
    let mut ctx = context(false);
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    write(&mut ctx, "pc", 0x4000);
    write(&mut ctx, "r11", 0x1000);
    let mut visited = Vec::new();
    for _ in 0..5 {
        let pc = value(&mut ctx, "pc");
        let codes: Vec<Vec<u8>> = match pc {
            0x4000 => vec![
                0xe3041101u32.to_le_bytes().to_vec(),
                0xe12fff31u32.to_le_bytes().to_vec(),
            ],
            0x4100 => vec![
                0x2207u16.to_le_bytes().to_vec(),
                0x4770u16.to_le_bytes().to_vec(),
            ],
            0x4008 => vec![0xe58b2000u32.to_le_bytes().to_vec()],
            _ => break,
        };
        visited.push((pc, ctx.is_thumb()));
        let mut current = block(&codes.iter().map(Vec::as_slice).collect::<Vec<_>>());
        ctx.processing_block(&mut current, pc).unwrap();
    }
    assert_eq!(visited, [(0x4000, false), (0x4100, true), (0x4008, false)]);
    assert_eq!(value(&mut ctx, "r14"), 0x4008);
    assert_eq!(
        ctx.read_memory(&MemoryAccess::new(0x1000, 4).unwrap(), false)
            .unwrap(),
        7u32.into()
    );
    assert_eq!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .len(),
        2
    );
}

#[test]
fn thumb_arm_call_and_return_restores_odd_link_state() {
    let mut ctx = context(true);
    write(&mut ctx, "pc", 0x4000);
    let mut call = block(&[&[0x45, 0xf2, 0x00, 0x01], &0x4788u16.to_le_bytes()]);
    ctx.processing_block(&mut call, 0x4000).unwrap();
    assert!(!ctx.is_thumb());
    assert_eq!(value(&mut ctx, "pc"), 0x5000);
    assert_eq!(value(&mut ctx, "r14"), 0x4007);
    let mut target = block(&[&0xe3a02007u32.to_le_bytes(), &0xe12fff1eu32.to_le_bytes()]);
    ctx.processing_block(&mut target, 0x5000).unwrap();
    assert!(ctx.is_thumb());
    assert_eq!(value(&mut ctx, "pc"), 0x4006);
    assert_eq!(value(&mut ctx, "r2"), 7);
}

#[test]
fn every_arm_condition_obeys_the_independent_flag_truth_table() {
    for flags in 0u32..16 {
        let (n, z, c, v) = (
            flags & 8 != 0,
            flags & 4 != 0,
            flags & 2 != 0,
            flags & 1 != 0,
        );
        let truths = [
            z,
            !z,
            c,
            !c,
            n,
            !n,
            v,
            !v,
            c && !z,
            !c || z,
            n == v,
            n != v,
            !z && n == v,
            z || n != v,
            true,
        ];
        for (condition, taken) in truths.into_iter().enumerate() {
            let mut ctx = context(false);
            for (name, set) in [("n", n), ("z", z), ("c", c), ("v", v)] {
                write(&mut ctx, name, u32::from(set));
            }
            write(&mut ctx, "r1", 7);
            write(&mut ctx, "r2", 9);
            let current = inst(
                &((condition as u32) << 28 | 0x01a02001).to_le_bytes(),
                0x4000,
            );
            ctx.processing(&current).unwrap();
            assert_eq!(value(&mut ctx, "r2"), if taken { 7 } else { 9 });
            assert_eq!(current.borrow().is_condition_taken(), taken);
            assert_eq!(current.borrow().expressions().len(), 2);
        }
    }
}

#[test]
fn false_conditional_move_still_reads_and_writes_the_old_destination() {
    let mut ctx = context(false);
    write(&mut ctx, "r2", 9);
    let writes = Rc::new(RefCell::new(Vec::new()));
    let rows = writes.clone();
    ctx.on_register_write(CallbackId(1), move |_, register, value| {
        rows.borrow_mut()
            .push((register.get_name().to_string(), value.clone()));
        Ok(())
    });
    let current = inst(&0x01a02001u32.to_le_bytes(), 0x4000);
    ctx.processing(&current).unwrap();
    assert_eq!(
        writes
            .borrow()
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        ["r2", "pc"]
    );
    assert_eq!(writes.borrow()[0].1, 9u32.into());
    assert!(!current.borrow().is_condition_taken());
    // Both condition constructions and both old-destination reads retain distinct nodes.
    assert_eq!(current.borrow().reads().len(), 5);
}

#[test]
fn ite_uses_old_flags_and_thumb_it_suppresses_narrow_flag_updates() {
    for zero in [0, 1] {
        let mut ctx = context(true);
        write(&mut ctx, "z", zero);
        let mut current = block(&[
            &0xbf0cu16.to_le_bytes(),
            &0x2207u16.to_le_bytes(),
            &0x2209u16.to_le_bytes(),
        ]);
        ctx.processing_block(&mut current, 0x4000).unwrap();
        assert_eq!(value(&mut ctx, "r2"), if zero == 1 { 7 } else { 9 });
        assert_eq!(value(&mut ctx, "z"), u64::from(zero));
        assert!(!current.instructions()[1].is_update_flag());
        assert!(!current.instructions()[2].is_update_flag());
    }
}

#[test]
fn prepared_bl_uses_raw_pc_for_the_link_and_instruction_address_for_target() {
    let mut ctx = context(false);
    let current = inst(&0xeb000006u32.to_le_bytes(), 0x4000);
    ctx.disassemble(&mut current.borrow_mut()).unwrap();
    write(&mut ctx, "pc", 0x9000);
    ctx.build_semantics(&current).unwrap();
    assert_eq!(value(&mut ctx, "r14"), 0x9004);
    assert_eq!(value(&mut ctx, "pc"), 0x4020);
}

#[test]
fn native_cbnz_taken_metadata_is_preserved_on_both_outcomes() {
    for input in [0, 1] {
        let mut ctx = context(true);
        write(&mut ctx, "r1", input);
        let current = inst(&0xb971u16.to_le_bytes(), 0x4000);
        ctx.processing(&current).unwrap();
        assert_eq!(current.borrow().is_condition_taken(), input == 0);
        assert_eq!(
            value(&mut ctx, "pc"),
            if input == 0 { 0x4002 } else { 0x4020 }
        );
    }
}

#[test]
fn source_pc_uses_the_current_instruction_pipeline_offset() {
    let mut arm = context(false);
    arm.processing(&inst(&0xe1a0200fu32.to_le_bytes(), 0x4000))
        .unwrap();
    assert_eq!(value(&mut arm, "r2"), 0x4008);
    let mut thumb = context(true);
    thumb
        .processing(&inst(&0x467au16.to_le_bytes(), 0x4002))
        .unwrap();
    assert_eq!(value(&mut thumb, "r2"), 0x4006);
}

#[test]
fn failed_call_keeps_the_published_link_and_skips_paths() {
    let mut ctx = context(false);
    write(&mut ctx, "pc", 0x4000);
    ctx.on_register_write(CallbackId(1), |_, reg, _| {
        if reg.get_name() == "pc" {
            Err("pc-stop".into())
        } else {
            Ok(())
        }
    });
    let current = inst(&0xeb000006u32.to_le_bytes(), 0x4000);
    assert_eq!(ctx.processing(&current).unwrap_err(), "pc-stop");
    assert_eq!(value(&mut ctx, "r14"), 0x4004);
    assert_eq!(value(&mut ctx, "pc"), 0x4000);
    assert_eq!(current.borrow().expressions().len(), 1);
    assert!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .is_empty()
    );
}

#[test]
fn callback_scoped_execution_changes_the_active_owner() {
    let mut ctx = context(true);
    let current = inst(&0x2207u16.to_le_bytes(), 0x4000);
    let nested = current.clone();
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        owner.processing(&nested).map(|_| ())
    });
    let trigger = ctx.register("r12").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert_eq!(value(&mut ctx, "r2"), 7);
    assert_eq!(value(&mut ctx, "pc"), 0x4002);
}

#[test]
fn arm_arithmetic_preserves_signed_overflow_and_unsigned_carry() {
    for (input, result, carry, overflow) in [(0x7fffffff, 0x80000000, 0, 1), (u32::MAX, 0, 1, 0)] {
        let mut ctx = context(false);
        write(&mut ctx, "r1", input);
        ctx.processing(&inst(&0xe2912001u32.to_le_bytes(), 0x4000))
            .unwrap();
        assert_eq!(value(&mut ctx, "r2"), result);
        assert_eq!(value(&mut ctx, "c"), carry);
        assert_eq!(value(&mut ctx, "v"), overflow);
    }
}

#[test]
fn malformed_prepared_shift_metadata_returns_an_error_without_panicking() {
    let mut ctx = context(false);
    let current = inst(&0xe1b02081u32.to_le_bytes(), 0x4000);
    ctx.disassemble(&mut current.borrow_mut()).unwrap();
    let flag = ctx.register("z").unwrap();
    current.borrow_mut().operands_mut()[1]
        .register_mut()
        .properties_mut()
        .set_shift_register(flag.get_id().0);
    assert!(ctx.build_semantics(&current).is_err());
}

#[test]
fn pre_ir_callback_can_remove_prepared_operands_without_an_index_panic() {
    let mut ctx = context(false);
    let current = inst(&0xe3452678u32.to_le_bytes(), 0x4000);
    ctx.disassemble(&mut current.borrow_mut()).unwrap();
    current.borrow_mut().set_address(0);
    let target = current.clone();
    ctx.on_register_read(CallbackId(1), move |_, register| {
        if register.get_name() == "pc" {
            target.borrow_mut().operands_mut().clear();
        }
        Ok(())
    });
    assert_eq!(
        ctx.build_semantics(&current).unwrap_err(),
        "Context::build_semantics(): Unsupported or malformed integer operands."
    );
}
