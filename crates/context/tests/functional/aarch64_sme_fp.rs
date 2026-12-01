//! SME floating outer-product grouping, independent masks and ZA exception behavior.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    execute(&mut ctx, 0xd503477f);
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

fn pack(bits: u32, values: &[u64]) -> BigUint {
    values
        .iter()
        .enumerate()
        .fold(BigUint::default(), |v, (i, x)| {
            v | (BigUint::from(*x) << (i as u32 * bits))
        })
}

fn execute(ctx: &mut ArmContext, word: u32) -> Rc<RefCell<Instruction>> {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap_or_else(|e| {
            panic!("{word:08x} {}: {e}", instruction.borrow().disassembly())
        }),
        ExecutionFault::NoFault
    );
    instruction
}

#[test]
fn same_precision_outer_products_force_default_nan_and_leave_fpsr_untouched() {
    for (word, bits, input, expected) in [
        (0x80822020, 32, 0x7f800011u64, 0x7fc00000u64),
        (0x80822030, 32, 0x7fc00011, 0x7fc00000),
        (0x80c22020, 64, 0x7ff0000000000011, 0x7ff8000000000000),
        (0x80c22030, 64, 0x7ff8000000000011, 0x7ff8000000000000),
    ] {
        for ah in [0u32, 2] {
            let mut ctx = context();
            let count = 128 / bits;
            write(&mut ctx, "p0", 1u32);
            write(&mut ctx, "p1", 1u32);
            write(&mut ctx, "z1", input);
            write(
                &mut ctx,
                "z2",
                if bits == 32 {
                    0x3f800000u64
                } else {
                    0x3ff0000000000000
                },
            );
            write(&mut ctx, "za_row0", pack(bits, &vec![0x33; count as usize]));
            write(&mut ctx, "fpcr", ah);
            write(&mut ctx, "fpsr", 0x98u32);
            let instruction = execute(&mut ctx, word);
            let expected = expected | if ah == 2 { 1 << (bits - 1) } else { 0 };
            let mut row = vec![0x33; count as usize];
            row[0] = expected;
            assert_eq!(read(&mut ctx, "za_row0"), pack(bits, &row));
            assert_eq!(read(&mut ctx, "fpsr"), 0x98u32.into());
            assert!(
                !instruction
                    .borrow()
                    .writes()
                    .entries_by_address()
                    .iter()
                    .any(|entry| entry.value().get_name() == "fpsr")
            );
            assert!(
                !ctx.is_register_tainted(&ctx.register("fpsr").unwrap())
                    .unwrap()
            );
        }
    }
}

#[test]
fn pair_products_round_before_adding_to_the_accumulator() {
    for (word, a, b, control, expected) in [
        (
            0x81a22020,
            [0x3c00u64, 0xbc00u64],
            [0x3c00u64, 0x3c00u64],
            0u32,
            0x4b800000u64,
        ),
        (
            0x81a22030,
            [0x3c00, 0xbc00],
            [0x3c00, 0x3c00],
            0,
            0x4b800000,
        ),
        (
            0x81822020,
            [0x3f80, 0xbf80],
            [0x3f80, 0x3f80],
            0,
            0x4b800000,
        ),
        (
            0x81822030,
            [0x3f80, 0xbf80],
            [0x3f80, 0x3f80],
            1 << 13,
            0x4b800000,
        ),
    ] {
        let mut ctx = context();
        write(&mut ctx, "p0", 5u32);
        write(&mut ctx, "p1", 5u32);
        write(&mut ctx, "z1", pack(16, &a));
        write(&mut ctx, "z2", pack(16, &b));
        write(&mut ctx, "za_row0", pack(32, &[0x4b800000, 11, 22, 33]));
        write(&mut ctx, "fpcr", control);
        execute(&mut ctx, word);
        assert_eq!(read(&mut ctx, "za_row0"), pack(32, &[expected, 11, 22, 33]));
    }
}

