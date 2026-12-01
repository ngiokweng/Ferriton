//! AFP NEP preserves each scalar instruction's specified upper-element source.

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
        ExecutionFault::NoFault,
        "{word:08x}"
    );
}
fn marked(tag: u32, bits: u32, low: u64) -> BigUint {
    let high = BigUint::from_bytes_le(&tag.to_le_bytes().repeat(4));
    ((high >> bits) << bits) | BigUint::from(low)
}

#[test]
fn binary_fma_and_comparison_merge_from_their_own_architectural_source() {
    for (word, bits, one, two, three, expected, source_index) in [
        (
            0x1ee22820, 16, 0x3c00u64, 0x4000u64, 0x4200u64, 0x4200u64, 1,
        ),
        (
            0x1e222820, 32, 0x3f800000, 0x40000000, 0x40400000, 0x40400000, 1,
        ),
        (
            0x1e622820,
            64,
            0x3ff0000000000000,
            0x4000000000000000,
            0x4008000000000000,
            0x4008000000000000,
            1,
        ),
        (
            0x1f020c20, 32, 0x3f800000, 0x40000000, 0x40400000, 0x40a00000, 3,
        ),
        (
            0x1f428c20,
            64,
            0x3ff0000000000000,
            0x4000000000000000,
            0x4008000000000000,
            0x3ff0000000000000,
            3,
        ),
        (
            0x7ea2e420,
            32,
            0x40000000,
            0x3f800000,
            0,
            u32::MAX as u64,
            2,
        ),
        (
            0x7e62ec20,
            64,
            0x4000000000000000,
            0x3ff0000000000000,
            0,
            u64::MAX,
            2,
        ),
    ] {
        let mut ctx = context();
        let values = [
            marked(0x11111111, bits, one),
            marked(0x22222222, bits, two),
            marked(0x33333333, bits, three),
        ];
        for (i, value) in values.iter().enumerate() {
            write(&mut ctx, &format!("q{}", i + 1), value.clone());
        }
        write(&mut ctx, "q0", marked(0xdddddddd, bits, 0));
        let control = ctx.register("fpcr").unwrap();
        let variable = ctx.symbolize_register(&control, "control".into()).unwrap();
        execute(&mut ctx, word);
        let result = ctx.register_ast(&ctx.register("q0").unwrap()).unwrap();
        for mode in [0u32, 2, 4, 6] {
            ctx.set_concrete_variable_value(&variable, mode.into())
                .unwrap();
            let upper = if mode & 4 != 0 {
                (&values[source_index - 1] >> bits) << bits
            } else {
                BigUint::default()
            };
            assert_eq!(
                result.evaluate(),
                upper | BigUint::from(expected),
                "{word:08x} {mode}"
            );
        }
    }
}

#[test]
fn unary_conversions_and_rounding_preserve_old_destination_elements() {
    for (word, source, input, bits, expected) in [
        (0x1e20c020, "s1", 0xbf800000u64, 32, 0x3f800000u64),
        (0x1e214020, "s1", 0xbf800000, 32, 0x3f800000),
        (0x1e21c020, "s1", 0x40800000, 32, 0x40000000),
        (0x1e624020, "d1", 0x3ff8000000000000, 32, 0x3fc00000),
        (0x7e616820, "d1", 0x3ff8000000000000, 32, 0x3fc00000),
        (0x1e220020, "w1", 3, 32, 0x40400000),
        (0x5e21d820, "s1", 3, 32, 0x40400000),
        (0x5ea1b820, "s1", 0x40600000, 32, 3),
        (0x1e244020, "s1", 0x40600000, 32, 0x40800000),
        (0x1e684020, "d1", 0x400c000000000000, 64, 0x4008000000000000),
        (0x1e634020, "s1", 0x3fc00000, 16, 0x3fc0),
    ] {
        let mut ctx = context();
        let old = marked(0xa5a55a5a, bits, 0x11);
        write(&mut ctx, "q0", old.clone());
        write(&mut ctx, source, input);
        write(&mut ctx, "fpcr", 4u32);
        execute(&mut ctx, word);
        assert_eq!(
            read(&mut ctx, "q0"),
            ((old >> bits) << bits) | BigUint::from(expected),
            "{word:08x}"
        );
    }
}

