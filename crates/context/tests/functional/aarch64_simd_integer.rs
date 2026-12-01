//! Lane arithmetic checks against host integers, using independently assembled opcodes.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{Instruction, OperandWrapper};
use std::{cell::RefCell, rc::Rc};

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

fn run(ctx: &mut ArmContext, word: u32) {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap(),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
}

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn lane(vector: u128, index: u32, bits: u32) -> u128 {
    (vector >> (index * bits)) & ((1u128 << bits) - 1)
}

fn signed(value: u128, bits: u32) -> i128 {
    ((value << (128 - bits)) as i128) >> (128 - bits)
}

#[test]
fn same_width_integer_families_obey_signed_unsigned_and_lane_wraparound_rules() {
    // Each tuple is an assembler-produced 16B encoding and its independent integer model.
    type LaneModel = fn(u128, u128, u128, u32) -> u128;
    let cases: &[(u32, LaneModel)] = &[
        (0x6e228c20, |a, b, _, _| u128::from(a == b).wrapping_neg()),
        (0x4e223c20, |a, b, _, n| {
            u128::from(signed(a, n) >= signed(b, n)).wrapping_neg()
        }),
        (0x4e223420, |a, b, _, n| {
            u128::from(signed(a, n) > signed(b, n)).wrapping_neg()
        }),
        (0x6e223420, |a, b, _, _| u128::from(a > b).wrapping_neg()),
        (0x6e223c20, |a, b, _, _| u128::from(a >= b).wrapping_neg()),
        (0x4e228c20, |a, b, _, _| {
            u128::from(a & b != 0).wrapping_neg()
        }),
        (0x4e229420, |a, b, d, _| d.wrapping_add(a * b)),
        (0x6e229420, |a, b, d, _| d.wrapping_sub(a * b)),
        (0x4e226420, |a, b, _, n| {
            signed(a, n).max(signed(b, n)) as u128
        }),
        (0x4e226c20, |a, b, _, n| {
            signed(a, n).min(signed(b, n)) as u128
        }),
        (0x6e226420, |a, b, _, _| a.max(b)),
        (0x6e226c20, |a, b, _, _| a.min(b)),
        (0x4e220420, |a, b, _, n| {
            ((signed(a, n) + signed(b, n)) >> 1) as u128
        }),
        (0x4e222420, |a, b, _, n| {
            ((signed(a, n) - signed(b, n)) >> 1) as u128
        }),
        (0x4e221420, |a, b, _, n| {
            ((signed(a, n) + signed(b, n) + 1) >> 1) as u128
        }),
        (0x6e220420, |a, b, _, _| (a + b) >> 1),
        (0x6e222420, |a, b, _, _| {
            ((a as i128 - b as i128) >> 1) as u128
        }),
        (0x6e221420, |a, b, _, _| (a + b + 1) >> 1),
        (0x4e227420, |a, b, _, n| signed(a, n).abs_diff(signed(b, n))),
        (0x6e227420, |a, b, _, _| a.abs_diff(b)),
        (0x4e227c20, |a, b, d, n| {
            d + signed(a, n).abs_diff(signed(b, n))
        }),
        (0x6e227c20, |a, b, d, _| d + a.abs_diff(b)),
    ];
    for &(base, model) in cases {
        for size in 0..=2 {
            let bits = 8 << size;
            for wide in [false, true] {
                let total = if wide { 128 } else { 64 };
                let a = 0x8000ffff7ffffffe_00010203817f00ff;
                let b = 0x7fff000180000003_80817fff0100ff01;
                let d = 0x123456789abcdef0_1020304050607080;
                let mut expected = 0;
                for index in 0..total / bits {
                    let result = model(
                        lane(a, index, bits),
                        lane(b, index, bits),
                        lane(d, index, bits),
                        bits,
                    );
                    expected |= (result & ((1u128 << bits) - 1)) << (index * bits);
                }
                let mut ctx = context();
                write(&mut ctx, "v0", d);
                write(&mut ctx, "v1", a);
                write(&mut ctx, "v2", b);
                let word = (base & !(1 << 30)) | (size << 22) | if wide { 1 << 30 } else { 0 };
                run(&mut ctx, word);
                assert_eq!(value(&mut ctx, "v0"), expected, "word={word:08x}");
            }
        }
    }
}

#[test]
fn unary_reductions_pairwise_and_modified_immediates_match_independent_values() {
    let a = 0x0102030405060708_fffefdfcfbfaf9f8;
    let b = 0x1011121314151617_fffefdfcfbfaf9f8;
    for (word, expected) in [
        (0x4e20b820, 0x0102030405060708_0102030405060708), // ABS
        (0x4e205820, 0x0101020102020301_0807070607060605), // CNT
        (0x4e31b820, 0),                                   // ADDV: 36 - 36
        (0x4e303820, 0),                                   // SADDLV: 36 - 36
        (0x6e31a820, 1),                                   // UMINV
        (0x4e30a820, 8),                                   // SMAXV
        (0x4e31a820, 0xf8),                                // SMINV
        (0x6e30a820, 0xff),                                // UMAXV
        (0x6f002640, 0xffffedff_ffffedff_ffffedff_ffffedff), // MVNI
    ] {
        let mut ctx = context();
        write(&mut ctx, "v0", u128::MAX);
        write(&mut ctx, "v1", a);
        write(&mut ctx, "v2", b);
        run(&mut ctx, word);
        assert_eq!(value(&mut ctx, "v0"), expected, "word={word:08x}");
    }
    for (word, expected) in [
        (0x4e202820, 0x00030007000b000f_fffdfff9fff5fff1), // SADDLP
        (0x6e206820, 0x00040008000c0010_01fe01fa01f601f2), // UADALP, accumulator=1
        (0x4e22bc20, 0x2125292dfdf9f5f1_03070b0ffdf9f5f1), // ADDP
    ] {
        let mut ctx = context();
        write(&mut ctx, "v0", 0x0001000100010001_0001000100010001);
        write(&mut ctx, "v1", a);
        write(&mut ctx, "v2", b);
        run(&mut ctx, word);
        assert_eq!(value(&mut ctx, "v0"), expected, "word={word:08x}");
    }
}

