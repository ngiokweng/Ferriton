//! Encoded AFP regressions derived from Arm FPProcessNaNs and FPRoundBase pseudocode.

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

fn read(ctx: &mut ArmContext, name: &str) -> BigUint {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
}

fn execute(ctx: &mut ArmContext, word: u32) {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap_or_else(|e| {
            panic!("{word:08x} {}: {e}", instruction.borrow().disassembly())
        }),
        ExecutionFault::NoFault
    );
}

fn pack(values: &[u32]) -> BigUint {
    values
        .iter()
        .enumerate()
        .fold(BigUint::default(), |v, (i, x)| {
            v | (BigUint::from(*x) << (i * 32))
        })
}

#[test]
fn nan_priority_and_default_sign_follow_symbolic_fpcr_in_every_precision() {
    for (word, prefix, bits, fraction, infinity) in [
        (0x1ee22820, "h", 16, 10, 0x7c00u64),
        (0x1e222820, "s", 32, 23, 0x7f800000),
        (0x1e622820, "d", 64, 52, 0x7ff0000000000000),
    ] {
        let quiet = 1 << (fraction - 1);
        let qnan = infinity | quiet | 0x11;
        let snan = (1 << (bits - 1)) | infinity | 0x22;
        let mut ctx = context();
        write(&mut ctx, &format!("{prefix}1"), qnan);
        write(&mut ctx, &format!("{prefix}2"), snan);
        let control = ctx.register("fpcr").unwrap();
        let variable = ctx.symbolize_register(&control, "control".into()).unwrap();
        ctx.set_register_taint(&control, true).unwrap();
        execute(&mut ctx, word);
        let dst = ctx.register(&format!("{prefix}0")).unwrap();
        let result = ctx.register_ast(&dst).unwrap();
        let flags = ctx.register_ast(&ctx.register("fpsr").unwrap()).unwrap();
        assert!(result.is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
        for (fpcr, expected) in [
            (0, snan | quiet),
            (2, qnan),
            (1 << 25, infinity | quiet),
            ((1 << 25) | 2, (1 << (bits - 1)) | infinity | quiet),
        ] {
            ctx.set_concrete_variable_value(&variable, BigUint::from(fpcr as u32))
                .unwrap();
            assert_eq!(result.evaluate(), BigUint::from(expected));
            assert_eq!(flags.evaluate(), BigUint::from(1u32));
        }
    }
}

#[test]
fn fused_nan_register_order_and_zero_infinity_exception_change_with_ah() {
    for (word, prefix, bits, fraction, infinity, one) in [
        (0x1fc20c20, "h", 16, 10, 0x7c00u64, 0x3c00),
        (0x1f020c20, "s", 32, 23, 0x7f800000, 0x3f800000),
        (
            0x1f420c20,
            "d",
            64,
            52,
            0x7ff0000000000000,
            0x3ff0000000000000,
        ),
    ] {
        let quiet = 1 << (fraction - 1);
        let q1 = infinity | quiet | 0x11;
        let s2 = (1 << (bits - 1)) | infinity | 0x22;
        let q3 = (1 << (bits - 1)) | infinity | quiet | 0x33;
        for (a, b, c, legacy, alternate, invalid_legacy, invalid_alt) in [
            (q1, one, s2, s2 | quiet, q1, 1u32, 1u32),
            (one, q1, s2, s2 | quiet, q1, 1, 1),
            (q1, s2, q3, s2 | quiet, q1, 1, 1),
            (q1, q3, s2, s2 | quiet, q1, 1, 1),
            (one, one, q3, q3, q3, 0, 0),
            (0, infinity, q3, infinity | quiet, q3, 1, 0),
        ] {
            for ah in [false, true] {
                let mut ctx = context();
                for (index, value) in [(1, a), (2, b), (3, c)] {
                    write(&mut ctx, &format!("{prefix}{index}"), value);
                }
                write(&mut ctx, "fpcr", if ah { 2u32 } else { 0 });
                execute(&mut ctx, word);
                assert_eq!(
                    read(&mut ctx, &format!("{prefix}0")),
                    BigUint::from(if ah { alternate } else { legacy })
                );
                assert_eq!(
                    read(&mut ctx, "fpsr"),
                    BigUint::from(if ah { invalid_alt } else { invalid_legacy })
                );
            }
        }
    }
}

#[test]
fn absolute_and_negation_keep_nan_payloads_and_fpcr_dependencies() {
    for (abs_word, neg_word, prefix, bits, infinity, fraction) in [
        (0x1ee0c020, 0x1ee14020, "h", 16, 0x7c00u64, 10),
        (0x1e20c020, 0x1e214020, "s", 32, 0x7f800000, 23),
        (0x1e60c020, 0x1e614020, "d", 64, 0x7ff0000000000000, 52),
    ] {
        let sign = 1u64 << (bits - 1);
        for (word, absolute) in [(abs_word, true), (neg_word, false)] {
            for value in [
                infinity | 0x13,
                sign | infinity | (1 << (fraction - 1)) | 0x31,
                sign | 7,
            ] {
                let mut ctx = context();
                write(&mut ctx, &format!("{prefix}1"), value);
                write(&mut ctx, "fpsr", 0x92u32);
                let control = ctx.register("fpcr").unwrap();
                let variable = ctx.symbolize_register(&control, "control".into()).unwrap();
                ctx.set_register_taint(&control, true).unwrap();
                execute(&mut ctx, word);
                let dst = ctx.register(&format!("{prefix}0")).unwrap();
                let result = ctx.register_ast(&dst).unwrap();
                assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
                for fpcr in [0u32, 2] {
                    ctx.set_concrete_variable_value(&variable, fpcr.into())
                        .unwrap();
                    let nan = value & !sign > infinity;
                    let expected = if fpcr == 2 && nan {
                        value
                    } else if absolute {
                        value & !sign
                    } else {
                        value ^ sign
                    };
                    assert_eq!(result.evaluate(), BigUint::from(expected));
                }
                assert_eq!(read(&mut ctx, "fpsr"), 0x92u32.into());
            }
        }
    }
}

#[test]
fn vector_unary_and_predication_preserve_alternate_nan_signs() {
    let values = [0xff800013, 0xffc00031, 0x80000007, 0x3f800000];
    for (word, scalable, absolute) in [
        (0x4ea0f820, false, true),
        (0x6ea0f820, false, false),
        (0x049ca020, true, true),
        (0x049da020, true, false),
    ] {
        let mut ctx = context();
        let destination = if scalable { "z0" } else { "q0" };
        let source = if scalable { "z1" } else { "q1" };
        write(&mut ctx, source, pack(&values));
        write(&mut ctx, destination, pack(&[11, 22, 33, 44]));
        write(&mut ctx, "fpcr", 2u32);
        write(&mut ctx, "p0", 0x111u32);
        execute(&mut ctx, word);
        assert_eq!(
            read(&mut ctx, destination),
            pack(&[
                values[0],
                values[1],
                7,
                if scalable {
                    44
                } else if absolute {
                    values[3]
                } else {
                    values[3] ^ 0x80000000
                },
            ])
        );
        assert_eq!(read(&mut ctx, "fpsr"), 0u32.into());
    }
}

#[test]
fn denormal_events_follow_operation_specific_nan_and_zero_guards() {
    for (word, a, b, c, expected, flags) in [
        (0x1e222820, 2u32, 0x3f800000u32, 0u32, 0x3f800000u64, 144u32),
        (0x1e222820, 2, 0x7fc00031, 0, 0x7fc00031, 0),
        (0x1e220820, 2, 0x7f800000, 0, 0x7f800000, 128),
        (0x1e221820, 2, 0, 0, 0x7f800000, 2),
        (0x1e221820, 2, 0x7f800000, 0, 0, 128),
        (0x1e21c020, 2, 0, 0, (53u64 << 23), 128),
        (0x1e21c020, 0x80000002, 0, 0, 0xffc00000, 1),
        (0x1e22c020, 2, 0, 0, (875u64 << 52), 128),
        (0x1f020c20, 0, 0x7f800000, 2, 0xffc00000, 1),
        (0x1f020c20, 2, 0x7f800000, 0, 0x7f800000, 128),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", a);
        write(&mut ctx, "s2", b);
        write(&mut ctx, "s3", c);
        write(&mut ctx, "fpcr", 2u32);
        execute(&mut ctx, word);
        let name = if word == 0x1e22c020 { "d0" } else { "s0" };
        assert_eq!(read(&mut ctx, name), BigUint::from(expected), "{word:08x}");
        assert_eq!(read(&mut ctx, "fpsr"), BigUint::from(flags), "{word:08x}");
    }
}

#[test]
fn comparison_uses_fiz_and_ah_instead_of_flushing_ah_inputs_with_fz() {
    for (control, nzcv, flags) in [
        (1u32 << 24, 6u32, 128u32),
        (2 | (1 << 24), 2, 128),
        (1, 6, 0),
        (3 | (1 << 24), 6, 0),
        (0, 2, 0),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", 2u32);
        write(&mut ctx, "s2", 0u32);
        write(&mut ctx, "fpcr", control);
        execute(&mut ctx, 0x1e222020);
        let mut observed = 0u32;
        for (name, bit) in [("n", 3), ("z", 2), ("c", 1), ("v", 0)] {
            observed |= read(&mut ctx, name).iter_u32_digits().next().unwrap_or(0) << bit;
        }
        assert_eq!(observed, nzcv);
        assert_eq!(read(&mut ctx, "fpsr"), BigUint::from(flags));
    }
}

#[test]
fn alternate_minmax_returns_operand_two_but_number_variants_propagate_nans() {
    for (word, a, b, expected, flags) in [
        (
            0x1e225820,
            0x7fc00011u32,
            0x3f800000u32,
            0x3f800000u32,
            1u32,
        ),
        (0x1e224820, 0x3f800000, 0xff800022, 0xff800022, 1),
        (0x1e225820, 0x7fc00011, 0xff800022, 0xff800022, 1),
        (0x1e225820, 0x80000000, 0, 0, 0),
        (0x1e224820, 0, 0x80000000, 0x80000000, 0),
        (0x1e225820, 0x80000000, 0x3f800000, 0x80000000, 0),
        (0x1e227820, 0x7fc00011, 0xff800022, 0x7fc00011, 1),
        (0x1e226820, 0x7fc00011, 0x3f800000, 0x3f800000, 0),
        (0x1e227820, 0x80000000, 0, 0x80000000, 0),
        (0x1e226820, 0, 0x80000000, 0, 0),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", a);
        write(&mut ctx, "s2", b);
        write(&mut ctx, "fpcr", 2u32 | (1 << 25));
        execute(&mut ctx, word);
        // DN affects numeric propagation; plain AH min/max bypasses FPProcessNaN.
        let expected = if word == 0x1e227820 && a == 0x7fc00011 {
            0xffc00000
        } else {
            expected
        };
        assert_eq!(read(&mut ctx, "s0"), BigUint::from(expected));
        assert_eq!(read(&mut ctx, "fpsr"), BigUint::from(flags));
    }
}

#[test]
fn minmax_number_variants_round_denormals_and_plain_ah_variants_preserve_them() {
    for (word, expected, flags) in [(0x1e225820, 2u32, 128u32), (0x1e227820, 0, 152)] {
        let mut ctx = context();
        write(&mut ctx, "s1", 2u32);
        write(&mut ctx, "s2", 0x3f800000u32);
        write(&mut ctx, "fpcr", 2u32 | (1 << 24));
        execute(&mut ctx, word);
        assert_eq!(read(&mut ctx, "s0"), BigUint::from(expected));
        assert_eq!(read(&mut ctx, "fpsr"), BigUint::from(flags));
    }
}

#[test]
fn underflow_tests_unconstrained_rounding_before_constrained_subnormal_rounding() {
    for (word, prefix, bits, fraction, bias) in [
        (0x1fc20c20, "h", 16, 10, 15u64),
        (0x1f020c20, "s", 32, 23, 127),
        (0x1f420c20, "d", 64, 52, 1023),
    ] {
        let minimum_normal = 1u64 << fraction;
        for rounding in 0..4u32 {
            for flush in [false, true] {
                for ah in [false, true] {
                    let mut ctx = context();
                    write(&mut ctx, &format!("{prefix}1"), (1u64 << (bits - 1)) | 1);
                    write(&mut ctx, &format!("{prefix}2"), (bias - 2) << fraction);
                    write(&mut ctx, &format!("{prefix}3"), minimum_normal);
                    let fz = 1u32 << if bits == 16 { 19 } else { 24 };
                    write(
                        &mut ctx,
                        "fpcr",
                        (rounding << 22) | if ah { 2 } else { 0 } | if flush { fz } else { 0 },
                    );
                    execute(&mut ctx, word);
                    // Legacy FZ, and FZ16 in either mode, flush the small multiplicand.
                    let flushed_input = flush && (bits == 16 || !ah);
                    let flushed_result = flush && !flushed_input && (!ah || rounding >= 2);
                    let expected = if flushed_result {
                        0
                    } else if flushed_input || rounding < 2 {
                        minimum_normal
                    } else {
                        minimum_normal - 1
                    };
                    let underflow = !flushed_input && (!ah || rounding >= 2);
                    let flags = if flushed_input {
                        if bits == 16 { 0 } else { 128 }
                    } else {
                        16 | if underflow { 8 } else { 0 } | if ah && bits != 16 { 128 } else { 0 }
                    };
                    assert_eq!(
                        read(&mut ctx, &format!("{prefix}0")),
                        BigUint::from(expected),
                        "{prefix} mode={rounding} ah={ah} fz={flush}"
                    );
                    assert_eq!(
                        read(&mut ctx, "fpsr"),
                        BigUint::from(flags as u32),
                        "{prefix} mode={rounding} ah={ah} fz={flush}"
                    );
                }
            }
        }
    }
    // Here subnormal rounding produces min-normal, but unconstrained rounding stays tiny.
    for flush in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "s1", 0x00800000u32);
        write(&mut ctx, "s2", 0x3f7fffffu32);
        write(&mut ctx, "fpcr", 2u32 | if flush { 1 << 24 } else { 0 });
        execute(&mut ctx, 0x1e220820);
        assert_eq!(
            read(&mut ctx, "s0"),
            BigUint::from(if flush { 0u32 } else { 0x00800000 })
        );
        assert_eq!(read(&mut ctx, "fpsr"), 24u32.into());
    }
}

