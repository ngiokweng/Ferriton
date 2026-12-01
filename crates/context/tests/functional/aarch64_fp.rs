//! FP instruction execution against IEEE host results, payloads and symbolic reevaluation.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn process(ctx: &mut ArmContext, word: u32) {
    let mut i = Instruction::default();
    i.set_opcode(&word.to_le_bytes()).unwrap();
    i.set_address(0x4000);
    let i = Rc::new(RefCell::new(i));
    assert_eq!(
        ctx.processing(&i).unwrap(),
        ExecutionFault::NoFault,
        "{word:08x}"
    );
}

fn write(ctx: &mut ArmContext, name: &str, value: impl Into<BigUint>) {
    let reg = ctx.register(name).unwrap();
    ctx.write_register(&reg, &value.into(), false).unwrap();
}

fn read(ctx: &mut ArmContext, name: &str) -> BigUint {
    let reg = ctx.register(name).unwrap();
    ctx.read_register(&reg, false).unwrap()
}

fn lanes(values: &[u32]) -> BigUint {
    BigUint::from_bytes_le(
        &values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>(),
    )
}

#[test]
fn scalar_arithmetic_matches_ieee_and_updates_symbolic_inputs() {
    for (word, operation) in [
        (0x1e222820, 0),
        (0x1e223820, 1),
        (0x1e220820, 2),
        (0x1e221820, 3),
    ] {
        let mut ctx = context();
        let src = ctx.register("s1").unwrap();
        let other = ctx.register("s2").unwrap();
        write(&mut ctx, "s1", 1.5f32.to_bits());
        write(&mut ctx, "s2", 2.25f32.to_bits());
        let a = ctx.symbolize_register(&src, "a".into()).unwrap();
        let b = ctx.symbolize_register(&other, "b".into()).unwrap();
        ctx.set_register_taint(&src, true).unwrap();
        process(&mut ctx, word);
        let dst = ctx.register("s0").unwrap();
        let result = ctx.register_ast(&dst).unwrap();
        assert!(result.is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
        for (av, bv) in [
            (1.5f32, 2.25f32),
            (-100.125, 0.03125),
            (1.0, 3.0),
            (f32::MIN_POSITIVE, 0.5),
        ] {
            ctx.set_concrete_variable_value(&a, av.to_bits().into())
                .unwrap();
            ctx.set_concrete_variable_value(&b, bv.to_bits().into())
                .unwrap();
            let expected = match operation {
                0 => av + bv,
                1 => av - bv,
                2 => av * bv,
                _ => av / bv,
            };
            assert_eq!(
                result.evaluate(),
                expected.to_bits().into(),
                "{word:08x} {av} {bv}"
            );
        }
    }
}

#[test]
fn double_fused_sign_variants_and_half_clear_upper_bits() {
    for (word, expected) in [
        (0x1f420c20, 10.0f64),
        (0x1f428c20, -2.0),
        (0x1f620c20, -10.0),
        (0x1f628c20, 2.0),
    ] {
        let mut ctx = context();
        write(&mut ctx, "d1", 2.0f64.to_bits());
        write(&mut ctx, "d2", 3.0f64.to_bits());
        write(&mut ctx, "d3", 4.0f64.to_bits());
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "q0"), expected.to_bits().into());
    }
    let mut ctx = context();
    write(&mut ctx, "q0", u128::MAX);
    write(&mut ctx, "h1", 0x3e00u32);
    write(&mut ctx, "h2", 0x4000u32);
    process(&mut ctx, 0x1ee20820);
    assert_eq!(read(&mut ctx, "q0"), 0x4200u32.into());
}

#[test]
fn simd_lanes_indexed_fma_pairwise_and_reduction() {
    let mut ctx = context();
    write(
        &mut ctx,
        "q1",
        lanes(&[
            1.0f32.to_bits(),
            2.0f32.to_bits(),
            3.0f32.to_bits(),
            4.0f32.to_bits(),
        ]),
    );
    write(
        &mut ctx,
        "q2",
        lanes(&[
            10.0f32.to_bits(),
            20.0f32.to_bits(),
            30.0f32.to_bits(),
            40.0f32.to_bits(),
        ]),
    );
    process(&mut ctx, 0x4e22d420);
    assert_eq!(
        read(&mut ctx, "q0"),
        lanes(&[
            11.0f32.to_bits(),
            22.0f32.to_bits(),
            33.0f32.to_bits(),
            44.0f32.to_bits()
        ])
    );
    process(&mut ctx, 0x4fa21020);
    assert_eq!(
        read(&mut ctx, "q0"),
        lanes(&[
            31.0f32.to_bits(),
            62.0f32.to_bits(),
            93.0f32.to_bits(),
            124.0f32.to_bits()
        ])
    );
    process(&mut ctx, 0x7e30d820);
    assert_eq!(read(&mut ctx, "q0"), 3.0f32.to_bits().into());
    process(&mut ctx, 0x6e30f820);
    assert_eq!(read(&mut ctx, "q0"), 4.0f32.to_bits().into());
}

