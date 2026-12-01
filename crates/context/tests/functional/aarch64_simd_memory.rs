//! Structure-transfer workloads checked against byte layouts and symbolic reevaluation.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use num_bigint::BigUint;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context() -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    write(&mut context, "x11", 0x1000);
    context
}

fn inst(word: u32) -> InstructionHandle {
    Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ))
}

fn write(context: &mut ArmContext, name: &str, value: u128) {
    context
        .write_register(&context.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn value(context: &mut ArmContext, name: &str) -> BigUint {
    context
        .read_register(&context.register(name).unwrap(), false)
        .unwrap()
}

fn execute(context: &mut ArmContext, word: u32) -> InstructionHandle {
    let instruction = inst(word);
    assert_eq!(
        context
            .processing(&instruction)
            .unwrap_or_else(|error| panic!("{word:08x}: {error}")),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
    instruction
}

#[test]
fn ld1_and_st1_cover_every_register_count_and_arrangement() {
    let input: Vec<u8> = (0..64).map(|i| (i * 37 + 11) as u8).collect();
    for (count, opcode) in [(1, 0x7000), (2, 0xa000), (3, 0x6000), (4, 0x2000)] {
        for size in 0..4 {
            for wide in [false, true] {
                let mut context = context();
                context.write_memory_area(0x1000, &input, false).unwrap();
                let bytes = if wide { 16 } else { 8 };
                for register in 0..count {
                    write(&mut context, &format!("v{register}"), u128::MAX);
                }
                let word = 0x0c400160 | opcode | size << 10 | if wide { 1 << 30 } else { 0 };
                execute(&mut context, word);
                for register in 0..count {
                    assert_eq!(
                        value(&mut context, &format!("v{register}")),
                        BigUint::from_bytes_le(&input[register * bytes..(register + 1) * bytes])
                    );
                }
                write(&mut context, "x11", 0x2000);
                execute(&mut context, word & !(1 << 22));
                assert_eq!(
                    context
                        .read_memory_area(0x2000, count * bytes, false)
                        .unwrap(),
                    input[..count * bytes]
                );
            }
        }
    }
}

#[test]
fn interleaved_structure_stores_match_independent_byte_order() {
    for (count, base) in [(2, 0x0c008160), (3, 0x0c004160), (4, 0x0c000160)] {
        for size in 0..4 {
            for wide in [false, true] {
                if size == 3 && !wide {
                    continue;
                }
                let bytes = 1 << size;
                let lanes = if wide { 16 / bytes } else { 8 / bytes };
                let mut context = context();
                let vectors: Vec<[u8; 16]> = (0..count)
                    .map(|channel| std::array::from_fn(|i| (channel * 41 + i * 3 + 7) as u8))
                    .collect();
                for (register, bytes) in vectors.iter().enumerate() {
                    write(
                        &mut context,
                        &format!("v{register}"),
                        u128::from_le_bytes(*bytes),
                    );
                }
                let mut expected = Vec::new();
                for lane in 0..lanes {
                    for vector in &vectors {
                        expected.extend_from_slice(&vector[lane * bytes..(lane + 1) * bytes]);
                    }
                }
                let word = base | (size as u32) << 10 | if wide { 1 << 30 } else { 0 };
                execute(&mut context, word);
                assert_eq!(
                    context
                        .read_memory_area(0x1000, expected.len(), false)
                        .unwrap(),
                    expected
                );
                if count == 2 {
                    execute(&mut context, word | 1 << 22);
                    for (register, vector) in vectors.iter().enumerate() {
                        assert_eq!(
                            value(&mut context, &format!("v{register}")),
                            BigUint::from_bytes_le(&vector[..lanes * bytes])
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn replicate_loads_read_each_element_once_and_clear_upper_vector_bits() {
    for (word, registers, bytes, lanes) in [
        (0x4ddfc160, 1, 1, 16),
        (0x4dffc960, 2, 4, 4),
        (0x0d60c160, 2, 1, 8),
    ] {
        let mut context = context();
        let input: Vec<u8> = (1..=16).collect();
        context.write_memory_area(0x1000, &input, false).unwrap();
        let reads = Rc::new(Cell::new(0));
        let observed = reads.clone();
        context.on_memory_read(CallbackId(1), move |_, _| {
            observed.set(observed.get() + 1);
            Ok(())
        });
        for index in 0..registers {
            write(&mut context, &format!("v{index}"), u128::MAX);
        }
        execute(&mut context, word);
        assert_eq!(reads.get(), registers);
        for register in 0..registers {
            let element = &input[register * bytes..(register + 1) * bytes];
            assert_eq!(
                value(&mut context, &format!("v{register}")),
                BigUint::from_bytes_le(&element.repeat(lanes))
            );
        }
    }
}

#[test]
fn single_lane_loads_and_stores_preserve_other_elements_and_use_post_index() {
    for (load, store, count, bytes, lane) in [
        (0x4ddf1d60, 0x4d9f1d60, 1, 1, 15),
        (0x4dec5960, 0x4dac5960, 2, 2, 7),
        (0x4ddfb160, 0x4d9fb160, 3, 4, 3),
        (0x4d60a560, 0x4d20a560, 4, 8, 1),
    ] {
        let mut context = context();
        write(&mut context, "x12", 0x20);
        let input: Vec<u8> = (0..32).map(|i| (i * 13 + 5) as u8).collect();
        context.write_memory_area(0x1000, &input, false).unwrap();
        for channel in 0..count {
            write(&mut context, &format!("v{channel}"), u128::MAX);
        }
        execute(&mut context, load);
        for channel in 0..count {
            let mut expected = [255; 16];
            expected[lane * bytes..(lane + 1) * bytes]
                .copy_from_slice(&input[channel * bytes..(channel + 1) * bytes]);
            assert_eq!(
                value(&mut context, &format!("v{channel}")),
                BigUint::from_bytes_le(&expected)
            );
        }
        let stride = match count {
            1 => 1,
            2 => 0x20,
            3 => 12,
            _ => 0,
        };
        assert_eq!(
            value(&mut context, "x11"),
            BigUint::from(0x1000u32 + stride)
        );
        write(&mut context, "x11", 0x2000);
        execute(&mut context, store);
        assert_eq!(
            context
                .read_memory_area(0x2000, count * bytes, false)
                .unwrap(),
            input[..count * bytes]
        );
    }
}

#[test]
fn symbolic_deinterleave_and_interleave_preserve_variable_dependencies_and_taint() {
    let mut context = context();
    context.write_memory_area(0x1000, &[3; 32], false).unwrap();
    let input = context
        .symbolize_memory(&mut MemoryAccess::new(0x1001, 1).unwrap(), "channel".into())
        .unwrap();
    context
        .set_memory_taint(&MemoryAccess::new(0x1001, 1).unwrap(), true)
        .unwrap();
    let load = execute(&mut context, 0x4c408160);
    assert!(load.borrow().is_symbolized());
    assert!(
        !context
            .taint_engine()
            .unwrap()
            .is_register_tainted(&context.register("v0").unwrap())
    );
    assert!(
        context
            .taint_engine()
            .unwrap()
            .is_register_tainted(&context.register("v1").unwrap())
    );
    write(&mut context, "x11", 0x2000);
    execute(&mut context, 0x4c008160);
    let result = context
        .memory_ast(&mut MemoryAccess::new(0x2001, 1).unwrap())
        .unwrap();
    assert!(result.is_symbolized());
    context
        .set_concrete_variable_value(&input, 0xabu32.into())
        .unwrap();
    assert_eq!(result.evaluate(), BigUint::from(0xabu32));
    assert!(
        context
            .taint_engine()
            .unwrap()
            .is_memory_tainted(&MemoryAccess::new(0x2001, 1).unwrap())
    );
    assert!(
        !context
            .taint_engine()
            .unwrap()
            .is_memory_tainted(&MemoryAccess::new(0x2000, 1).unwrap())
    );
}

#[test]
fn structure_load_wraps_register_lists_and_uses_register_post_index() {
    let mut context = context();
    let input: Vec<u8> = (0..64).collect();
    context.write_memory_area(0x1000, &input, false).unwrap();
    execute(&mut context, 0x4c402d7e);
    for (index, register) in ["v30", "v31", "v0", "v1"].iter().enumerate() {
        assert_eq!(
            value(&mut context, register),
            BigUint::from_bytes_le(&input[index * 16..(index + 1) * 16])
        );
    }
    write(&mut context, "x12", 7);
    execute(&mut context, 0x4ccc6960);
    assert_eq!(value(&mut context, "x11"), BigUint::from(0x1007u32));
}

#[test]
fn a_failed_structure_store_retains_completed_elements_without_writeback() {
    let mut context = context();
    write(&mut context, "v0", u128::MAX);
    let writes = Cell::new(0);
    context.on_memory_write(CallbackId(1), move |_, _, _| {
        writes.set(writes.get() + 1);
        if writes.get() == 4 {
            Err("fourth store".into())
        } else {
            Ok(())
        }
    });
    let instruction = inst(0x4c9f7160);
    assert_eq!(
        context.processing(&instruction).unwrap_err(),
        "fourth store"
    );
    assert_eq!(
        context.read_memory_area(0x1000, 4, false).unwrap(),
        [255, 255, 255, 0]
    );
    assert_eq!(value(&mut context, "x11"), BigUint::from(0x1000u32));
}
