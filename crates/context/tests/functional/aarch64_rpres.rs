//! FEAT_RPRES tables, symbolic AH selection and scalar/SIMD/SVE execution forms.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn write(ctx: &mut ArmContext, name: &str, value: impl Into<BigUint>) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn process(ctx: &mut ArmContext, word: u32) {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap(),
        ExecutionFault::NoFault
    );
}

fn pack(values: &[u32]) -> BigUint {
    values
        .iter()
        .enumerate()
        .fold(0u32.into(), |result, (lane, value)| {
            result | (BigUint::from(*value) << (32 * lane))
        })
}

fn normal_reference(raw: u32, root: bool, increased: bool) -> u32 {
    let exponent = (raw >> 23) & 255;
    let fraction = raw & 0x7fffff;
    let precision = if increased { 12 } else { 8 };
    let index_bits = if increased { 11 } else { 8 };
    let significand = 0x800000 | fraction;
    let (estimate, result_exp) = if root {
        let scaled = u64::from(significand >> (23 - index_bits + (exponent & 1)));
        let denominator = if scaled < 1 << index_bits {
            2 * scaled + 1
        } else {
            2 * ((scaled & !1) + 1)
        };
        // This is Arm's bounded walk, independent of the AST binary search.
        let mut b = if increased { 8192 } else { 512 };
        let bound = 1u64 << if increased { 39 } else { 28 };
        while denominator * (b + 1) * (b + 1) < bound {
            b += 1;
        }
        (b.div_ceil(2), (380 - exponent) / 2)
    } else {
        let scaled = u64::from(significand >> (23 - index_bits));
        let b = (1u64 << if increased { 26 } else { 19 }) / (2 * scaled + 1);
        (b.div_ceil(2), 253 - exponent)
    };
    (raw & 0x80000000)
        | (result_exp << 23)
        | (((estimate as u32) - (1 << precision)) << (23 - precision))
}

#[test]
fn increased_estimates_cover_all_2048_reciprocal_and_3072_root_indices() {
    for root in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "fpcr", 2u32);
        write(&mut ctx, "fpsr", 0x91u32);
        write(&mut ctx, "s1", 0x3f800000u32);
        let variable = ctx
            .symbolize_register(&ctx.register("s1").unwrap(), "estimate-input".into())
            .unwrap();
        process(&mut ctx, if root { 0x7ea1d820 } else { 0x5ea1d820 });
        let result = ctx.register_ast(&ctx.register("s0").unwrap()).unwrap();
        let events = ctx.register_ast(&ctx.register("fpsr").unwrap()).unwrap();
        for index in if root { 1024..4096 } else { 2048..4096 } {
            let raw = if index < 2048 {
                0x3f800000 | ((index - 1024) << 13) | 0x321
            } else {
                0x3f000000 | ((index - 2048) << 12) | 0x321
            };
            ctx.set_concrete_variable_value(&variable, raw.into())
                .unwrap();
            assert_eq!(
                result.evaluate(),
                normal_reference(raw, root, true).into(),
                "{root}/{index}"
            );
            assert_eq!(events.evaluate(), 0x91u32.into());
        }
    }
}

#[test]
fn symbolic_ah_selects_precision_in_scalar_simd_and_scalable_forms() {
    for (word, root, lanes, destination, source) in [
        (0x5ea1d820, false, 1, "s0", "s1"),
        (0x7ea1d820, true, 1, "s0", "s1"),
        (0x4ea1d820, false, 4, "q0", "q1"),
        (0x6ea1d820, true, 4, "q0", "q1"),
        (0x658e3020, false, 12, "z0", "z1"),
        (0x658f3020, true, 12, "z0", "z1"),
    ] {
        let mut ctx = context();
        ctx.set_sve_vector_length(384).unwrap();
        let inputs = [0x3f800000u32, 0x3f000123, 0x40123456, 0x3eabcdef].repeat(3);
        write(&mut ctx, source, pack(&inputs[..lanes]));
        let fpcr = ctx.register("fpcr").unwrap();
        let control = ctx
            .symbolize_register(&fpcr, "estimate-control".into())
            .unwrap();
        ctx.set_register_taint(&fpcr, true).unwrap();
        process(&mut ctx, word);
        let dst = ctx.register(destination).unwrap();
        let result = ctx.register_ast(&dst).unwrap();
        assert!(result.is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
        for increased in [false, true] {
            for rounding in 0..4u32 {
                ctx.set_concrete_variable_value(
                    &control,
                    ((u32::from(increased) << 1) | (rounding << 22)).into(),
                )
                .unwrap();
                let expected = inputs[..lanes]
                    .iter()
                    .map(|raw| normal_reference(*raw, root, increased))
                    .collect::<Vec<_>>();
                assert_eq!(
                    result.evaluate(),
                    pack(&expected),
                    "{word:08x}/{increased}/{rounding}"
                );
            }
        }
    }
}

#[test]
fn ah_keeps_half_and_double_estimate_precision_at_eight_bits() {
    for (word, name, expected) in [
        (0x5ef9d820, "h", 0x3bfcu64),
        (0x7ef9d820, "h", 0x3bfc),
        (0x5ee1d820, "d", 0x3feff00000000000),
        (0x7ee1d820, "d", 0x3feff00000000000),
    ] {
        let mut ctx = context();
        write(
            &mut ctx,
            &format!("{name}1"),
            if name == "h" {
                0x3c00u64
            } else {
                0x3ff0000000000000
            },
        );
        write(&mut ctx, "fpcr", 2u32);
        process(&mut ctx, word);
        let dst = ctx.register(&format!("{name}0")).unwrap();
        assert_eq!(
            ctx.read_register(&dst, false).unwrap(),
            expected.into(),
            "{word:08x}"
        );
    }
}
