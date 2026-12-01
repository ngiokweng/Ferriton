//! Lane bit operations against independent integer models.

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

#[test]
fn byte_cls_clz_and_rbit_cover_every_byte_without_crossing_element_boundaries() {
    for sample in 0..=255u8 {
        let source: [u8; 16] = std::array::from_fn(|i| sample.wrapping_add(i as u8 * 13));
        for (word, count, operation) in
            [(0x4e204820, 16, 0), (0x6e204820, 16, 1), (0x2e605820, 8, 2)]
        {
            let expected: Vec<u8> = source[..count]
                .iter()
                .map(|&x| match operation {
                    0 => {
                        if x & 0x80 == 0 {
                            x.leading_zeros() as u8 - 1
                        } else {
                            (!x).leading_zeros() as u8 - 1
                        }
                    }
                    1 => x.leading_zeros() as u8,
                    _ => x.reverse_bits(),
                })
                .collect();
            let mut context = context();
            write(&mut context, "q0", u128::MAX);
            write(&mut context, "q1", u128::from_le_bytes(source));
            execute(&mut context, word);
            assert_eq!(value(&mut context), BigUint::from_bytes_le(&expected));
        }
    }
}

#[test]
fn lane_counts_support_halfwords_and_words_in_both_vector_widths() {
    for bits in [16u32, 32] {
        for wide in [false, true] {
            for signed in [false, true] {
                let lanes = if wide { 128 / bits } else { 64 / bits };
                let size = bits.trailing_zeros() - 3;
                let word = 0x0e204820
                    | size << 22
                    | if signed { 0 } else { 1 << 29 }
                    | if wide { 1 << 30 } else { 0 };
                for bit in 0..bits {
                    let lane_mask = (1u128 << bits) - 1;
                    let mut source = 0;
                    let mut expected = 0;
                    for lane in 0..lanes {
                        let x = if lane % 2 == 0 {
                            1u128 << bit
                        } else {
                            lane_mask ^ (1u128 << bit)
                        };
                        source |= x << (lane * bits);
                        let adjusted = if signed && x & (1u128 << (bits - 1)) != 0 {
                            lane_mask ^ x
                        } else {
                            x
                        };
                        let count = adjusted.leading_zeros() - (128 - bits) - u32::from(signed);
                        expected |= (count as u128) << (lane * bits);
                    }
                    let mut context = context();
                    write(&mut context, "q0", u128::MAX);
                    write(&mut context, "q1", source);
                    execute(&mut context, word);
                    assert_eq!(value(&mut context), expected.into());
                }
            }
        }
    }
}

#[test]
fn reversals_reorder_elements_inside_fixed_groups_and_clear_unused_high_half() {
    let source: [u8; 16] = std::array::from_fn(|i| (i * 13 + 9) as u8);
    for (word, width, element, group) in [
        (0x4e201820, 16, 1, 2),
        (0x6e200820, 16, 1, 4),
        (0x2e600820, 8, 2, 4),
        (0x0e200820, 8, 1, 8),
        (0x4e600820, 16, 2, 8),
        (0x0ea00820, 8, 4, 8),
    ] {
        let mut expected = Vec::new();
        for base in (0..width).step_by(group) {
            for part in (0..group / element).rev() {
                expected
                    .extend_from_slice(&source[base + part * element..base + (part + 1) * element]);
            }
        }
        let mut context = context();
        write(&mut context, "q0", u128::MAX);
        write(&mut context, "q1", u128::from_le_bytes(source));
        execute(&mut context, word);
        assert_eq!(value(&mut context), BigUint::from_bytes_le(&expected));
    }
}

#[test]
fn symbolic_lane_counts_reevaluate_and_untainted_inputs_clear_destination_taint() {
    let mut context = context();
    write(&mut context, "q1", 1u128 << 127);
    let input = context
        .symbolize_register(&context.register("q1").unwrap(), "bits".into())
        .unwrap();
    context
        .set_register_taint(&context.register("q0").unwrap(), true)
        .unwrap();
    execute(&mut context, 0x6ea04820);
    let result = context
        .register_ast(&context.register("q0").unwrap())
        .unwrap();
    assert!(result.is_symbolized());
    assert_eq!(
        result.evaluate(),
        ((32u128 << 64) | (32u128 << 32) | 32).into()
    );
    assert!(
        !context
            .taint_engine()
            .unwrap()
            .is_register_tainted(&context.register("q0").unwrap())
    );
    context
        .set_concrete_register_variable(&input, u128::MAX.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0u32.into());
    context
        .set_concrete_register_variable(&input, 0u32.into())
        .unwrap();
    assert_eq!(
        result.evaluate(),
        ((32u128 << 96) | (32u128 << 64) | (32u128 << 32) | 32).into()
    );
}

#[test]
fn malformed_source_widths_fail_and_callback_operand_removal_preserves_the_snapshot() {
    let mut context = context();
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0x6e204820u32.to_le_bytes()).unwrap(),
    ));
    context.disassemble(&mut instruction.borrow_mut()).unwrap();
    let mut source = context.register("d1").unwrap();
    source.properties_mut().set_vas_type(1).unwrap();
    instruction.borrow_mut().operands_mut()[1] = OperandWrapper::from_register(&source);
    assert!(context.build_semantics(&instruction).is_err());
    assert!(instruction.borrow().expressions().is_empty());
    write(&mut context, "q1", 0);
    let observed = instruction.clone();
    context.on_register_read(CallbackId(23), move |_, register| {
        if register.get_name() == "q1" {
            observed.borrow_mut().operands_mut().clear();
        }
        Ok(())
    });
    assert_eq!(
        context.processing(&instruction).unwrap(),
        ExecutionFault::NoFault
    );
    assert_eq!(value(&mut context), u128::from_le_bytes([8; 16]).into());
}
