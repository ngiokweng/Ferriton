//! Public scalar field workloads with independent integer and lane models.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess, OperandWrapper};
use std::{cell::RefCell, rc::Rc};

fn context(thumb: bool) -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Arm32);
    context.set_thumb(thumb);
    context
}

fn instruction(code: &[u8]) -> InstructionHandle {
    let mut instruction = Instruction::default();
    instruction.set_address(0x4000);
    instruction.set_opcode(code).unwrap();
    Rc::new(RefCell::new(instruction))
}

fn write(context: &mut ArmContext, name: &str, value: u32) {
    let register = context.register(name).unwrap();
    context
        .write_register(&register, &value.into(), false)
        .unwrap();
}

fn read(context: &mut ArmContext, name: &str) -> u32 {
    let register = context.register(name).unwrap();
    context
        .read_register(&register, false)
        .unwrap()
        .iter_u32_digits()
        .next()
        .unwrap_or(0)
}

fn bytes(arm: u32, thumb: &[u8], is_thumb: bool) -> Vec<u8> {
    if is_thumb {
        thumb.to_vec()
    } else {
        arm.to_le_bytes().to_vec()
    }
}

#[test]
fn extracts_inserts_and_clears_match_independent_masks_in_both_modes() {
    for thumb in [false, true] {
        for source in [0u32, 1, 0x8000, 0x76543210, 0x80000000, u32::MAX] {
            for (arm, code, expected) in [
                (
                    0xe7ea22d1,
                    &[0xc1, 0xf3, 0x4a, 0x12][..],
                    (source >> 5) & 0x7ff,
                ),
                (
                    0xe7aa22d1,
                    &[0x41, 0xf3, 0x4a, 0x12][..],
                    (((source >> 5) << 21) as i32 >> 21) as u32,
                ),
                (
                    0xe7cf2411,
                    &[0x61, 0xf3, 0x0f, 0x22][..],
                    (0xa5a55a5a & !0xff00) | ((source & 0xff) << 8),
                ),
                (
                    0xe7cf241f,
                    &[0x6f, 0xf3, 0x0f, 0x22][..],
                    0xa5a55a5a & !0xff00,
                ),
            ] {
                let mut context = context(thumb);
                write(&mut context, "r1", source);
                write(&mut context, "r2", 0xa5a55a5a);
                for flag in ["n", "z", "c", "v"] {
                    write(&mut context, flag, 1);
                }
                context
                    .processing(&instruction(&bytes(arm, code, thumb)))
                    .unwrap();
                assert_eq!(read(&mut context, "r2"), expected);
                for flag in ["n", "z", "c", "v"] {
                    assert_eq!(read(&mut context, flag), 1);
                }
            }
        }
    }
}

#[test]
fn scalar_extensions_keep_signed_boundaries_and_unsigned_low_bits() {
    for thumb in [false, true] {
        for source in [0u32, 0x7f, 0x80, 0xff, 0x7fff, 0x8000, 0xffff, u32::MAX] {
            for (arm, compact, expected) in [
                (0xe6af2071, 0xb24au16, (source as i8 as i32) as u32),
                (0xe6bf2071, 0xb20a, (source as i16 as i32) as u32),
                (0xe6ef2071, 0xb2ca, source & 0xff),
                (0xe6ff2071, 0xb28a, source & 0xffff),
            ] {
                let mut context = context(thumb);
                write(&mut context, "r1", source);
                context
                    .processing(&instruction(&bytes(arm, &compact.to_le_bytes(), thumb)))
                    .unwrap();
                assert_eq!(read(&mut context, "r2"), expected);
            }
        }
    }
}

