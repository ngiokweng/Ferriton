//! Arm SIMD shift regression tests.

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

fn execute(context: &mut ArmContext, word: u32) -> Rc<RefCell<Instruction>> {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        context.processing(&instruction).unwrap(),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
    instruction
}

fn value(context: &mut ArmContext) -> BigUint {
    context
        .read_register(&context.register("q0").unwrap(), false)
        .unwrap()
}

fn mask(bits: u32) -> u128 {
    (1u128 << bits) - 1
}
fn signed(value: u128, bits: u32) -> i128 {
    ((value << (128 - bits)) as i128) >> (128 - bits)
}
fn right(value: u128, bits: u32, count: u32, sign: bool, rounding: bool) -> u128 {
    if count > bits {
        return if sign && !rounding && signed(value, bits) < 0 {
            mask(bits)
        } else {
            0
        };
    }
    let bias = if rounding { 1i128 << (count - 1) } else { 0 };
    let number = if sign {
        signed(value, bits)
    } else {
        value as i128
    };
    ((number + bias) >> count) as u128 & mask(bits)
}

#[test]
fn immediate_shifts_round_at_full_width_accumulate_insert_and_clear_scalar_upper_bits() {
    for (word, bits, lanes, count, sign, rounding, mode) in [
        (0x4f0b5420, 8, 16, 3, false, false, 0),
        (0x5f7f5420, 64, 1, 63, false, false, 0),
        (0x0f080420, 8, 8, 8, true, false, 1),
        (0x2f150420, 16, 4, 11, false, false, 1),
        (0x4f202420, 32, 4, 32, true, true, 1),
        (0x6f402420, 64, 2, 64, false, true, 1),
        (0x4f0d1420, 8, 16, 3, true, false, 2),
        (0x6f191420, 16, 8, 7, false, false, 2),
        (0x0f213420, 32, 2, 31, true, true, 2),
        (0x6f403420, 64, 2, 64, false, true, 2),
        (0x6f0d5420, 8, 16, 5, false, false, 3),
        (0x6f134420, 16, 8, 13, false, false, 4),
    ] {
        for input in [
            0u128,
            u128::MAX,
            0x80000000000000017fffffffffffffff,
            0x01020304050607080910111213141516,
        ] {
            let previous = 0x81828384858687888990919293949596u128;
            let mut expected = 0;
            for lane in 0..lanes {
                let x = input >> (lane * bits) & mask(bits);
                let old = previous >> (lane * bits) & mask(bits);
                let result = match mode {
                    0 => x << count,
                    1 => right(x, bits, count, sign, rounding),
                    2 => old.wrapping_add(right(x, bits, count, sign, rounding)),
                    3 => (x << count) | (old & mask(count)),
                    _ => (x >> count) | (old & (mask(bits) ^ mask(bits - count))),
                };
                expected |= (result & mask(bits)) << (lane * bits);
            }
            let mut context = context();
            write(&mut context, "q0", previous);
            write(&mut context, "q1", input);
            let instruction = execute(&mut context, word);
            assert_eq!(
                value(&mut context),
                expected.into(),
                "{}",
                instruction.borrow().disassembly()
            );
        }
    }
}

#[test]
fn register_shift_counts_use_only_signed_low_byte_and_handle_oversized_counts() {
    for bits in [8u32, 16, 32, 64] {
        for sign in [false, true] {
            for rounding in [false, true] {
                let size = bits.trailing_zeros() - 3;
                let base = if rounding { 0x4e225420 } else { 0x4e224420 };
                let word = base | (size << 22) | if sign { 0 } else { 1 << 29 };
                for count in [
                    -128i8, -127, -65, -64, -33, -32, -17, -16, -9, -8, -7, -1, 0, 1, 7, 8, 16, 32,
                    63, 64, 65, 127,
                ] {
                    let mut input = 0;
                    let mut counts = 0;
                    let mut expected = 0;
                    for lane in 0..128 / bits {
                        let x = match lane % 4 {
                            0 => mask(bits),
                            1 => 1u128 << (bits - 1),
                            2 => 1,
                            _ => mask(bits) >> 1,
                        };
                        input |= x << (lane * bits);
                        let raw = (mask(bits) & !255) | count as u8 as u128;
                        counts |= raw << (lane * bits);
                        let shifted = if count < 0 {
                            right(x, bits, -(count as i16) as u32, sign, rounding)
                        } else if count as u32 >= bits {
                            0
                        } else {
                            x << count as u32 & mask(bits)
                        };
                        expected |= shifted << (lane * bits);
                    }
                    let mut context = context();
                    write(&mut context, "q1", input);
                    write(&mut context, "q2", counts);
                    let instruction = execute(&mut context, word);
                    assert_eq!(
                        value(&mut context),
                        expected.into(),
                        "{} count={count}",
                        instruction.borrow().disassembly()
                    );
                }
            }
        }
    }
}

