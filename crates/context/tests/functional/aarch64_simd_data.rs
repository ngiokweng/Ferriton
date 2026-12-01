//! Arm Advanced SIMD data operations against independent byte and lane models.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{Instruction, OperandWrapper};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    context
}

fn write(context: &mut ArmContext, name: &str, value: u128) {
    context
        .write_register(&context.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn instruction(word: u32) -> Rc<RefCell<Instruction>> {
    Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ))
}

fn execute(context: &mut ArmContext, word: u32) -> Rc<RefCell<Instruction>> {
    let instruction = instruction(word);
    assert_eq!(
        context.processing(&instruction).unwrap(),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
    instruction
}

fn value(context: &mut ArmContext, name: &str) -> BigUint {
    context
        .read_register(&context.register(name).unwrap(), false)
        .unwrap()
}

#[test]
fn permutations_follow_element_order_for_both_vector_widths_and_aliasing() {
    // Opcodes assembled by LLVM's AArch64 assembler; sizes span B/H/S/D elements.
    for (word, operation, width, bytes, part) in [
        (0x4e822820, 0, 16, 4, 0),
        (0x0e026820, 0, 8, 1, 1),
        (0x4e421820, 1, 16, 2, 0),
        (0x0e825820, 1, 8, 4, 1),
        (0x4ec23820, 2, 16, 8, 0),
        (0x0e027820, 2, 8, 1, 1),
    ] {
        for alias in [false, true] {
            let a: [u8; 16] = std::array::from_fn(|i| (i * 13 + 3) as u8);
            let b: [u8; 16] = std::array::from_fn(|i| (i * 17 + 7) as u8);
            let lanes = width / bytes;
            let mut expected = Vec::new();
            for lane in 0..lanes {
                let (source, index) = match operation {
                    0 => (if lane % 2 == 0 { &a } else { &b }, lane / 2 * 2 + part),
                    1 => (
                        if lane < lanes / 2 { &a } else { &b },
                        lane % (lanes / 2) * 2 + part,
                    ),
                    _ => (
                        if lane % 2 == 0 { &a } else { &b },
                        lane / 2 + part * (lanes / 2),
                    ),
                };
                expected.extend_from_slice(&source[index * bytes..(index + 1) * bytes]);
            }
            let mut context = context();
            write(&mut context, "q0", u128::MAX);
            write(&mut context, "q1", u128::from_le_bytes(a));
            write(&mut context, "q2", u128::from_le_bytes(b));
            execute(&mut context, word | u32::from(alias));
            assert_eq!(
                value(&mut context, if alias { "q1" } else { "q0" }),
                BigUint::from_bytes_le(&expected)
            );
        }
    }
}

#[test]
fn ext_reads_the_concatenated_sources_with_byte_offsets_and_clears_upper_half() {
    for (word, width, offset) in [(0x6e026820, 16, 13), (0x2e022820, 8, 5)] {
        let a: [u8; 16] = std::array::from_fn(|i| i as u8);
        let b: [u8; 16] = std::array::from_fn(|i| i as u8 + 16);
        let mut input = a[..width].to_vec();
        input.extend_from_slice(&b[..width]);
        let mut context = context();
        write(&mut context, "q0", u128::MAX);
        write(&mut context, "q1", u128::from_le_bytes(a));
        write(&mut context, "q2", u128::from_le_bytes(b));
        execute(&mut context, word);
        assert_eq!(
            value(&mut context, "q0"),
            BigUint::from_bytes_le(&input[offset..offset + width])
        );
    }
}

#[test]
fn duplicate_and_signed_moves_observe_selected_lane_and_integer_width() {
    for (word, name, expected) in [
        (0x4e010c20, "q0", u128::from_le_bytes([0x83; 16])),
        (
            0x4e1a0420,
            "q0",
            u128::from_le_bytes([0x34, 0x80].repeat(8).try_into().unwrap()),
        ),
        (0x0e1f0420, "q0", u64::from_le_bytes([0x91; 8]) as u128),
        (0x4e1f2c20, "x0", (0x91u8 as i8 as i64) as u64 as u128),
        (0x0e1a2c20, "x0", (0x8034u16 as i16 as i32) as u32 as u128),
    ] {
        let mut context = context();
        write(&mut context, "q0", u128::MAX);
        write(&mut context, "q1", 0x91u128 << 120 | 0x8034u128 << 96);
        write(&mut context, "x1", 0xdeadbeef83);
        execute(&mut context, word);
        assert_eq!(value(&mut context, name), expected.into());
    }
}

#[test]
fn explicit_ins_kind_preserves_other_lanes_and_xtn2_preserves_low_half() {
    let mut context = context();
    let previous = 0x102030405060708090a0b0c0d0e0f000u128;
    write(&mut context, "q0", previous);
    write(&mut context, "x1", 0xabcd1234);
    let ins = instruction(0x4e161c20);
    context.disassemble(&mut ins.borrow_mut()).unwrap();
    // Capstone renders INS as its MOV alias; prepared INS uses the same lane operands.
    ins.borrow_mut().set_instruction_type(149);
    assert_eq!(
        context.build_semantics(&ins).unwrap(),
        ExecutionFault::NoFault
    );
    assert_eq!(
        value(&mut context, "q0"),
        ((previous & !(0xffffu128 << 80)) | 0x1234u128 << 80).into()
    );
    let source: [u8; 16] = std::array::from_fn(|i| (i * 13 + 2) as u8);
    write(&mut context, "q1", u128::from_le_bytes(source));
    execute(&mut context, 0x4e212820);
    let mut expected = previous.to_le_bytes()[..8].to_vec();
    expected.extend(source.into_iter().step_by(2));
    assert_eq!(value(&mut context, "q0"), BigUint::from_bytes_le(&expected));
}

#[test]
fn bit_select_variants_match_the_per_bit_selector_truth_table() {
    for (word, variant, width) in [
        (0x6ee21c20, 0, 128),
        (0x2ea21c20, 1, 64),
        (0x6e621c20, 2, 128),
    ] {
        let d = 0xa55aa55a0f0f0f0f55aa55aaf0f0f0f0u128;
        let a = 0x102030405060708090a0b0c0d0e0f001u128;
        let b = 0x55555555aaaaaaaa33333333ccccccccu128;
        let expected = match variant {
            0 => (d & b) | (a & !b),
            1 => (a & b) | (d & !b),
            _ => (a & d) | (b & !d),
        };
        let expected = if width == 64 {
            expected & u64::MAX as u128
        } else {
            expected
        };
        let mut context = context();
        for (name, value) in [("q0", d), ("q1", a), ("q2", b)] {
            write(&mut context, name, value);
        }
        execute(&mut context, word);
        assert_eq!(value(&mut context, "q0"), expected.into());
    }
}

#[test]
fn table_lookup_uses_every_register_and_zeroes_or_retains_out_of_range_indices() {
    for count in 1..=4 {
        for wide in [false, true] {
            for extending in [false, true] {
                let mut context = context();
                let old = [0x91u8; 16];
                write(&mut context, "q0", u128::from_le_bytes(old));
                let table: Vec<u8> = (0..count * 16).map(|i| (i * 3 + 7) as u8).collect();
                for register in 0..count {
                    write(
                        &mut context,
                        &format!("q{}", register + 1),
                        u128::from_le_bytes(
                            table[register * 16..register * 16 + 16].try_into().unwrap(),
                        ),
                    );
                }
                let indices = [
                    0, 15, 16, 31, 32, 47, 48, 63, 64, 255, 1, 14, 30, 46, 62, 128,
                ];
                write(&mut context, "q5", u128::from_le_bytes(indices));
                let lanes = if wide { 16 } else { 8 };
                let expected: Vec<u8> = indices[..lanes]
                    .iter()
                    .enumerate()
                    .map(|(lane, &index)| {
                        table.get(index as usize).copied().unwrap_or(if extending {
                            old[lane]
                        } else {
                            0
                        })
                    })
                    .collect();
                let word = 0x0e050020
                    | ((count as u32 - 1) << 13)
                    | if wide { 1 << 30 } else { 0 }
                    | if extending { 1 << 12 } else { 0 };
                execute(&mut context, word);
                assert_eq!(value(&mut context, "q0"), BigUint::from_bytes_le(&expected));
            }
        }
    }
}

#[test]
fn symbolic_lookup_indices_and_table_bytes_reevaluate_without_reexecution() {
    let mut context = context();
    write(&mut context, "q1", 0x1f1e1d1c1b1a19181716151413121110);
    write(&mut context, "q2", 0);
    let table = context
        .symbolize_register(&context.register("q1").unwrap(), "table".into())
        .unwrap();
    let indices = context
        .symbolize_register(&context.register("q2").unwrap(), "indices".into())
        .unwrap();
    execute(&mut context, 0x4e020020);
    let result = context
        .register_ast(&context.register("q0").unwrap())
        .unwrap();
    assert!(result.is_symbolized());
    assert_eq!(result.evaluate(), u128::from_le_bytes([0x10; 16]).into());
    context
        .set_concrete_register_variable(&indices, u128::from_le_bytes([15; 16]).into())
        .unwrap();
    assert_eq!(result.evaluate(), u128::from_le_bytes([0x1f; 16]).into());
    context
        .set_concrete_register_variable(&table, u128::MAX.into())
        .unwrap();
    assert_eq!(result.evaluate(), u128::MAX.into());
    context
        .set_concrete_register_variable(&indices, u128::from_le_bytes([16; 16]).into())
        .unwrap();
    assert_eq!(result.evaluate(), 0u32.into());
}

#[test]
fn whole_vector_outputs_assign_taint_while_partial_and_bit_select_outputs_union() {
    for (word, keeps_old, source_count) in [
        (0x4e010c20, false, 1),
        (0x4e822820, false, 2),
        (0x4e020020, false, 2),
        (0x4e031020, true, 3),
        (0x6ee21c20, true, 2),
        (0x4e212820, true, 1),
    ] {
        for tainted_source in 0..=source_count {
            let mut context = context();
            context
                .set_register_taint(&context.register("q0").unwrap(), true)
                .unwrap();
            for source in 1..=source_count {
                context
                    .set_register_taint(
                        &context.register(&format!("q{source}")).unwrap(),
                        source == tainted_source,
                    )
                    .unwrap();
            }
            if word == 0x4e010c20 {
                context
                    .set_register_taint(&context.register("x1").unwrap(), tainted_source == 1)
                    .unwrap();
            }
            let instruction = execute(&mut context, word);
            let expected = keeps_old || tainted_source != 0;
            assert_eq!(
                context
                    .taint_engine()
                    .unwrap()
                    .is_register_tainted(&context.register("q0").unwrap()),
                expected
            );
            assert_eq!(instruction.borrow().expressions()[0].is_tainted(), expected);
        }
    }
}

#[test]
fn malformed_prepared_vector_slices_are_rejected_before_execution() {
    for word in [0x6e026820u32, 0x4e212820, 0x4e822820] {
        let mut context = context();
        let instruction = instruction(word);
        context.disassemble(&mut instruction.borrow_mut()).unwrap();
        let mut destination = context.register("d0").unwrap();
        let vas = instruction.borrow().operands()[0]
            .register()
            .properties()
            .get_vas_type();
        destination.properties_mut().set_vas_type(vas).unwrap();
        instruction.borrow_mut().operands_mut()[0] = OperandWrapper::from_register(&destination);
        assert!(context.build_semantics(&instruction).is_err());
        assert!(instruction.borrow().expressions().is_empty());
    }
}

#[test]
fn ext_and_tables_snapshot_operands_before_callbacks_mutate_the_live_instruction() {
    for word in [0x6e026820u32, 0x4e020020] {
        let mut expected = context();
        write(&mut expected, "q1", 0x00112233445566778899aabbccddeeff);
        write(&mut expected, "q2", 0x00112233445566778899aabbccddeeff);
        execute(&mut expected, word);
        let expected = value(&mut expected, "q0");
        let mut context = context();
        write(&mut context, "q1", 0x00112233445566778899aabbccddeeff);
        write(&mut context, "q2", 0x00112233445566778899aabbccddeeff);
        let instruction = instruction(word);
        let observed = instruction.clone();
        context.on_register_read(CallbackId(22), move |_, register| {
            if register.get_name() == "q1" {
                if word == 0x6e026820 {
                    observed.borrow_mut().operands_mut()[3] =
                        OperandWrapper::from_immediate(&Immediate::new(u64::MAX, 8)?);
                } else {
                    observed.borrow_mut().operands_mut().clear();
                }
            }
            Ok(())
        });
        assert_eq!(
            context.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        assert_eq!(value(&mut context, "q0"), expected);
    }
}