#[test]
fn paired_extensions_and_accumulations_wrap_each_halfword_without_carry() {
    for source in [0u32, 0x00800080, 0x00ff00ff, 0x12345678, u32::MAX] {
        for signed in [false, true] {
            for adding in [false, true] {
                let accumulator = 0xfffeffffu32;
                let lane = |low: u32| {
                    let byte = (source >> low) as u8;
                    let extension = if signed {
                        byte as i8 as i16 as u16
                    } else {
                        u16::from(byte)
                    };
                    let addend = if adding {
                        (accumulator >> low) as u16
                    } else {
                        0
                    };
                    u32::from(addend.wrapping_add(extension))
                };
                let expected = (lane(16) << 16) | lane(0);
                let opcode: u32 = match (signed, adding) {
                    (true, false) => 0xe68f2071,
                    (true, true) => 0xe6832071,
                    (false, false) => 0xe6cf2071,
                    (false, true) => 0xe6c32071,
                };
                let mut context = context(false);
                write(&mut context, "r1", source);
                write(&mut context, "r3", accumulator);
                context
                    .processing(&instruction(&opcode.to_le_bytes()))
                    .unwrap();
                assert_eq!(read(&mut context, "r2"), expected);
            }
        }
    }
}

#[test]
fn scalar_extend_and_add_preserve_rotated_sources_and_full_word_wrapping() {
    for source in [0u32, 0x80ff7f00, 0x12345678, u32::MAX] {
        for (opcode, bits, signed, rotation) in [
            (0xe6a32471u32, 8, true, 8),
            (0xe6b32071, 16, true, 0),
            (0xe6e32471, 8, false, 8),
            (0xe6f32071, 16, false, 0),
        ] {
            let rotated = source.rotate_right(rotation);
            let extended = match (bits, signed) {
                (8, true) => rotated as i8 as i32 as u32,
                (16, true) => rotated as i16 as i32 as u32,
                (8, false) => rotated & 0xff,
                _ => rotated & 0xffff,
            };
            let mut context = context(false);
            write(&mut context, "r1", source);
            write(&mut context, "r3", u32::MAX);
            context
                .processing(&instruction(&opcode.to_le_bytes()))
                .unwrap();
            assert_eq!(read(&mut context, "r2"), extended.wrapping_sub(1));
        }
    }
}

#[test]
fn bit_and_byte_reversals_follow_integer_permutations_in_both_modes() {
    for thumb in [false, true] {
        for source in [0u32, 1, 0x123480ff, 0x80000000, u32::MAX] {
            for (arm, code, expected) in [
                (
                    0xe6ff2f31,
                    &[0x91, 0xfa, 0xa1, 0xf2][..],
                    source.reverse_bits(),
                ),
                (0xe6bf2f31, &[0x0a, 0xba][..], source.swap_bytes()),
                (
                    0xe6bf2fb1,
                    &[0x4a, 0xba][..],
                    ((source & 0x00ff00ff) << 8) | ((source & 0xff00ff00) >> 8),
                ),
                (
                    0xe6ff2fb1,
                    &[0xca, 0xba][..],
                    ((source as u16).swap_bytes() as i16 as i32) as u32,
                ),
            ] {
                let mut context = context(thumb);
                write(&mut context, "r1", source);
                context
                    .processing(&instruction(&bytes(arm, code, thumb)))
                    .unwrap();
                assert_eq!(read(&mut context, "r2"), expected);
            }
        }
    }
}

#[test]
fn retained_destination_bits_stay_symbolic_but_do_not_preserve_bfi_or_bfc_taint() {
    for opcode in [0xe7cf2411u32, 0xe7cf241f] {
        let mut context = context(false);
        write(&mut context, "r1", 0x12);
        write(&mut context, "r2", 0xa5a55a5a);
        let destination = context.register("r2").unwrap();
        context
            .symbolize_register(&destination, "retained".into())
            .unwrap();
        context.set_register_taint(&destination, true).unwrap();
        context
            .processing(&instruction(&opcode.to_le_bytes()))
            .unwrap();
        assert!(
            context
                .symbolic_register(&destination)
                .unwrap()
                .unwrap()
                .root()
                .unwrap()
                .is_symbolized()
        );
        assert!(
            !context
                .taint_engine()
                .unwrap()
                .is_register_tainted(&destination)
        );
    }
}