#[test]
fn narrowing_rounds_before_truncation_and_second_forms_preserve_low_half() {
    for (word, bits, amount, rounding, upper) in [
        (0x0f088420, 8, 8, false, false),
        (0x4f0d8420, 8, 3, false, true),
        (0x0f108c20, 16, 16, true, false),
        (0x4f198c20, 16, 7, true, true),
    ] {
        for input in [0u128, u128::MAX, 0x01020304050607080910111213141516] {
            let previous = 0x81828384858687888990919293949596u128;
            let mut result = 0;
            for lane in 0..64 / bits {
                let x = (input >> (lane * bits * 2)) & mask(bits * 2);
                let shifted = right(x, bits * 2, amount, false, rounding) & mask(bits);
                result |= shifted << (lane * bits);
            }
            let expected = if upper {
                result << 64 | previous & u64::MAX as u128
            } else {
                result
            };
            let mut context = context();
            write(&mut context, "q0", previous);
            write(&mut context, "q1", input);
            execute(&mut context, word);
            assert_eq!(value(&mut context), expected.into());
        }
    }
}

#[test]
fn widening_selects_low_or_high_source_half_and_extends_before_shifting() {
    for (word, bits, amount, sign, upper) in [
        (0x0f0fa420, 8, 7, true, false),
        (0x4f19a420, 16, 9, true, true),
        (0x2f1fa420, 16, 15, false, false),
        (0x6f3fa420, 32, 31, false, true),
        (0x2e213820, 8, 8, false, false),
        (0x6e613820, 16, 16, false, true),
    ] {
        for input in [u128::MAX, 0x01020304050607080910111213141516] {
            let source = if upper {
                input >> 64
            } else {
                input & u64::MAX as u128
            };
            let mut expected = 0;
            for lane in 0..64 / bits {
                let x = (source >> (lane * bits)) & mask(bits);
                let extended = if sign { signed(x, bits) as u128 } else { x };
                expected |= (extended << amount & mask(bits * 2)) << (lane * bits * 2);
            }
            let mut context = context();
            write(&mut context, "q1", input);
            execute(&mut context, word);
            assert_eq!(value(&mut context), expected.into());
        }
    }
}

#[test]
fn symbolic_shift_counts_and_sources_reevaluate_and_taint_is_not_concretized() {
    let mut context = context();
    write(&mut context, "q1", u128::from_le_bytes([0x81; 16]));
    write(&mut context, "q2", u128::from_le_bytes([0xff; 16]));
    let input = context
        .symbolize_register(&context.register("q1").unwrap(), "input".into())
        .unwrap();
    let count = context
        .symbolize_register(&context.register("q2").unwrap(), "count".into())
        .unwrap();
    context
        .set_register_taint(&context.register("q2").unwrap(), true)
        .unwrap();
    let instruction = execute(&mut context, 0x4e225420);
    let result = context
        .register_ast(&context.register("q0").unwrap())
        .unwrap();
    assert!(result.is_symbolized());
    assert_eq!(result.evaluate(), u128::from_le_bytes([0xc1; 16]).into());
    assert!(instruction.borrow().expressions()[0].is_tainted());
    context
        .set_concrete_register_variable(&count, u128::from_le_bytes([2; 16]).into())
        .unwrap();
    assert_eq!(result.evaluate(), u128::from_le_bytes([4; 16]).into());
    context
        .set_concrete_register_variable(&input, u128::from_le_bytes([0x32; 16]).into())
        .unwrap();
    assert_eq!(result.evaluate(), u128::from_le_bytes([0xc8; 16]).into());
    context
        .set_concrete_register_variable(&count, u128::from_le_bytes([0x80; 16]).into())
        .unwrap();
    assert_eq!(result.evaluate(), 0u32.into());
}

fn qc(context: &mut ArmContext) -> bool {
    (context
        .read_register(&context.register("fpsr").unwrap(), false)
        .unwrap()
        & BigUint::from(1u32 << 27))
        != BigUint::from(0u32)
}

fn clamp(value: i128, bits: u32, sign: bool) -> (u128, bool) {
    let low = if sign { -(1i128 << (bits - 1)) } else { 0 };
    let high = (1i128 << (bits - u32::from(sign))) - 1;
    let bounded = value.clamp(low, high);
    (bounded as u128 & mask(bits), bounded != value)
}

