//! SVE pairwise FP, exponent extraction and odd conversion encoding regressions.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context(vl: u32) -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c.set_sve_vector_length(vl).unwrap();
    c
}
fn write(c: &mut ArmContext, name: &str, value: BigUint) {
    c.write_register(&c.register(name).unwrap(), &value, false)
        .unwrap();
}
fn read(c: &mut ArmContext, name: &str) -> BigUint {
    c.read_register(&c.register(name).unwrap(), false).unwrap()
}
fn pack(bits: u32, values: &[u64]) -> BigUint {
    values.iter().enumerate().fold(0u32.into(), |v, (i, x)| {
        v | (BigUint::from(*x & (u64::MAX >> (64 - bits))) << (i as u32 * bits))
    })
}
fn execute(c: &mut ArmContext, word: u32) {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&i)
            .unwrap_or_else(|e| { panic!("{word:08x} {}: {e}", i.borrow().disassembly()) }),
        ExecutionFault::NoFault
    );
}

#[test]
fn scalable_fp_pairs_interleave_sources_across_the_entire_vector() {
    for (bits, word) in [(16, 0x64508040), (32, 0x64908040), (64, 0x64d08040)] {
        let mut c = context(384);
        let count = (384 / bits) as usize;
        let encode = |v: usize| match bits {
            16 => [
                0, 0x3c00, 0x4000, 0x4200, 0x4400, 0x4500, 0x4600, 0x4700, 0x4800,
            ][v],
            32 => (v as f32).to_bits() as u64,
            _ => (v as f64).to_bits(),
        };
        write(
            &mut c,
            "z0",
            pack(
                bits,
                &(0..count).map(|i| encode(i % 4 + 1)).collect::<Vec<_>>(),
            ),
        );
        write(&mut c, "z2", pack(bits, &vec![encode(4); count]));
        write(&mut c, "p0", (BigUint::from(1u32) << 48) - 1u32);
        execute(&mut c, word);
        let expected = (0..count)
            .map(|i| {
                encode(if i % 2 == 1 {
                    8
                } else if i % 4 == 0 {
                    3
                } else {
                    7
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(read(&mut c, "z0"), pack(bits, &expected));
    }
}

#[test]
fn scalable_pairwise_minmax_distinguishes_numeric_nans_and_inactive_pairs() {
    for (word, expected, flags) in [
        (0x64968040, [0x7fc00042, 0x40000000, 0x7fc00001, 0], 1),
        (
            0x64978040,
            [0x7fc00042, 0x3f800000, 0x7fc00001, 0x80000000],
            1,
        ),
        (0x64948040, [0x3f800000, 0x40000000, 0x7fc00001, 0], 1),
        (
            0x64958040,
            [0x3f800000, 0x3f800000, 0x7fc00001, 0x80000000],
            1,
        ),
    ] {
        let mut c = context(128);
        write(
            &mut c,
            "z0",
            pack(32, &[0x7fc00042, 0x3f800000, 0x7f800001, 0x40000000]),
        );
        write(
            &mut c,
            "z2",
            pack(32, &[0x3f800000, 0x40000000, 0x80000000, 0]),
        );
        write(&mut c, "p0", 0x1111u32.into());
        execute(&mut c, word);
        assert_eq!(read(&mut c, "z0"), pack(32, &expected));
        assert_eq!(read(&mut c, "fpsr"), BigUint::from(flags as u32));
    }
    let mut c = context(128);
    write(
        &mut c,
        "z0",
        pack(32, &[0x7f800001, 0x3f800000, 0x40000000, 0x40000000]),
    );
    write(&mut c, "z2", pack(32, &[0x3f800000; 4]));
    write(&mut c, "p0", 0x1010u32.into());
    execute(&mut c, 0x64908040);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[0x7f800001, 0x40000000, 0x40000000, 0x40000000])
    );
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
}

#[test]
fn floating_logarithm_returns_integer_exponents_and_special_sentinels() {
    for (bits, one, subnormal_exp, infinity, nan, word) in [
        (16, 0x3c00, -24i64, 0x7c00, 0x7e01, 0x651aa020),
        (32, 0x3f800000, -149, 0x7f800000, 0x7fc00001, 0x651ca020),
        (
            64,
            0x3ff0000000000000,
            -1074,
            0x7ff0000000000000,
            0x7ff8000000000001,
            0x651ea020,
        ),
    ] {
        let mut c = context(512);
        let minimum = 1u64 << (bits - 1);
        write(&mut c, "p0", u64::MAX.into());
        write(
            &mut c,
            "z1",
            pack(
                bits,
                &[
                    one,
                    one | minimum,
                    1,
                    infinity,
                    0,
                    minimum,
                    nan,
                    nan | minimum,
                ],
            ),
        );
        execute(&mut c, word);
        let mut expected = vec![
            0,
            0,
            subnormal_exp as u64,
            minimum - 1,
            minimum,
            minimum,
            minimum,
            minimum,
        ];
        expected.resize((512 / bits) as usize, minimum);
        assert_eq!(read(&mut c, "z0"), pack(bits, &expected));
        assert_eq!(read(&mut c, "fpsr"), 1u32.into());
    }
}

#[test]
fn logarithm_flush_and_alternative_denormal_events_remain_symbolic() {
    let mut c = context(128);
    write(&mut c, "z1", pack(32, &[1; 4]));
    write(&mut c, "p0", 1u32.into());
    let control = c.register("fpcr").unwrap();
    let variable = c
        .symbolize_register(&control, "exponent input handling".into())
        .unwrap();
    c.set_register_taint(&control, true).unwrap();
    execute(&mut c, 0x651ca020);
    let result = c.register_ast(&c.register("z0").unwrap()).unwrap();
    let flags = c.register_ast(&c.register("fpsr").unwrap()).unwrap();
    for (control, exponent, exceptions) in [
        (0, (-149i32) as u32, 0),
        (1 << 24, 0x80000000, 0x81),
        (1, 0x80000000, 1),
        (2, (-149i32) as u32, 0x80),
        ((1 << 24) | 2, (-149i32) as u32, 0x80),
        (3, 0x80000000, 1),
    ] {
        c.set_concrete_variable_value(&variable, BigUint::from(control as u32))
            .unwrap();
        assert_eq!(result.evaluate(), BigUint::from(exponent));
        assert_eq!(flags.evaluate(), BigUint::from(exceptions as u32));
    }
}

#[test]
fn odd_conversions_preserve_top_insertions_and_ignore_fpcr_rounding() {
    let mut c = context(384);
    let source = [
        1f64.to_bits(),
        (1f64 + 2f64.powi(-24)).to_bits(),
        (-1f64 - 2f64.powi(-24)).to_bits(),
        2f64.powi(-150).to_bits(),
        f64::MAX.to_bits(),
        f64::INFINITY.to_bits(),
    ];
    let expected = [
        0x3f800000, 0x3f800001, 0xbf800001, 1, 0x7f7fffff, 0x7f800000,
    ];
    write(&mut c, "z1", pack(64, &source));
    write(&mut c, "p0", (BigUint::from(1u32) << 48) - 1u32);
    write(&mut c, "fpcr", (1u32 << 22).into());
    execute(&mut c, 0x650aa020);
    assert_eq!(read(&mut c, "z0"), pack(64, &expected));
    assert_eq!(read(&mut c, "fpsr"), 0x1cu32.into());
    write(&mut c, "z0", pack(32, &[0x42; 12]));
    write(&mut c, "p0", 0x010001000001u64.into());
    execute(&mut c, 0x640aa020);
    let mut inserted = Vec::new();
    for (i, value) in expected.iter().enumerate() {
        inserted.push(0x42);
        inserted.push(if matches!(i, 0 | 3 | 5) { *value } else { 0x42 });
    }
    assert_eq!(read(&mut c, "z0"), pack(32, &inserted));
}

#[test]
fn odd_conversion_tracks_source_variables_and_suppresses_inactive_exceptions() {
    let mut c = context(128);
    write(
        &mut c,
        "z1",
        pack(64, &[1f64.to_bits(), 0x7ff0000000000001]),
    );
    write(&mut c, "p0", 1u32.into());
    let src = c.register("z1").unwrap();
    let variable = c
        .symbolize_register(&src, "odd conversion input".into())
        .unwrap();
    c.set_register_taint(&src, true).unwrap();
    execute(&mut c, 0x650aa020);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    let flags = c.register_ast(&c.register("fpsr").unwrap()).unwrap();
    assert_eq!(result.evaluate(), 0x3f800000u32.into());
    assert_eq!(flags.evaluate(), 0u32.into());
    c.set_concrete_variable_value(&variable, pack(64, &[(1f64 + 2f64.powi(-24)).to_bits(), 0]))
        .unwrap();
    assert_eq!(result.evaluate(), 0x3f800001u32.into());
    assert_eq!(flags.evaluate(), 16u32.into());
    assert!(c.is_register_tainted(&dst).unwrap());
}