#[test]
fn reciprocal_steps_use_ah_flush_rounding_and_suppress_all_fp_events() {
    for (word, expected_special, expected_finite) in [
        (0x5e22fc20, 0x40000000u32, 0x40000000u32),
        (0x5ea2fc20, 0x3fc00000, 0x3fc00000),
    ] {
        for (a, b, expected) in [
            (1u32, 0x7f800000u32, expected_special),
            (0x7f800011, 0x3f800000, 0x7fc00011),
            (0x7fc00011, 0xff800022, 0x7fc00011),
            (1, 0x3f800000, expected_finite),
        ] {
            let mut ctx = context();
            write(&mut ctx, "s1", a);
            write(&mut ctx, "s2", b);
            write(&mut ctx, "fpcr", 2u32 | (2 << 22));
            write(&mut ctx, "fpsr", 0x80u32);
            execute(&mut ctx, word);
            assert_eq!(read(&mut ctx, "s0"), BigUint::from(expected));
            assert_eq!(read(&mut ctx, "fpsr"), 0x80u32.into());
        }
    }
}

#[test]
fn alternate_estimates_flush_inputs_and_outputs_without_exception_events() {
    for (word, source, expected) in [
        (0x5ea1d820, 1u32, 0x7f800000u32),
        (0x5ea1d820, 0x7e800000, 0),
        (0x5ea1d820, 0xff800011, 0xffc00011),
        (0x7ea1d820, 0x80000001, 0xff800000),
        (0x7ea1d820, 0xbf800000, 0xffc00000),
        (0x7ea1d820, 0x7f800011, 0x7fc00011),
        (0x5ea1f820, 0x7f800011, 0x7fc00011),
        (0x5ea1f820, 1, 0x7f000000),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", source);
        write(&mut ctx, "fpcr", 2u32 | (3 << 22));
        write(&mut ctx, "fpsr", 0x90u32);
        execute(&mut ctx, word);
        assert_eq!(read(&mut ctx, "s0"), BigUint::from(expected), "{word:08x}");
        assert_eq!(read(&mut ctx, "fpsr"), 0x90u32.into());
    }
}