#[test]
fn compare_nans_signed_zero_and_conditional_flags() {
    for (a, b, nzcv, invalid) in [
        (0x8000_0000u32, 0u32, 6, false),
        (0xbf80_0000, 0x3f80_0000, 8, false),
        (0x7fc0_1234, 0, 3, false),
        (0x7f80_1234, 0, 3, true),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", a);
        write(&mut ctx, "s2", b);
        process(&mut ctx, 0x1e222020);
        let mut flags = 0;
        for (name, bit) in [("n", 3), ("z", 2), ("c", 1), ("v", 0)] {
            flags |= read(&mut ctx, name).iter_u32_digits().next().unwrap_or(0) << bit;
        }
        assert_eq!(flags, nzcv);
        assert_eq!(read(&mut ctx, "fpsr"), u32::from(invalid).into());
    }
    let mut ctx = context();
    write(&mut ctx, "s1", 0x7f80_0001u32);
    write(&mut ctx, "s2", 1.0f32.to_bits());
    write(&mut ctx, "z", 0u32);
    process(&mut ctx, 0x1e220425);
    assert_eq!(read(&mut ctx, "fpsr"), 0u32.into());
    assert_eq!(read(&mut ctx, "z"), 1u32.into());
    assert_eq!(read(&mut ctx, "v"), 1u32.into());
    write(&mut ctx, "s1", 12.0f32.to_bits());
    process(&mut ctx, 0x1e220c20);
    assert_eq!(read(&mut ctx, "s0"), 12.0f32.to_bits().into());
}

#[test]
fn minimum_number_payloads_zero_and_default_nan() {
    for (word, a, b, expected, flags) in [
        (
            0x1e226820,
            0x7fc0_1234u32,
            0x3f80_0000u32,
            0x3f80_0000u32,
            0,
        ),
        (0x1e226820, 0x7f80_1234, 0x3f80_0000, 0x7fc0_1234, 1),
        (0x1e225820, 0x0000_0000, 0x8000_0000, 0x8000_0000, 0),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", a);
        write(&mut ctx, "s2", b);
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "s0"), BigUint::from(expected));
        assert_eq!(read(&mut ctx, "fpsr"), BigUint::from(flags as u32));
    }
    let mut ctx = context();
    write(&mut ctx, "s1", 0xffc0_1234u32);
    write(&mut ctx, "s2", 1.0f32.to_bits());
    write(&mut ctx, "fpcr", 1u32 << 25);
    process(&mut ctx, 0x1e225820);
    assert_eq!(read(&mut ctx, "s0"), 0x7fc0_0000u32.into());
}

#[test]
fn divide_by_zero_and_fpcr_rounding_accumulate_exceptions() {
    let mut ctx = context();
    write(&mut ctx, "s1", 1.0f32.to_bits());
    write(&mut ctx, "s2", 0u32);
    process(&mut ctx, 0x1e221820);
    assert_eq!(read(&mut ctx, "s0"), f32::INFINITY.to_bits().into());
    assert_eq!(read(&mut ctx, "fpsr"), 2u32.into());
    write(&mut ctx, "s2", 3.0f32.to_bits());
    write(&mut ctx, "fpcr", 2u32 << 22);
    process(&mut ctx, 0x1e221820);
    assert_eq!(read(&mut ctx, "s0"), 0x3eaa_aaaau32.into());
    assert_eq!(read(&mut ctx, "fpsr"), 18u32.into());
}

