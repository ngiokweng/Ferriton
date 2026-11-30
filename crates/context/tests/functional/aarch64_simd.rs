//! Public SIMD workloads and independent byte/integer models without Python bindings.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess, OperandWrapper};
use num_bigint::BigUint;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    write(&mut ctx, "x11", 0x1000);
    ctx
}

fn inst(word: u32) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_opcode(&word.to_le_bytes()).unwrap();
    value.set_address(0x4000);
    Rc::new(RefCell::new(value))
}

fn block(words: &[u32]) -> BasicBlock {
    BasicBlock::from_instructions(
        &words
            .iter()
            .map(|w| inst(*w).borrow().clone())
            .collect::<Vec<_>>(),
    )
}

fn write(ctx: &mut ArmContext, name: &str, value: u128) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u128 {
    let mut bytes = ctx
        .read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
        .to_bytes_le();
    bytes.resize(16, 0);
    u128::from_le_bytes(bytes.try_into().unwrap())
}

#[test]
fn deinterleave_transform_store_and_scalar_extraction_preserve_symbolic_data() {
    let mut ctx = context();
    let bytes: Vec<u8> = (0..64).collect();
    ctx.write_memory_area(0x1000, &bytes, false).unwrap();
    ctx.symbolize_memory(&mut MemoryAccess::new(0x1002, 1).unwrap(), "channel".into())
        .unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x1002, 1).unwrap(), true)
        .unwrap();
    let mut program = block(&[0x4cdf4160, 0x6e231c42, 0x3d800162, 0x0e073c42]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    let expected: Vec<u8> = (0..16).map(|n| n * 3 + 2).collect();
    assert_eq!(ctx.read_memory_area(0x1030, 16, false).unwrap(), expected);
    assert_eq!(value(&mut ctx, "x2"), 11);
    assert_eq!(value(&mut ctx, "x11"), 0x1030);
    assert!(program.instructions()[2].is_symbolized());
    assert!(program.instructions()[0].expressions()[2].is_tainted());
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("v2").unwrap())
    );
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_memory_tainted(&MemoryAccess::new(0x1030, 16).unwrap())
    );
}

#[test]
fn all_structure_arrangements_match_an_independent_byte_demultiplexer() {
    for (vas, lanes, bytes) in [
        (0x40000000, 16, 1),
        (0, 8, 1),
        (0x40000400, 8, 2),
        (0x400, 4, 2),
        (0x40000800, 4, 4),
        (0x800, 2, 4),
        (0x40000c00, 2, 8),
    ] {
        for (base, count, replicate) in [
            (0x0c404160, 3, false),
            (0x0d40e160, 3, true),
            (0x0c400160, 4, false),
            (0x0d60e160, 4, true),
        ] {
            let mut ctx = context();
            let input: Vec<u8> = (0..64).map(|i| (i * 31 + 7) as u8).collect();
            ctx.write_memory_area(0x1000, &input, false).unwrap();
            for channel in 0..count {
                write(&mut ctx, &format!("v{channel}"), u128::MAX);
            }
            ctx.processing(&inst(base | vas)).unwrap();
            for channel in 0..count {
                let mut expected = Vec::new();
                for lane in 0..lanes {
                    let start = (if replicate {
                        channel
                    } else {
                        lane * count + channel
                    }) * bytes;
                    expected.extend_from_slice(&input[start..start + bytes]);
                }
                assert_eq!(
                    ctx.read_register(&ctx.register(&format!("v{channel}")).unwrap(), false)
                        .unwrap(),
                    BigUint::from_bytes_le(&expected)
                );
            }
        }
    }
}

#[test]
fn replicate_reads_each_lane_before_publishing_and_retains_each_load_effect() {
    let mut ctx = context();
    let reads = Rc::new(RefCell::new(Vec::new()));
    let observed = reads.clone();
    ctx.on_memory_read(CallbackId(1), move |_, memory| {
        observed.borrow_mut().push(memory.address());
        Ok(())
    });
    let instruction = inst(0x4d40e160);
    ctx.processing(&instruction).unwrap();
    assert_eq!(*reads.borrow(), [0x1000, 0x1001, 0x1002].repeat(16));
    assert_eq!(instruction.borrow().loads().len(), 48);
    assert_eq!(instruction.borrow().reads().len(), 0);
}