#[test]
fn widening_and_narrowing_use_the_selected_half_and_preserve_the_lower_destination() {
    let a = 0x0404040404040404_fefefefefefefefe;
    let b = 0x0505050505050505_8181818181818181;
    for (word, part, bits, lanes, low) in [
        (0x0e225020, 0x33b0, 16, 8, false),    // SABAL lower
        (0x4e225020, 0x3334, 16, 8, false),    // SABAL upper
        (0x6e220020, 9, 16, 8, false),         // UADDL2
        (0x0e227020, 125, 16, 8, false),       // SABDL
        (0x4e227020, 1, 16, 8, false),         // SABDL2
        (0x2e22c020, 254 * 129, 16, 8, false), // UMULL
        (0x6e22c020, 20, 16, 8, false),        // UMULL2
        (0x0e226020, 0x7d, 8, 8, false),       // SUBHN
        (0x6e224020, 0x80, 8, 8, true),        // RADDHN2
    ] {
        let mut expected = if low { 0x3333333333333333 } else { 0 };
        for index in 0..lanes {
            expected |= part << (index * bits + if low { 64 } else { 0 });
        }
        // High halves of the sources deliberately differ for the narrowing operations.
        if word == 0x0e226020 {
            expected = 0xfefe_fefe_7d7d_7d7d;
        }
        if word == 0x6e224020 {
            expected = 0x09090909_80808080_33333333_33333333;
        }
        let mut ctx = context();
        write(&mut ctx, "v0", 0x3333333333333333_3333333333333333);
        write(&mut ctx, "v1", a);
        write(&mut ctx, "v2", b);
        run(&mut ctx, word);
        assert_eq!(value(&mut ctx, "v0"), expected, "word={word:08x}");
    }
}

#[test]
fn vector_comparisons_and_accumulators_keep_symbolization_and_taint() {
    let mut ctx = context();
    let source = ctx.register("v1").unwrap();
    write(&mut ctx, "v1", 0x807f0100);
    ctx.symbolize_register(&source, "input".into()).unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    run(&mut ctx, 0x4e208820); // CMGT V0.16B, V1.16B, #0
    assert_eq!(value(&mut ctx, "v0"), 0x00ffff00);
    let result = ctx
        .symbolic_register(&ctx.register("v0").unwrap())
        .unwrap()
        .unwrap();
    assert!(result.is_symbolized());
    assert!(result.is_tainted());
    ctx.set_register_taint(&source, false).unwrap();
    run(&mut ctx, 0x4e205820); // CNT overwrites a tainted destination.
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("v0").unwrap())
    );
}

#[test]
fn scalar_pairs_and_indexed_upper_multiply_accumulates_keep_the_selected_lanes() {
    let mut ctx = context();
    write(&mut ctx, "v0", u128::MAX);
    write(&mut ctx, "v1", (9u128 << 64) | 7);
    run(&mut ctx, 0x5ef1b820); // ADDP D0,V1.2D
    assert_eq!(value(&mut ctx, "v0"), 16);
    write(&mut ctx, "v0", 0x00000001_00000001_00000001_00000001);
    write(&mut ctx, "v1", 0x00040003_00020001_7fff8000_ffff0000);
    write(&mut ctx, "v2", 3u128 << 48);
    run(&mut ctx, 0x4f722020); // SMLAL2 V0.4S,V1.8H,V2.H[3]
    assert_eq!(value(&mut ctx, "v0"), 0x0000000d_0000000a_00000007_00000004);
    write(&mut ctx, "v0", 0);
    write(&mut ctx, "v1", 0x00000004_00000003_00000002_00000001);
    write(&mut ctx, "v2", 7u128 << 96);
    run(&mut ctx, 0x6fa20820); // MLA V0.4S,V1.4S,V2.S[3]
    assert_eq!(value(&mut ctx, "v0"), 0x0000001c_00000015_0000000e_00000007);
}

#[test]
fn malformed_integer_shapes_are_rejected_before_clearing_previous_effects() {
    for word in [
        0x4e223420u32,
        0x4e202820,
        0x0e227020,
        0x0e226020,
        0x5ef1b820,
        0x4f722020,
    ] {
        let mut ctx = context();
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
        ));
        assert_eq!(
            ctx.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        let previous = instruction.borrow().expressions().len();
        let mut source = instruction.borrow().operands()[1].register().clone();
        let wrong = if source.properties().get_vas_type() == 1 {
            12
        } else {
            1
        };
        source.properties_mut().set_vas_type(wrong).unwrap();
        instruction.borrow_mut().operands_mut()[1] = OperandWrapper::from_register(&source);
        assert!(ctx.build_semantics(&instruction).is_err(), "word={word:x}");
        assert_eq!(instruction.borrow().expressions().len(), previous);
    }
}

#[test]
fn a_source_callback_can_remove_prepared_integer_operands_without_panicking() {
    let mut ctx = context();
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0x4e223420u32.to_le_bytes()).unwrap(),
    ));
    let observed = instruction.clone();
    ctx.on_register_read(CallbackId(71), move |_, _| {
        observed.borrow_mut().operands_mut().clear();
        Ok(())
    });
    assert!(ctx.processing(&instruction).is_err());
    assert_eq!(value(&mut ctx, "v0"), 0);
}
