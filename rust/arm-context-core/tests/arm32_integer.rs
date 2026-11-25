//! Public ARM/Thumb integer workloads and independent arithmetic boundary models.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

fn context(thumb: bool) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Arm32);
    ctx.set_thumb(thumb);
    ctx
}

fn inst(code: &[u8]) -> InstructionHandle {
    let mut instruction = Instruction::default();
    instruction.set_opcode(code).unwrap();
    instruction.set_address(0x4000);
    Rc::new(RefCell::new(instruction))
}

fn block(codes: &[&[u8]]) -> BasicBlock {
    BasicBlock::from_instructions(
        &codes
            .iter()
            .map(|code| inst(code).borrow().clone())
            .collect::<Vec<_>>(),
    )
}

fn write(ctx: &mut ArmContext, name: &str, value: u32) {
    let register = ctx.register(name).unwrap();
    ctx.write_register(&register, &value.into(), false).unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u32 {
    let register = ctx.register(name).unwrap();
    ctx.read_register(&register, false)
        .unwrap()
        .iter_u32_digits()
        .next()
        .unwrap_or(0)
}

#[test]
fn carry_reverse_and_borrow_flags_match_wider_arithmetic_in_both_modes() {
    for thumb in [false, true] {
        for (a, b) in [
            (0u32, 0u32),
            (0, 1),
            (u32::MAX, 0),
            (u32::MAX, 1),
            (0x7fffffff, 1),
            (0x80000000, 1),
            (0x80000000, u32::MAX),
        ] {
            for carry in [0u32, 1] {
                for operation in 0..if thumb { 2 } else { 4 } {
                    let mut ctx = context(thumb);
                    write(&mut ctx, "r1", if thumb { b } else { a });
                    write(&mut ctx, "r2", a);
                    write(&mut ctx, "r3", b);
                    write(&mut ctx, "c", carry);
                    let code = if thumb {
                        [0x414au16, 0x418a][operation].to_le_bytes().to_vec()
                    } else {
                        [0xe0b12003u32, 0xe0d12003, 0xe0712003, 0xe0f12003][operation]
                            .to_le_bytes()
                            .to_vec()
                    };
                    let (left, right) = if operation >= 2 { (b, a) } else { (a, b) };
                    let borrow = if operation == 2 { 0 } else { 1 - carry };
                    let signed = if operation == 0 {
                        i64::from(left as i32) + i64::from(right as i32) + i64::from(carry)
                    } else {
                        i64::from(left as i32) - i64::from(right as i32) - i64::from(borrow)
                    };
                    let carry_out = if operation == 0 {
                        u64::from(left) + u64::from(right) + u64::from(carry) > u64::from(u32::MAX)
                    } else {
                        u64::from(left) >= u64::from(right) + u64::from(borrow)
                    };
                    assert_eq!(
                        ctx.processing(&inst(&code)).unwrap(),
                        ExecutionFault::NoFault
                    );
                    let expected = signed as u32;
                    assert_eq!(
                        value(&mut ctx, "r2"),
                        expected,
                        "thumb={thumb}, op={operation}, a={a:x}, b={b:x}, c={carry}"
                    );
                    assert_eq!(value(&mut ctx, "c"), u32::from(carry_out));
                    assert_eq!(value(&mut ctx, "n"), expected >> 31);
                    assert_eq!(value(&mut ctx, "z"), u32::from(expected == 0));
                    assert_eq!(
                        value(&mut ctx, "v"),
                        u32::from(signed < i64::from(i32::MIN) || signed > i64::from(i32::MAX))
                    );
                }
            }
        }
    }
}

#[test]
fn scalar_products_and_accumulators_match_wrapping_integer_results() {
    for thumb in [false, true] {
        for (a, b) in [(0u32, 5u32), (7, 3), (u32::MAX, 2), (0x80000000, u32::MAX)] {
            for operation in 0..3 {
                let mut ctx = context(thumb);
                let accumulator = 0xdeadbeefu32;
                write(&mut ctx, "r1", a);
                write(&mut ctx, "r3", b);
                write(&mut ctx, "r0", accumulator);
                write(&mut ctx, "r2", if operation == 0 { b } else { accumulator });
                write(&mut ctx, "c", 1);
                write(&mut ctx, "v", 1);
                let code = if thumb {
                    match operation {
                        0 => 0x434au16.to_le_bytes().to_vec(),
                        1 => vec![0x01, 0xfb, 0x03, 0x22],
                        _ => vec![0x01, 0xfb, 0x13, 0x22],
                    }
                } else {
                    [0xe0120391u32, 0xe0320391, 0xe0620391][operation]
                        .to_le_bytes()
                        .to_vec()
                };
                let product = a.wrapping_mul(b);
                let expected = match operation {
                    0 => product,
                    1 => product.wrapping_add(accumulator),
                    _ => accumulator.wrapping_sub(product),
                };
                ctx.processing(&inst(&code)).unwrap();
                assert_eq!(value(&mut ctx, "r2"), expected);
                assert_eq!(value(&mut ctx, "c"), 1);
                assert_eq!(value(&mut ctx, "v"), 1);
                if (!thumb && operation < 2) || (thumb && operation == 0) {
                    assert_eq!(value(&mut ctx, "n"), expected >> 31);
                    assert_eq!(value(&mut ctx, "z"), u32::from(expected == 0));
                }
            }
        }
    }
}

#[test]
fn long_multiply_and_accumulate_publish_complete_signed_and_unsigned_results() {
    for thumb in [false, true] {
        for (a, b) in [
            (0u32, 3u32),
            (u32::MAX, 2),
            (0x80000000, u32::MAX),
            (u32::MAX, u32::MAX),
        ] {
            for operation in 0..4 {
                let mut ctx = context(thumb);
                let accumulator = 0x12345678deadbeefu64;
                let (low, high) = if thumb { ("r2", "r0") } else { ("r0", "r2") };
                write(&mut ctx, "r1", a);
                write(&mut ctx, "r3", b);
                write(&mut ctx, low, accumulator as u32);
                write(&mut ctx, high, (accumulator >> 32) as u32);
                let code = if thumb {
                    vec![[0x81, 0xa1, 0xc1, 0xe1][operation], 0xfb, 0x03, 0x20]
                } else {
                    [0xe0d20391u32, 0xe0920391, 0xe0f20391, 0xe0b20391][operation]
                        .to_le_bytes()
                        .to_vec()
                };
                let product = if operation % 2 == 0 {
                    (i64::from(a as i32) * i64::from(b as i32)) as u64
                } else {
                    u64::from(a) * u64::from(b)
                };
                let expected = if operation >= 2 {
                    product.wrapping_add(accumulator)
                } else {
                    product
                };
                ctx.processing(&inst(&code)).unwrap();
                let actual =
                    u64::from(value(&mut ctx, low)) | (u64::from(value(&mut ctx, high)) << 32);
                assert_eq!(
                    actual, expected,
                    "thumb={thumb}, op={operation}, a={a:x}, b={b:x}"
                );
                if !thumb {
                    assert_eq!(value(&mut ctx, "n"), (expected >> 63) as u32);
                    assert_eq!(value(&mut ctx, "z"), u32::from(expected == 0));
                }
            }
        }
    }
}

#[test]
fn division_preserves_zero_overflow_and_signed_truncation_in_both_modes() {
    for thumb in [false, true] {
        for (a, b) in [
            (0u32, 0u32),
            (0x80000000, u32::MAX),
            (u32::MAX - 6, 3),
            (7, u32::MAX - 2),
            (0x80000000, 0),
            (u32::MAX, 2),
        ] {
            for signed in [false, true] {
                let mut ctx = context(thumb);
                write(&mut ctx, "r1", a);
                write(&mut ctx, "r3", b);
                write(&mut ctx, "n", 1);
                write(&mut ctx, "c", 1);
                let code = if thumb {
                    vec![if signed { 0x91 } else { 0xb1 }, 0xfb, 0xf3, 0xf2]
                } else {
                    (if signed { 0xe712f311u32 } else { 0xe732f311 })
                        .to_le_bytes()
                        .to_vec()
                };
                let expected = if b == 0 {
                    0
                } else if signed {
                    (i64::from(a as i32) / i64::from(b as i32)) as u32
                } else {
                    a / b
                };
                ctx.processing(&inst(&code)).unwrap();
                assert_eq!(value(&mut ctx, "r2"), expected);
                assert_eq!(value(&mut ctx, "n"), 1);
                assert_eq!(value(&mut ctx, "c"), 1);
            }
        }
    }
}

#[test]
fn symbolic_load_mix_multiply_divide_store_is_one_public_program() {
    for thumb in [false, true] {
        let mut ctx = context(thumb);
        write(&mut ctx, "r7", 0x1000);
        write(&mut ctx, "r3", 9);
        write(&mut ctx, "r4", 13);
        write(&mut ctx, "r5", 5);
        let mut input = MemoryAccess::new(0x1000, 4).unwrap();
        ctx.write_memory(&input, &37u32.into(), false).unwrap();
        ctx.symbolize_memory(&mut input, "program-input".into())
            .unwrap();
        ctx.set_memory_taint(&input, true).unwrap();
        let codes: Vec<Vec<u8>> = if thumb {
            vec![
                0x6839u16.to_le_bytes().to_vec(),
                0x4061u16.to_le_bytes().to_vec(),
                0x4359u16.to_le_bytes().to_vec(),
                vec![0xb1, 0xfb, 0xf5, 0xf2],
                0x607au16.to_le_bytes().to_vec(),
            ]
        } else {
            [
                0xe5971000u32,
                0xe0211004,
                0xe0020391,
                0xe732f512,
                0xe5872004,
            ]
            .into_iter()
            .map(|w| w.to_le_bytes().to_vec())
            .collect()
        };
        let mut program = block(&codes.iter().map(Vec::as_slice).collect::<Vec<_>>());
        ctx.processing_block(&mut program, 0x4000).unwrap();
        let mut output = MemoryAccess::new(0x1004, 4).unwrap();
        assert_eq!(
            ctx.read_memory(&output, false).unwrap(),
            (((37u32 ^ 13) * 9) / 5).into()
        );
        assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
        assert_eq!(value(&mut ctx, "pc"), if thumb { 0x400c } else { 0x4014 });
    }
}

#[test]
fn accumulator_and_carry_sources_keep_their_distinct_symbolic_and_taint_rules() {
    for thumb in [false, true] {
        let mut ctx = context(thumb);
        write(&mut ctx, "r1", 7);
        write(&mut ctx, "r3", 3);
        let accumulator = ctx.register(if thumb { "r2" } else { "r0" }).unwrap();
        ctx.write_register(&accumulator, &5u32.into(), false)
            .unwrap();
        ctx.symbolize_register(&accumulator, "accumulator".into())
            .unwrap();
        ctx.set_register_taint(&accumulator, true).unwrap();
        let code = if thumb {
            vec![0x01, 0xfb, 0x03, 0x22]
        } else {
            0xe0220391u32.to_le_bytes().to_vec()
        };
        ctx.processing(&inst(&code)).unwrap();
        let output = ctx.register("r2").unwrap();
        assert_eq!(value(&mut ctx, "r2"), 26);
        assert!(
            ctx.symbolic_register(&output)
                .unwrap()
                .unwrap()
                .root()
                .unwrap()
                .is_symbolized()
        );
        assert!(!ctx.taint_engine().unwrap().is_register_tainted(&output));

        let mut ctx = context(thumb);
        write(&mut ctx, "r1", if thumb { 0 } else { u32::MAX });
        write(&mut ctx, "r2", u32::MAX);
        write(&mut ctx, "r3", 0);
        write(&mut ctx, "c", 1);
        let carry = ctx.register("c").unwrap();
        ctx.symbolize_register(&carry, "carry".into()).unwrap();
        ctx.set_register_taint(&carry, true).unwrap();
        let code = if thumb {
            0x414au16.to_le_bytes().to_vec()
        } else {
            0xe0b12003u32.to_le_bytes().to_vec()
        };
        ctx.processing(&inst(&code)).unwrap();
        assert_eq!(value(&mut ctx, "r2"), 0);
        for name in ["r2", "n", "z", "c", "v"] {
            let register = ctx.register(name).unwrap();
            assert!(ctx.taint_engine().unwrap().is_register_tainted(&register));
            assert!(
                ctx.symbolic_register(&register)
                    .unwrap()
                    .unwrap()
                    .root()
                    .unwrap()
                    .is_symbolized()
            );
        }
    }
}

#[test]
fn second_long_destination_failure_retains_only_the_completed_low_publication() {
    let mut ctx = context(false);
    write(&mut ctx, "r1", u32::MAX);
    write(&mut ctx, "r3", 2);
    write(&mut ctx, "r2", 0x1234);
    write(&mut ctx, "pc", 0x9000);
    let source = ctx.register("r1").unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    let writes = Rc::new(RefCell::new(Vec::new()));
    let trace = writes.clone();
    ctx.on_register_write(CallbackId(1), move |_, register, _| {
        trace.borrow_mut().push(register.get_name());
        if register.get_name() == "r2" {
            Err("stop-upper".into())
        } else {
            Ok(())
        }
    });
    let current = inst(&0xe0820391u32.to_le_bytes());
    assert_eq!(ctx.processing(&current).unwrap_err(), "stop-upper");
    assert_eq!(*writes.borrow(), ["r0", "r2"]);
    assert_eq!(value(&mut ctx, "r0"), u32::MAX - 1);
    assert_eq!(value(&mut ctx, "r2"), 0x1234);
    assert_eq!(value(&mut ctx, "pc"), 0x9000);
    assert_eq!(current.borrow().expressions().len(), 1);
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("r0").unwrap())
    );
}

#[test]
fn scoped_prepared_integer_blocks_share_source_aliases_and_owner_state() {
    for thumb in [false, true] {
        let mut ctx = context(thumb);
        write(&mut ctx, "r1", 7);
        write(&mut ctx, "r3", 3);
        let codes = if thumb {
            vec![
                0x4359u16.to_le_bytes().to_vec(),
                vec![0xb1, 0xfb, 0xf3, 0xf2],
            ]
        } else {
            [0xe0010391u32, 0xe732f311]
                .into_iter()
                .map(|w| w.to_le_bytes().to_vec())
                .collect()
        };
        let mut program = block(&codes.iter().map(Vec::as_slice).collect::<Vec<_>>());
        ctx.disassemble_block(&mut program, 0x4000).unwrap();
        let program = RefCell::new(program);
        ctx.on_register_read(CallbackId(1), move |owner, _| {
            owner
                .build_semantics_block(&mut program.borrow_mut())
                .map(|_| ())
        });
        let trigger = ctx.register("r12").unwrap();
        ctx.read_register(&trigger, true).unwrap();
        assert_eq!(value(&mut ctx, "r1"), 21);
        assert_eq!(value(&mut ctx, "r2"), 7);
    }
}