#[test]
fn structure_read_failure_keeps_completed_loads_without_vector_publication() {
    let mut ctx = context();
    write(&mut ctx, "v0", 19);
    let calls = Cell::new(0);
    ctx.on_memory_read(CallbackId(1), move |_, _| {
        calls.set(calls.get() + 1);
        if calls.get() == 4 {
            Err("fourth read".into())
        } else {
            Ok(())
        }
    });
    let instruction = inst(0x4c404160);
    assert_eq!(ctx.processing(&instruction).unwrap_err(), "fourth read");
    assert_eq!(instruction.borrow().loads().len(), 3);
    assert!(instruction.borrow().expressions().is_empty());
    assert_eq!(value(&mut ctx, "v0"), 19);
}

#[test]
fn structure_publication_failure_retains_prior_destination_and_all_memory_reads() {
    let mut ctx = context();
    ctx.write_memory_area(0x1000, &[7; 48], false).unwrap();
    write(&mut ctx, "v1", 19);
    ctx.on_register_write(CallbackId(1), |_, register, _| {
        if register.get_name() == "q1" {
            Err("second vector".into())
        } else {
            Ok(())
        }
    });
    let instruction = inst(0x4cdf4160);
    assert_eq!(ctx.processing(&instruction).unwrap_err(), "second vector");
    assert_eq!(value(&mut ctx, "v0"), u128::from_le_bytes([7; 16]));
    assert_eq!(value(&mut ctx, "v1"), 19);
    assert_eq!(value(&mut ctx, "v2"), 0);
    assert_eq!(value(&mut ctx, "x11"), 0x1000);
    assert_eq!(instruction.borrow().loads().len(), 48);
}

#[test]
fn structure_writeback_reads_live_base_after_vector_publication_callbacks() {
    let mut ctx = context();
    ctx.on_register_write(CallbackId(1), |owner, register, _| {
        if register.get_name() == "q0" {
            owner.write_register(&owner.register("x11")?, &0x2000u32.into(), false)?;
        }
        Ok(())
    });
    ctx.processing(&inst(0x4cdf4160)).unwrap();
    assert_eq!(value(&mut ctx, "x11"), 0x2030);
}

#[test]
fn vector_add_wraps_each_lane_and_clears_the_unused_upper_half() {
    let mut ctx = context();
    write(&mut ctx, "v1", 255);
    write(&mut ctx, "v3", 1);
    ctx.processing(&inst(0x0e238422)).unwrap();
    assert_eq!(value(&mut ctx, "v2"), 0);
    write(&mut ctx, "v1", 1u128 << 100);
    ctx.processing(&inst(0x0e238422)).unwrap();
    assert_eq!(value(&mut ctx, "v2"), 1);
}

#[test]
fn vector_arithmetic_keeps_carries_borrows_and_products_inside_each_lane() {
    for (base, operation, max_size) in [
        (0x0e238422, 0, 3),
        (0x2e238422, 1, 3),
        (0x2e20b822, 2, 3),
        (0x0e239c22, 3, 2),
    ] {
        for size in 0..=max_size {
            let bits = 8u32 << size;
            let mask = (1u128 << bits) - 1;
            for wide in [false, true] {
                if bits == 64 && !wide {
                    continue;
                }
                let lanes = if wide { 128 / bits } else { 64 / bits };
                let mut a = 0;
                let mut b = 0;
                let mut expected = 0;
                for lane in 0..lanes {
                    let x = if lane % 2 == 0 { mask } else { 0 };
                    let y = if lane % 2 == 0 { 2 } else { 1 };
                    a |= x << (lane * bits);
                    b |= y << (lane * bits);
                    let result = match operation {
                        0 => x.wrapping_add(y),
                        1 => x.wrapping_sub(y),
                        2 => 0u128.wrapping_sub(x),
                        _ => x.wrapping_mul(y),
                    };
                    expected |= (result & mask) << (lane * bits);
                }
                let mut ctx = context();
                write(&mut ctx, "v1", a);
                write(&mut ctx, "v3", b);
                write(&mut ctx, "v2", u128::MAX);
                let word = base | (size << 22) | if wide { 1 << 30 } else { 0 };
                let instruction = inst(word);
                assert_eq!(
                    ctx.processing(&instruction).unwrap(),
                    ExecutionFault::NoFault
                );
                assert_eq!(
                    value(&mut ctx, "v2"),
                    expected,
                    "{}",
                    instruction.borrow().disassembly()
                );
            }
        }
    }
}