#[test]
fn indexed_accumulate_merges_old_destination_and_preserves_symbolic_upper_bits() {
    let mut ctx = context();
    let old = marked(0xaaaaaaaa, 32, 0x3f800000);
    write(&mut ctx, "q0", old);
    write(&mut ctx, "s1", 0x40000000u32);
    write(&mut ctx, "q2", BigUint::from(0x40400000u32) << 32);
    write(&mut ctx, "fpcr", 4u32);
    let dst = ctx.register("q0").unwrap();
    let variable = ctx.symbolize_register(&dst, "accumulator".into()).unwrap();
    ctx.set_register_taint(&dst, true).unwrap();
    execute(&mut ctx, 0x5fa21020);
    let result = ctx.register_ast(&dst).unwrap();
    assert!(ctx.is_register_tainted(&dst).unwrap());
    for tag in [0x12345678, 0xdeadbeef] {
        let changed = marked(tag, 32, 0x3f800000);
        ctx.set_concrete_variable_value(&variable, changed.clone())
            .unwrap();
        assert_eq!(
            result.evaluate(),
            ((changed >> 32) << 32) | BigUint::from(0x40e00000u32)
        );
    }
}

#[test]
fn merge_only_taint_does_not_taint_fp_exceptions_and_streaming_suppresses_nep() {
    let mut ctx = context();
    let old = marked(0xdeadbeef, 32, 0);
    write(&mut ctx, "q0", old.clone());
    write(&mut ctx, "s1", 0xbf800000u32);
    write(&mut ctx, "fpcr", 4u32);
    let dst = ctx.register("q0").unwrap();
    ctx.set_register_taint(&dst, true).unwrap();
    let mode = ctx.register("svcr").unwrap();
    let variable = ctx.symbolize_register(&mode, "streaming".into()).unwrap();
    execute(&mut ctx, 0x1e20c020);
    let result = ctx.register_ast(&dst).unwrap();
    assert!(ctx.is_register_tainted(&dst).unwrap());
    for (svcr, merged) in [(0u32, true), (1, false), (2, true), (3, false)] {
        ctx.set_concrete_variable_value(&variable, svcr.into())
            .unwrap();
        let upper = if merged {
            (&old >> 32) << 32
        } else {
            BigUint::default()
        };
        assert_eq!(result.evaluate(), upper | BigUint::from(0x3f800000u32));
    }
    let fpsr = ctx.register("fpsr").unwrap();
    assert!(!ctx.is_register_tainted(&fpsr).unwrap());
    assert_eq!(read(&mut ctx, "fpsr"), 0u32.into());
}

#[test]
fn pairwise_zero_compare_moves_selection_and_gpr_results_keep_their_write_widths() {
    for (word, expected) in [
        (0x7e30d820, 0x40400000u32),
        (0x5ea0d820, 0),
        (0x1e204020, 0x3f800000),
        (0x1e220c20, 0x3f800000),
    ] {
        let mut ctx = context();
        write(&mut ctx, "q0", u128::MAX);
        write(&mut ctx, "q1", marked(0xcccccccc, 64, 0x400000003f800000));
        write(&mut ctx, "s2", 0x40800000u32);
        write(&mut ctx, "fpcr", 4u32);
        write(&mut ctx, "z", 1u32);
        execute(&mut ctx, word);
        assert_eq!(read(&mut ctx, "q0"), BigUint::from(expected), "{word:08x}");
    }
    let mut ctx = context();
    write(&mut ctx, "x0", u64::MAX);
    write(&mut ctx, "s1", 0x40600000u32);
    write(&mut ctx, "fpcr", 4u32);
    execute(&mut ctx, 0x1e380020);
    assert_eq!(read(&mut ctx, "x0"), 3u32.into());
}