#[test]
fn explicit_taken_updates_differ_for_plain_and_accumulating_extensions() {
    for (opcode, taken) in [(0x16af2071u32, false), (0x16a32071, true)] {
        let mut context = context(false);
        write(&mut context, "r1", 0x80);
        write(&mut context, "r3", 7);
        let zero = context.register("z").unwrap();
        context.set_register_taint(&zero, true).unwrap();
        let instruction = instruction(&opcode.to_le_bytes());
        context.processing(&instruction).unwrap();
        assert_eq!(instruction.borrow().is_condition_taken(), taken);
        assert!(
            context
                .taint_engine()
                .unwrap()
                .is_register_tainted(&context.register("r2").unwrap())
        );
    }
}

#[test]
fn permutation_condition_snapshot_precedes_or_follows_destination_callbacks() {
    for (opcode, taken) in [(0x16ff2f31u32, true), (0x16ff2fb1, false)] {
        let mut context = context(false);
        write(&mut context, "r1", 0x80);
        let source = context.register("r1").unwrap();
        context.set_register_taint(&source, true).unwrap();
        context.on_register_write(CallbackId(4101), |owner, register, _| {
            if register.get_name() == "r2" {
                let zero = owner.register("z")?;
                owner.write_register(&zero, &1u32.into(), false)?;
            }
            Ok(())
        });
        let instruction = instruction(&opcode.to_le_bytes());
        context.processing(&instruction).unwrap();
        assert_eq!(instruction.borrow().is_condition_taken(), taken);
        assert_eq!(
            context
                .taint_engine()
                .unwrap()
                .is_register_tainted(&context.register("r2").unwrap()),
            taken
        );
    }
}

#[test]
fn prepared_invalid_field_range_fails_before_reading_sources() {
    let mut context = context(false);
    let instruction = instruction(&0xe7cf2411u32.to_le_bytes());
    context.disassemble(&mut instruction.borrow_mut()).unwrap();
    instruction.borrow_mut().operands_mut()[2] =
        OperandWrapper::from_immediate(&Immediate::new(31, 4).unwrap());
    instruction.borrow_mut().operands_mut()[3] =
        OperandWrapper::from_immediate(&Immediate::new(2, 4).unwrap());
    assert_eq!(
        context.build_semantics(&instruction).unwrap_err(),
        "Arm32Semantics::bfi_s(): Invalid lsb and width."
    );
    assert!(instruction.borrow().reads().is_empty());
    assert!(instruction.borrow().expressions().is_empty());
}

#[test]
fn symbolic_packet_fields_are_repacked_and_stored_by_a_public_block() {
    for thumb in [false, true] {
        let mut context = context(thumb);
        write(&mut context, "r11", 0x1000);
        write(&mut context, "r0", 0x800000a5);
        let mut input = MemoryAccess::new(0x1000, 4).unwrap();
        context
            .write_memory(&input, &0x1234abcd_u32.into(), false)
            .unwrap();
        context
            .symbolize_memory(&mut input, "packet".into())
            .unwrap();
        context.set_memory_taint(&input, true).unwrap();
        let codes = if thumb {
            vec![
                vec![0xdb, 0xf8, 0x00, 0x10],
                vec![0xc1, 0xf3, 0x0b, 0x22],
                vec![0x62, 0xf3, 0x1b, 0x40],
                vec![0xcb, 0xf8, 0x04, 0x00],
            ]
        } else {
            [0xe59b1000u32, 0xe7eb2451, 0xe7db0812, 0xe58b0004]
                .into_iter()
                .map(|code| code.to_le_bytes().to_vec())
                .collect()
        };
        let mut block = BasicBlock::from_instructions(
            &codes
                .iter()
                .map(|code| instruction(code).borrow().clone())
                .collect::<Vec<_>>(),
        );
        context.processing_block(&mut block, 0x4000).unwrap();
        let mut output = MemoryAccess::new(0x1004, 4).unwrap();
        let expected = (0x800000a5u32 & !(0xfff << 16)) | (((0x1234abcd >> 8) & 0xfff) << 16);
        assert_eq!(
            context.read_memory(&output, false).unwrap(),
            expected.into()
        );
        assert!(context.memory_ast(&mut output).unwrap().is_symbolized());
        assert!(context.taint_engine().unwrap().is_memory_tainted(&output));
    }
}