#[test]
fn saturating_register_shifts_match_signed_and_unsigned_bounds_and_sticky_qc() {
    for bits in [8u32, 16, 32, 64] {
        for sign in [false, true] {
            for rounding in [false, true] {
                let size = bits.trailing_zeros() - 3;
                let base = if rounding { 0x4e225c20 } else { 0x4e224c20 };
                let word = base | size << 22 | if sign { 0 } else { 1 << 29 };
                for count in [
                    -128i8, -65, -64, -33, -32, -17, -16, -9, -8, -1, 0, 1, 7, 8, 16, 32, 64, 127,
                ] {
                    let mut input = 0;
                    let mut counts = 0;
                    let mut expected = 0;
                    let mut saturated = false;
                    for lane in 0..128 / bits {
                        let x = match lane % 4 {
                            0 => mask(bits),
                            1 => 1u128 << (bits - 1),
                            2 => 0,
                            _ => mask(bits) >> 1,
                        };
                        input |= x << (lane * bits);
                        counts |= ((mask(bits) & !255) | count as u8 as u128) << (lane * bits);
                        let number = if sign { signed(x, bits) } else { x as i128 };
                        let result = if count < 0 {
                            (
                                right(x, bits, -(count as i16) as u32, sign, rounding),
                                false,
                            )
                        } else if count as u32 >= bits && x != 0 {
                            if sign && number < 0 {
                                (1u128 << (bits - 1), true)
                            } else {
                                (mask(bits - u32::from(sign)), true)
                            }
                        } else {
                            clamp(number << count as u32, bits, sign)
                        };
                        expected |= result.0 << (lane * bits);
                        saturated |= result.1;
                    }
                    let mut context = context();
                    write(&mut context, "q1", input);
                    write(&mut context, "q2", counts);
                    write(&mut context, "fpsr", 0x81);
                    let instruction = execute(&mut context, word);
                    assert_eq!(
                        value(&mut context),
                        expected.into(),
                        "{} count={count}",
                        instruction.borrow().disassembly()
                    );
                    assert_eq!(
                        qc(&mut context),
                        saturated,
                        "{} count={count}",
                        instruction.borrow().disassembly()
                    );
                    assert_eq!(
                        context
                            .read_register(&context.register("fpsr").unwrap(), false)
                            .unwrap()
                            & BigUint::from(0x81u32),
                        BigUint::from(0x81u32)
                    );
                    write(&mut context, "q1", 0);
                    execute(&mut context, word);
                    assert_eq!(qc(&mut context), saturated);
                }
            }
        }
    }
}

#[test]
fn saturating_immediate_shifts_and_signed_to_unsigned_conversion_set_qc() {
    for (word, input_signed, output_signed) in [
        (0x4f0d7420, true, true),
        (0x6f0d7420, false, false),
        (0x6f0d6420, true, false),
    ] {
        for byte in [0u8, 1, 3, 4, 7, 8, 0x7f, 0x80, 0xff] {
            let mut context = context();
            write(&mut context, "q1", u128::from_le_bytes([byte; 16]));
            let number = if input_signed {
                byte as i8 as i128
            } else {
                byte as i128
            };
            let (expected, saturated) = clamp(number << 5, 8, output_signed);
            execute(&mut context, word);
            assert_eq!(
                value(&mut context),
                u128::from_le_bytes([expected as u8; 16]).into()
            );
            assert_eq!(qc(&mut context), saturated);
        }
    }
}

#[test]
fn saturating_narrowing_covers_signed_unsigned_rounding_second_forms_and_scalar() {
    for (base, input_signed, output_signed, rounded) in [
        (0x0f0b9420, true, true, false),
        (0x2f0b9420, false, false, false),
        (0x2f0b8420, true, false, false),
        (0x0f0b9c20, true, true, true),
        (0x2f0b9c20, false, false, true),
        (0x2f0b8c20, true, false, true),
    ] {
        for upper in [false, true] {
            for sample in [
                0u16, 15, 31, 32, 0x0fff, 0x1000, 0x1fff, 0x2000, 0x7fff, 0x8000, 0xffef, 0xffff,
            ] {
                let mut context = context();
                let input = u128::from_le_bytes(sample.to_le_bytes().repeat(8).try_into().unwrap());
                let old = 0x112233445566778899aabbccddeeff00u128;
                write(&mut context, "q0", old);
                write(&mut context, "q1", input);
                let number = if input_signed {
                    sample as i16 as i128
                } else {
                    sample as i128
                };
                let shifted = (number + if rounded { 16 } else { 0 }) >> 5;
                let (expected, saturated) = clamp(shifted, 8, output_signed);
                let low = u64::from_le_bytes([expected as u8; 8]) as u128;
                let expected = if upper {
                    low << 64 | old & u64::MAX as u128
                } else {
                    low
                };
                execute(&mut context, base | if upper { 1 << 30 } else { 0 });
                assert_eq!(value(&mut context), expected.into());
                assert_eq!(qc(&mut context), saturated);
            }
        }
    }
    let mut context = context();
    write(&mut context, "q0", u128::MAX);
    write(&mut context, "q1", 0x8000);
    execute(&mut context, 0x5f089420);
    assert_eq!(value(&mut context), 128u32.into());
    assert!(!qc(&mut context));
}