#[test]
fn structure_loads_propagate_and_clear_register_taint_for_every_channel() {
    for (word, count) in [
        (0x4c404160, 3),
        (0x4d40e160, 3),
        (0x4c400160, 4),
        (0x4d60e160, 4),
    ] {
        let mut ctx = context();
        ctx.set_memory_taint(&MemoryAccess::new(0x1000, 1).unwrap(), true)
            .unwrap();
        for channel in 1..count {
            let register = ctx.register(&format!("v{channel}")).unwrap();
            ctx.set_register_taint(&register, true).unwrap();
        }
        let instruction = inst(word);
        ctx.processing(&instruction).unwrap();
        for channel in 0..count {
            let register = ctx.register(&format!("v{channel}")).unwrap();
            assert_eq!(
                ctx.taint_engine().unwrap().is_register_tainted(&register),
                channel == 0
            );
            assert_eq!(
                instruction.borrow().expressions()[channel].is_tainted(),
                channel == 0
            );
        }
        write(&mut ctx, "x11", 0x2000);
        ctx.processing(&inst(0x3d800160)).unwrap();
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_memory_tainted(&MemoryAccess::new(0x2000, 16).unwrap())
        );
        write(&mut ctx, "x11", 0x3000);
        ctx.processing(&inst(word)).unwrap();
        assert!(
            !ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register("v0").unwrap())
        );
    }
}

#[test]
fn eight_byte_logical_forms_clear_the_upper_half() {
    for (word, expected) in [
        (0x0e231c22, 0),
        (0x0ea31c22, 0),
        (0x0e631c22, 0),
        (0x0ee31c22, u64::MAX as u128),
    ] {
        let mut ctx = context();
        write(&mut ctx, "v1", 1u128 << 100);
        write(&mut ctx, "v3", 0);
        ctx.processing(&inst(word)).unwrap();
        assert_eq!(value(&mut ctx, "v2"), expected);
    }
}

#[test]
fn umov_reads_symbolic_lane_without_linking_a_register_effect() {
    let mut ctx = context();
    write(&mut ctx, "v1", 0xab << 120);
    ctx.symbolize_register(&ctx.register("v1").unwrap(), "lanes".into())
        .unwrap();
    let instruction = inst(0x0e1f3c22);
    ctx.processing(&instruction).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 0xab);
    assert_eq!(instruction.borrow().reads().len(), 0);
    assert!(instruction.borrow().is_symbolized());
    assert_eq!(instruction.borrow().expressions()[0].comment(), "");
}

#[test]
fn narrowing_keeps_low_halves_and_clears_the_upper_parent() {
    let mut ctx = context();
    let bytes: [u8; 16] = std::array::from_fn(|i| (i * 13 + 1) as u8);
    write(&mut ctx, "v1", u128::from_le_bytes(bytes));
    write(&mut ctx, "v2", u128::MAX);
    ctx.processing(&inst(0x0e212822)).unwrap();
    let expected: Vec<u8> = bytes.into_iter().step_by(2).collect();
    assert_eq!(
        ctx.read_register(&ctx.register("v2").unwrap(), false)
            .unwrap(),
        BigUint::from_bytes_le(&expected)
    );
}