#[test]
fn multiply_extended_recognizes_zero_after_input_flushing_and_retains_idc() {
    for (control, expected, flags) in [
        (1u32 << 24, 0xc0000000u32, 128u32),
        (1, 0xc0000000, 0),
        (2, 0xff800000, 128),
        (3, 0xc0000000, 0),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", 0x80000001u32);
        write(&mut ctx, "s2", 0x7f800000u32);
        write(&mut ctx, "fpcr", control);
        execute(&mut ctx, 0x5e22dc20);
        assert_eq!(read(&mut ctx, "s0"), BigUint::from(expected));
        assert_eq!(read(&mut ctx, "fpsr"), BigUint::from(flags));
    }
}

#[test]
fn bfloat_alternative_conversion_fma_and_standard_dot_flush_and_use_nan_sign() {
    for (word, a, b, expected) in [
        (0x1e634020, 0x00000001u32, 0u32, 0u32),
        (0x1e634020, 0x7f800011, 0, 0x7fc0),
        (0x2ec2fc20, 0x00000001, 0x00007f80, 0xffc00000),
        (0x6e42fc20, 0x00007fc1, 0x00003f80, 0xffc00000),
    ] {
        let mut ctx = context();
        let scalar = word == 0x1e634020;
        write(
            &mut ctx,
            if scalar { "s1" } else { "q1" },
            if scalar {
                BigUint::from(a)
            } else {
                pack(&[a; 4])
            },
        );
        write(&mut ctx, "q2", pack(&[b; 4]));
        write(&mut ctx, "fpcr", 2u32 | (2 << 22));
        write(&mut ctx, "fpsr", 0x10u32);
        execute(&mut ctx, word);
        assert_eq!(
            read(&mut ctx, "q0"),
            if scalar {
                BigUint::from(expected)
            } else {
                pack(&[expected; 4])
            }
        );
        assert_eq!(read(&mut ctx, "fpsr"), 0x10u32.into());
    }
}