#[test]
fn conversions_widen_narrow_keep_upper_half_and_round_to_odd() {
    let mut ctx = context();
    write(&mut ctx, "s1", 1.5f32.to_bits());
    process(&mut ctx, 0x1e22c020);
    assert_eq!(read(&mut ctx, "d0"), 1.5f64.to_bits().into());
    write(&mut ctx, "d1", 1.5f64.to_bits());
    process(&mut ctx, 0x1e63c020);
    assert_eq!(read(&mut ctx, "q0"), 0x3e00u32.into());
    write(
        &mut ctx,
        "q1",
        lanes(&[
            1.0f32.to_bits(),
            2.0f32.to_bits(),
            3.0f32.to_bits(),
            4.0f32.to_bits(),
        ]),
    );
    process(&mut ctx, 0x0e216820);
    assert_eq!(read(&mut ctx, "q0"), 0x4400_4200_4000_3c00u64.into());
    process(&mut ctx, 0x4e216820);
    assert_eq!(
        read(&mut ctx, "q0"),
        0x4400_4200_4000_3c00_4400_4200_4000_3c00u128.into()
    );
    let halfs = read(&mut ctx, "q0");
    write(&mut ctx, "q1", halfs);
    process(&mut ctx, 0x4e217820);
    assert_eq!(
        read(&mut ctx, "q0"),
        lanes(&[
            1.0f32.to_bits(),
            2.0f32.to_bits(),
            3.0f32.to_bits(),
            4.0f32.to_bits()
        ])
    );
    write(
        &mut ctx,
        "q1",
        BigUint::from((1.0f64 + f64::EPSILON).to_bits()) | (BigUint::from(2.0f64.to_bits()) << 64),
    );
    process(&mut ctx, 0x2e616820);
    assert_eq!(
        read(&mut ctx, "q0"),
        lanes(&[0x3f80_0001, 2.0f32.to_bits()])
    );
}

#[test]
fn integer_conversions_handle_rounding_fixed_point_nan_and_symbolic_values() {
    let mut ctx = context();
    write(&mut ctx, "w1", (-123i32) as u32);
    process(&mut ctx, 0x1e220020);
    assert_eq!(read(&mut ctx, "s0"), (-123.0f32).to_bits().into());
    write(&mut ctx, "x1", 100u64);
    process(&mut ctx, 0x9e43f420);
    assert_eq!(read(&mut ctx, "d0"), 12.5f64.to_bits().into());
    for (word, expected) in [
        (0x1e380020, 1u32),
        (0x1e240020, 2),
        (0x1e300020, 1),
        (0x1e280020, 2),
        (0x1e200020, 2),
    ] {
        write(&mut ctx, "s1", 1.5f32.to_bits());
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "x0"), expected.into());
    }
    write(&mut ctx, "d1", 12.5f64.to_bits());
    process(&mut ctx, 0x9e59f820);
    assert_eq!(read(&mut ctx, "x0"), 50u32.into());
    write(&mut ctx, "s1", f32::NAN.to_bits());
    process(&mut ctx, 0x1e380020);
    assert_eq!(read(&mut ctx, "w0"), 0u32.into());
    assert_ne!(read(&mut ctx, "fpsr") & BigUint::from(1u32), 0u32.into());
    write(&mut ctx, "s1", 2.5f32.to_bits());
    let source = ctx.register("s1").unwrap();
    let variable = ctx.symbolize_register(&source, "float".into()).unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    process(&mut ctx, 0x1e200020);
    let dst = ctx.register("w0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    ctx.set_concrete_variable_value(&variable, (-2.5f32).to_bits().into())
        .unwrap();
    assert_eq!(result.evaluate(), ((-2i32) as u32).into());
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
}