#[test]
fn symbolic_saturating_shift_retains_overflow_predicate_in_fpsr() {
    let mut context = context();
    write(&mut context, "q1", 1);
    write(&mut context, "q2", 2);
    let input = context
        .symbolize_register(&context.register("q1").unwrap(), "input".into())
        .unwrap();
    let count = context
        .symbolize_register(&context.register("q2").unwrap(), "count".into())
        .unwrap();
    context
        .set_register_taint(&context.register("q2").unwrap(), true)
        .unwrap();
    execute(&mut context, 0x4e224c20);
    let result = context
        .register_ast(&context.register("q0").unwrap())
        .unwrap();
    let status = context
        .register_ast(&context.register("fpsr").unwrap())
        .unwrap();
    assert_eq!(result.evaluate(), 4u32.into());
    assert_eq!(status.evaluate(), 0u32.into());
    context
        .set_concrete_register_variable(&count, 7u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 127u32.into());
    assert_eq!(status.evaluate(), (1u32 << 27).into());
    context
        .set_concrete_register_variable(&input, 255u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 128u32.into());
    assert_eq!(status.evaluate(), 0u32.into());
    assert!(
        context
            .taint_engine()
            .unwrap()
            .is_register_tainted(&context.register("fpsr").unwrap())
    );
}

#[test]
fn malformed_prepared_shift_register_widths_and_ranges_return_errors_without_effects() {
    for forged in ["x0", "d0"] {
        let mut context = context();
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &0x4f0b5420u32.to_le_bytes()).unwrap(),
        ));
        context.disassemble(&mut instruction.borrow_mut()).unwrap();
        let mut register = context.register(forged).unwrap();
        register.properties_mut().set_vas_type(1).unwrap();
        instruction.borrow_mut().operands_mut()[0] = OperandWrapper::from_register(&register);
        write(&mut context, "pc", 0x1000);
        assert!(context.build_semantics(&instruction).is_err());
        assert!(instruction.borrow().expressions().is_empty());
        assert_eq!(
            context
                .read_register(&context.register("pc").unwrap(), false)
                .unwrap(),
            0x1000u32.into()
        );
    }
    for (word, invalid) in [(0x6f134420u32, 17), (0x6f0d5420, 128), (0x0f108c20, 0)] {
        let mut context = context();
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
        ));
        context.disassemble(&mut instruction.borrow_mut()).unwrap();
        instruction.borrow_mut().operands_mut()[2] =
            OperandWrapper::from_immediate(&Immediate::new(invalid, 8).unwrap());
        assert!(context.build_semantics(&instruction).is_err());
        assert!(instruction.borrow().expressions().is_empty());
    }
}

#[test]
fn callbacks_cannot_replace_a_validated_shift_immediate_or_remove_its_snapshot() {
    for (word, replacement) in [(0x6f134420u32, 128), (0x6f0d5420, 128), (0x0f108c20, 0)] {
        let mut expected = context();
        write(&mut expected, "q0", 0x112233445566778899aabbccddeeff00);
        write(&mut expected, "q1", u128::MAX);
        execute(&mut expected, word);
        let expected = value(&mut expected);
        let mut context = context();
        write(&mut context, "q0", 0x112233445566778899aabbccddeeff00);
        write(&mut context, "q1", u128::MAX);
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
        ));
        let observed = instruction.clone();
        context.on_register_read(CallbackId(21), move |_, register| {
            if register.get_name() == "q1" {
                observed.borrow_mut().operands_mut()[2] =
                    OperandWrapper::from_immediate(&Immediate::new(replacement, 8)?);
            }
            if register.get_name() == "q0" {
                observed.borrow_mut().operands_mut().clear();
            }
            Ok(())
        });
        assert_eq!(
            context.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        assert_eq!(value(&mut context), expected);
    }
}