#[test]
fn fused_pair_cancellation_avoids_intermediate_rounding_and_overflow() {
    for (word, a, b, control, expected) in [
        (
            0x81a22020,
            [0x7bffu64, 0x7bffu64],
            [0x7bffu64, 0xfbffu64],
            0u32,
            0x3f800000u64,
        ),
        (
            0x81822020,
            [0x7f7f, 0x7f7f],
            [0x7f7f, 0xff7f],
            1 << 13,
            0x3f800000,
        ),
        (
            0x81822020,
            [0x7f7f, 0x7f7f],
            [0x7f7f, 0xff7f],
            0,
            0x7fc00000,
        ),
    ] {
        let mut ctx = context();
        write(&mut ctx, "fpsr", 0u32);
        write(&mut ctx, "p0", 5u32);
        write(&mut ctx, "p1", 5u32);
        write(&mut ctx, "z1", pack(16, &a));
        write(&mut ctx, "z2", pack(16, &b));
        write(&mut ctx, "za_row0", 0x3f800000u32);
        write(&mut ctx, "fpcr", control);
        execute(&mut ctx, word);
        assert_eq!(read(&mut ctx, "za_row0"), BigUint::from(expected));
        assert_eq!(read(&mut ctx, "fpsr"), 0u32.into());
    }
}

#[test]
fn pair_masks_zero_each_source_independently_and_skip_wholly_inactive_cells() {
    for (word, one, infinity) in [
        (0x81a22020, 0x3c00u64, 0x7c00u64),
        (0x81a22030, 0x3c00, 0x7c00),
        (0x81822020, 0x3f80, 0x7f80),
        (0x81822030, 0x3f80, 0x7f80),
    ] {
        let mut ctx = context();
        write(&mut ctx, "z1", pack(16, &[one, one]));
        write(&mut ctx, "z2", pack(16, &[one, infinity]));
        write(
            &mut ctx,
            "za_row0",
            pack(32, &[0x3f000000, 0xff800033, 22, 33]),
        );
        write(&mut ctx, "p1", 5u32);
        let predicate = ctx.register("p0").unwrap();
        let variable = ctx.symbolize_register(&predicate, "rows".into()).unwrap();
        ctx.set_register_taint(&predicate, true).unwrap();
        write(&mut ctx, "fpsr", 0x90u32);
        execute(&mut ctx, word);
        let row = ctx.register("za_row0").unwrap();
        let result = ctx.register_ast(&row).unwrap();
        assert!(result.is_symbolized());
        assert!(ctx.is_register_tainted(&row).unwrap());
        let signed_infinity = if word & 16 == 0 {
            0x7f800000
        } else {
            0xff800000
        };
        for (mask, expected) in [(0u32, 0x3f000000u64), (1, 0x7fc00000), (4, signed_infinity)] {
            ctx.set_concrete_variable_value(&variable, mask.into())
                .unwrap();
            assert_eq!(result.evaluate(), pack(32, &[expected, 0xff800033, 22, 33]));
        }
        assert_eq!(read(&mut ctx, "fpsr"), 0x90u32.into());
    }
}

#[test]
fn half_pair_outer_product_matches_exact_f64_reference_under_symbolic_inputs() {
    for subtract in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "p0", 5u32);
        write(&mut ctx, "p1", 5u32);
        let input = ctx.register("z1").unwrap();
        let variable = ctx.symbolize_register(&input, "half_pair".into()).unwrap();
        ctx.set_register_taint(&input, true).unwrap();
        write(&mut ctx, "z2", pack(16, &[0x3c01, 0x3bff]));
        write(&mut ctx, "za_row0", 0x3f000000u32);
        execute(&mut ctx, if subtract { 0x81a22030 } else { 0x81a22020 });
        let row = ctx.register("za_row0").unwrap();
        let result = ctx.register_ast(&row).unwrap();
        assert!(ctx.is_register_tainted(&row).unwrap());
        for (half, values) in [
            ([0x3c00u64, 0xbc00u64], [1.0f64, -1.0f64]),
            ([0x7bff, 0xfbff], [65504., -65504.]),
            ([0x0001, 0x03ff], [2f64.powi(-24), 1023. * 2f64.powi(-24)]),
            (
                [0x3555, 0xb155],
                [1365. * 2f64.powi(-12), -1365. * 2f64.powi(-13)],
            ),
        ] {
            ctx.set_concrete_variable_value(&variable, pack(16, &half))
                .unwrap();
            let dot =
                (values[0] * (1. + 2f64.powi(-10)) + values[1] * (1. - 2f64.powi(-11))) as f32;
            let expected = (0.5f32 + if subtract { -dot } else { dot }).to_bits();
            assert_eq!(result.evaluate(), BigUint::from(expected));
        }
    }
}