#[test]
fn widening_multiply_extends_each_signed_or_unsigned_lane() {
    for (word, bits, signed) in [
        (0x0e23c022, 8, true),
        (0x0e63c022, 16, true),
        (0x0ea3c022, 32, true),
        (0x2e23c022, 8, false),
        (0x2e63c022, 16, false),
        (0x2ea3c022, 32, false),
    ] {
        let mut ctx = context();
        write(&mut ctx, "v1", u128::MAX);
        write(&mut ctx, "v3", 3);
        ctx.processing(&inst(word)).unwrap();
        let expected = if signed {
            (1u128 << (bits * 2)) - 3
        } else {
            ((1u128 << bits) - 1) * 3
        };
        assert_eq!(value(&mut ctx, "v2"), expected);
    }
}

#[test]
fn indexed_multiply_broadcasts_the_selected_source_lane() {
    for (word, source_shift, expected) in [
        (0x4fa38022, 32, 0x20u128 << 32 | 0x10),
        (0x0f73a022, 48, 0x20u128 << 64 | 0x10),
        (0x2fa3a022, 32, 0x20u128 << 64 | 0x10),
    ] {
        let mut ctx = context();
        write(&mut ctx, "v1", 2u128 << 32 | 1);
        write(&mut ctx, "v3", 0x10u128 << source_shift);
        let instruction = inst(word);
        assert_eq!(
            ctx.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        assert_eq!(value(&mut ctx, "v2"), expected);
        assert_eq!(instruction.borrow().reads().len(), 2);
    }
}

#[test]
fn invalid_prepared_narrowing_returns_native_fault_without_pc_publication() {
    let mut ctx = context();
    write(&mut ctx, "pc", 0x1234);
    let instruction = inst(0x0e212822);
    ctx.disassemble(&mut instruction.borrow_mut()).unwrap();
    let mut register = instruction.borrow().operands()[1].register().clone();
    register.properties_mut().set_vas_type(0).unwrap();
    instruction.borrow_mut().operands_mut()[1] = OperandWrapper::from_register(&register);
    assert_eq!(
        ctx.build_semantics(&instruction).unwrap(),
        ExecutionFault::UndefinedInstruction
    );
    assert_eq!(value(&mut ctx, "pc"), 0x1234);
    assert!(instruction.borrow().expressions().is_empty());
}

#[test]
fn native_invalid_structure_lane_and_movi_forms_keep_their_errors() {
    for (word, message) in [
        (0x0d402160, "ld3_s(): Invalid VAS encoding."),
        (0x2f05e542, "movi_s(): Invalid VAS encoding."),
        (0x4e201822, "rev16_s(): Invalid operand size."),
    ] {
        let mut ctx = context();
        assert!(ctx.processing(&inst(word)).unwrap_err().contains(message));
    }
}

#[test]
fn scoped_prepared_blocks_run_constant_vector_roundtrip() {
    let mut ctx = context();
    ctx.on_register_read(CallbackId(1), |owner, _| {
        let mut program = block(&[0x4f04e422, 0x3d800162, 0x3dc00161, 0x0e043c22]);
        owner.disassemble_block(&mut program, 0x4000)?;
        assert_eq!(
            owner.build_semantics_block(&mut program)?,
            ExecutionFault::NoFault
        );
        assert_eq!(owner.read_memory_area(0x1000, 16, false)?, [0x81; 16]);
        Ok(())
    });
    ctx.read_register(&ctx.register("x20").unwrap(), true)
        .unwrap();
    assert_eq!(value(&mut ctx, "x2"), 0x81818181);
}

#[test]
fn fmov_immediate_preserves_ieee_bits_and_existing_parent_rules() {
    let mut ctx = context();
    write(&mut ctx, "v2", u128::MAX);
    ctx.processing(&inst(0x1e6f1002)).unwrap();
    assert_eq!(value(&mut ctx, "v2"), u128::from(1.5f64.to_bits()));
}