#[test]
fn scalable_minmax_reevaluates_symbolic_ah_and_predicates_with_taint() {
    let mut ctx = context();
    ctx.set_sve_vector_length(384).unwrap();
    let old = [0x7fc00011, 0x80000000, 2, 0x7f800011].repeat(3);
    let rhs = [0x3f800000, 0, 0x3f800000, 0xffc00022].repeat(3);
    write(&mut ctx, "z0", pack(&old));
    write(&mut ctx, "z1", pack(&rhs));
    let control = ctx.register("fpcr").unwrap();
    let predicate = ctx.register("p0").unwrap();
    let cv = ctx.symbolize_register(&control, "control".into()).unwrap();
    let pv = ctx
        .symbolize_register(&predicate, "predicate".into())
        .unwrap();
    ctx.set_register_taint(&predicate, true).unwrap();
    execute(&mut ctx, 0x65878020);
    let dst = ctx.register("z0").unwrap();
    let fpsr = ctx.register("fpsr").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    let events = ctx.register_ast(&fpsr).unwrap();
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&fpsr));
    for (control, active_values, lane_flags) in [
        (
            0u32,
            [0x7fc00011u32, 0x80000000, 2, 0x7fc00011],
            [0u32, 0, 0, 1],
        ),
        (2, [0x3f800000, 0, 2, 0xffc00022], [1, 0, 128, 1]),
        (
            2 | (1 << 24),
            [0x3f800000, 0, 2, 0xffc00022],
            [1, 0, 128, 1],
        ),
        (3, [0x3f800000, 0, 0, 0xffc00022], [1, 0, 0, 1]),
    ] {
        ctx.set_concrete_variable_value(&cv, control.into())
            .unwrap();
        for mask in [0u64, 0x111, 0x111111111111] {
            ctx.set_concrete_variable_value(&pv, mask.into()).unwrap();
            let expected = (0..12)
                .map(|lane| {
                    if mask & (1 << (4 * lane)) != 0 {
                        active_values[lane % 4]
                    } else {
                        old[lane]
                    }
                })
                .collect::<Vec<_>>();
            let flags = (0..12)
                .filter(|lane| mask & (1 << (4 * lane)) != 0)
                .fold(0, |flags, lane| flags | lane_flags[lane % 4]);
            assert_eq!(result.evaluate(), pack(&expected));
            assert_eq!(events.evaluate(), BigUint::from(flags));
        }
    }
}

#[test]
fn ah_flush_of_exact_subnormal_result_sets_underflow_and_inexact() {
    for (control, expected, flags) in [
        (1u32 << 24, 0u32, 8u32),
        (2 | (1 << 24), 0, 24),
        (0, 0x00400000, 0),
        (2, 0x00400000, 0),
    ] {
        let mut ctx = context();
        write(&mut ctx, "s1", 0x00800000u32);
        write(&mut ctx, "s2", 0x3f000000u32);
        write(&mut ctx, "fpcr", control);
        execute(&mut ctx, 0x1e220820);
        assert_eq!(read(&mut ctx, "s0"), BigUint::from(expected));
        assert_eq!(read(&mut ctx, "fpsr"), BigUint::from(flags));
    }
}