#[test]
fn integral_rounding_respects_symbolic_fpcr_and_exact_flag() {
    let mut ctx = context();
    write(&mut ctx, "s1", 1.25f32.to_bits());
    let control = ctx.register("fpcr").unwrap();
    let variable = ctx.symbolize_register(&control, "round".into()).unwrap();
    process(&mut ctx, 0x1e27c020);
    let dst = ctx.register("s0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    assert_eq!(result.evaluate(), 1.0f32.to_bits().into());
    ctx.set_concrete_variable_value(&variable, (1u32 << 22).into())
        .unwrap();
    assert_eq!(result.evaluate(), 2.0f32.to_bits().into());
    write(&mut ctx, "d1", (-2.75f64).to_bits());
    write(&mut ctx, "fpsr", 0u32);
    process(&mut ctx, 0x1e674020);
    assert_eq!(read(&mut ctx, "d0"), (-2.0f64).to_bits().into());
    assert_eq!(read(&mut ctx, "fpsr"), 16u32.into());
}

#[test]
fn bfloat_conversion_rounds_ties_and_preserves_symbolic_values() {
    let mut ctx = context();
    write(&mut ctx, "s1", 0x3f808000u32);
    let input = ctx.register("s1").unwrap();
    let variable = ctx.symbolize_register(&input, "bfinput".into()).unwrap();
    process(&mut ctx, 0x1e634020);
    let dst = ctx.register("h0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    assert_eq!(result.evaluate(), 0x3f80u32.into());
    ctx.set_concrete_variable_value(&variable, 0x3f818000u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0x3f82u32.into());
    write(
        &mut ctx,
        "q1",
        lanes(&[
            1.0f32.to_bits(),
            2.0f32.to_bits(),
            3.0f32.to_bits(),
            4.0f32.to_bits(),
        ]),
    );
    process(&mut ctx, 0x0ea16820);
    assert_eq!(read(&mut ctx, "q0"), 0x4080_4040_4000_3f80u64.into());
    process(&mut ctx, 0x4ea16820);
    assert_eq!(
        read(&mut ctx, "q0"),
        0x4080_4040_4000_3f80_4080_4040_4000_3f80u128.into()
    );
}

#[test]
fn bounded_integral_rounding_reports_invalid_instead_of_saturating_to_positive_maximum() {
    for (word, name, input, expected, flags) in [
        (0x1e28c020, "s1", 2.5f64, (2.0f32).to_bits() as u64, 16u32),
        (
            0x1e28c020,
            "s1",
            2147483648.0,
            (-2147483648.0f32).to_bits() as u64,
            1,
        ),
        (
            0x1e28c020,
            "s1",
            f64::NAN,
            (-2147483648.0f32).to_bits() as u64,
            1,
        ),
        (0x1e684020, "d1", (-2.75f64), (-2.0f64).to_bits(), 16),
    ] {
        let mut ctx = context();
        write(
            &mut ctx,
            name,
            if name == "s1" {
                (input as f32).to_bits() as u64
            } else {
                input.to_bits()
            },
        );
        process(&mut ctx, word);
        assert_eq!(
            read(&mut ctx, if name == "s1" { "s0" } else { "d0" }),
            expected.into()
        );
        assert_eq!(read(&mut ctx, "fpsr"), flags.into());
    }
}

#[test]
fn bfloat_dot_matrix_and_long_accumulation_use_architectural_lane_order() {
    let mut ctx = context();
    let source = BigUint::from_bytes_le(
        &[
            0x3f80u16, 0x4000, 0x4040, 0x4080, 0x40a0, 0x40c0, 0x40e0, 0x4100,
        ]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>(),
    );
    let other = BigUint::from_bytes_le(
        &[0x4000u16; 8]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    for (word, expected) in [
        (0x6e42fc20, [6.0f32, 14.0, 22.0, 30.0]),
        (0x6e42ec20, [20.0, 20.0, 52.0, 52.0]),
        (0x2ec2fc20, [2.0, 6.0, 10.0, 14.0]),
        (0x6ec2fc20, [4.0, 8.0, 12.0, 16.0]),
    ] {
        write(&mut ctx, "q0", 0u32);
        write(&mut ctx, "q1", source.clone());
        write(&mut ctx, "q2", other.clone());
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "q0"), lanes(&expected.map(f32::to_bits)));
    }
}

#[test]
fn bfloat_dot_selects_round_to_odd_or_extended_rounding_without_fpsr_exceptions() {
    let mut ctx = context();
    write(&mut ctx, "q0", lanes(&[1.0f32.to_bits(); 4]));
    write(&mut ctx, "q1", lanes(&[0x00003300; 4]));
    write(&mut ctx, "q2", lanes(&[0x00003f80; 4]));
    let control = ctx.register("fpcr").unwrap();
    let variable = ctx.symbolize_register(&control, "bfmode".into()).unwrap();
    process(&mut ctx, 0x6e42fc20);
    assert_eq!(read(&mut ctx, "q0"), lanes(&[0x3f800001; 4]));
    assert_eq!(read(&mut ctx, "fpsr"), 0u32.into());
    let dst = ctx.register("q0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    ctx.set_concrete_variable_value(&variable, (1u32 << 13).into())
        .unwrap();
    assert_eq!(result.evaluate(), lanes(&[1.0f32.to_bits(); 4]));
}
