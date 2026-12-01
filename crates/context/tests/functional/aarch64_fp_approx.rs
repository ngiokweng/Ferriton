//! Encoded SVE approximation tests using architectural constants and IEEE754 boundary cases.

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
        v | (BigUint::from(*x) << (i as u32 * bits))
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
fn exponential_tables_preserve_symbolic_indices_and_ignore_unrelated_state() {
    for (bits, exponent, entries, word) in [(16, 15u64, 32, 0x0460b820), (32, 127, 64, 0x04a0b820)]
    {
        let mut c = context(2048);
        let index_bits = if bits == 16 { 5 } else { 6 };
        let fraction = if bits == 16 { 10 } else { 23 };
        let values = (0..2048 / bits)
            .map(|i| (1u64 << (bits - 1)) | (exponent << index_bits) | (i % entries) as u64)
            .collect::<Vec<_>>();
        let expected = (0..2048 / bits)
            .map(|i| {
                let coefficient = ((2f64.powf((i % entries) as f64 / entries as f64) - 1.)
                    * (1u64 << fraction) as f64)
                    .round() as u64;
                (exponent << fraction) | coefficient
            })
            .collect::<Vec<_>>();
        write(&mut c, "z1", pack(bits, &values));
        write(&mut c, "fpsr", 0x81u32.into());
        for name in ["z0", "fpcr"] {
            let r = c.register(name).unwrap();
            c.symbolize_register(&r, name.into()).unwrap();
            c.set_register_taint(&r, true).unwrap();
        }
        execute(&mut c, word);
        let dst = c.register("z0").unwrap();
        assert_eq!(read(&mut c, "z0"), pack(bits, &expected));
        assert!(!c.register_ast(&dst).unwrap().is_symbolized());
        assert!(!c.is_register_tainted(&dst).unwrap());
        assert_eq!(read(&mut c, "fpsr"), 0x81u32.into());
    }
    let mut c = context(128);
    write(&mut c, "z1", pack(64, &[1023 << 6, (1023 << 6) | 32]));
    let src = c.register("z1").unwrap();
    let variable = c
        .symbolize_register(&src, "exponential index".into())
        .unwrap();
    c.set_register_taint(&src, true).unwrap();
    execute(&mut c, 0x04e0b820);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    assert_eq!(
        result.evaluate(),
        pack(64, &[0x3ff0000000000000, 0x3ff6a09e667f3bcd])
    );
    c.set_concrete_variable_value(&variable, pack(64, &[(1023 << 6) | 63, 0]))
        .unwrap();
    assert_eq!(result.evaluate(), pack(64, &[0x3fffa7c1819e90d8, 0]));
    assert!(c.is_register_tainted(&dst).unwrap());
}

#[test]
fn scale_rounding_subnormals_and_full_width_signed_limits() {
    let mut c = context(128);
    write(&mut c, "p0", 0x1111u32.into());
    write(
        &mut c,
        "z0",
        pack(32, &[0x3f800000, 0xc0000000, 0x00800000, 0x7f7fffff]),
    );
    write(
        &mut c,
        "z2",
        pack(32, &[3, (-2i32) as u32 as u64, u32::MAX as u64, 1]),
    );
    execute(&mut c, 0x65898040);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[0x41000000, 0xbf000000, 0x00400000, 0x7f800000])
    );
    assert_eq!(read(&mut c, "fpsr"), 0x14u32.into());

    let mut c = context(128);
    write(&mut c, "p0", 0x101u32.into());
    write(&mut c, "z0", pack(64, &[1f64.to_bits(), 1f64.to_bits()]));
    write(&mut c, "z2", pack(64, &[1u64 << 32, (-1i64 << 32) as u64]));
    let r = c.register("z2").unwrap();
    let variable = c
        .symbolize_register(&r, "full width exponent scale".into())
        .unwrap();
    c.set_register_taint(&r, true).unwrap();
    execute(&mut c, 0x65c98040);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    let flags = c.register_ast(&c.register("fpsr").unwrap()).unwrap();
    assert_eq!(result.evaluate(), pack(64, &[0x7ff0000000000000, 0]));
    assert_eq!(flags.evaluate(), 0x1cu32.into());
    c.set_concrete_variable_value(&variable, pack(64, &[1, u64::MAX]))
        .unwrap();
    assert_eq!(
        result.evaluate(),
        pack(64, &[2f64.to_bits(), 0.5f64.to_bits()])
    );
    assert_eq!(flags.evaluate(), 0u32.into());
    assert!(c.is_register_tainted(&dst).unwrap());

    let mut c = context(128);
    write(&mut c, "p0", 0x5555u32.into());
    write(
        &mut c,
        "z0",
        pack(16, &[0x3c00, 0x8000, 1, 0x7c00, 0x7c01, 0, 0, 0]),
    );
    write(&mut c, "z2", pack(16, &[2, 0x7fff, 1, 0x8000, 0, 0, 0, 0]));
    execute(&mut c, 0x65498040);
    assert_eq!(
        read(&mut c, "z0"),
        pack(16, &[0x4400, 0x8000, 2, 0x7c00, 0x7e01, 0, 0, 0])
    );
    assert_eq!(read(&mut c, "fpsr"), 1u32.into());
}

#[test]
fn inactive_scale_lanes_suppress_signaling_nan_exceptions_symbolically() {
    let mut c = context(128);
    write(&mut c, "z0", pack(32, &[0x7f800001; 4]));
    let predicate = c.register("p0").unwrap();
    let variable = c
        .symbolize_register(&predicate, "scale mask".into())
        .unwrap();
    c.set_register_taint(&predicate, true).unwrap();
    execute(&mut c, 0x65898040);
    let result = c.register_ast(&c.register("z0").unwrap()).unwrap();
    let flags = c.register_ast(&c.register("fpsr").unwrap()).unwrap();
    assert_eq!(result.evaluate(), pack(32, &[0x7f800001; 4]));
    assert_eq!(flags.evaluate(), 0u32.into());
    c.set_concrete_variable_value(&variable, 1u32.into())
        .unwrap();
    assert_eq!(
        result.evaluate(),
        pack(32, &[0x7fc00001, 0x7f800001, 0x7f800001, 0x7f800001])
    );
    assert_eq!(flags.evaluate(), 1u32.into());
}

#[test]
fn trigonometric_primitives_cover_all_formats_and_sign_controls() {
    for (bits, one, two, three, four, seven, mad, mul, sel) in [
        (
            16, 0x3c00, 0x4000, 0x4200, 0x4400, 0x4700, 0x65508040, 0x65420c20, 0x0462b020,
        ),
        (
            32, 0x3f800000, 0x40000000, 0x40400000, 0x40800000, 0x40e00000, 0x65908040, 0x65820c20,
            0x04a2b020,
        ),
        (
            64,
            0x3ff0000000000000,
            0x4000000000000000,
            0x4008000000000000,
            0x4010000000000000,
            0x401c000000000000,
            0x65d08040,
            0x65c20c20,
            0x04e2b020,
        ),
    ] {
        let mut c = context(256);
        let count = (256 / bits) as usize;
        let sign = 1u64 << (bits - 1);
        write(&mut c, "z0", pack(bits, &vec![two; count]));
        write(
            &mut c,
            "z2",
            pack(
                bits,
                &(0..count)
                    .map(|i| three | if i % 2 == 0 { 0 } else { sign })
                    .collect::<Vec<_>>(),
            ),
        );
        execute(&mut c, mad);
        assert_eq!(read(&mut c, "z0"), pack(bits, &vec![seven; count]));
        write(&mut c, "z1", pack(bits, &vec![two; count]));
        write(
            &mut c,
            "z2",
            pack(
                bits,
                &(0..count).map(|i| (i % 4) as u64).collect::<Vec<_>>(),
            ),
        );
        execute(&mut c, mul);
        assert_eq!(
            read(&mut c, "z0"),
            pack(
                bits,
                &(0..count)
                    .map(|i| four | if i % 2 == 0 { 0 } else { sign })
                    .collect::<Vec<_>>()
            )
        );
        execute(&mut c, sel);
        let controls = [two, one, two | sign, one | sign];
        assert_eq!(
            read(&mut c, "z0"),
            pack(
                bits,
                &(0..count).map(|i| controls[i % 4]).collect::<Vec<_>>()
            )
        );
        assert_eq!(read(&mut c, "fpsr"), 0u32.into());
    }
}

#[test]
fn trig_nan_signs_and_selector_dependencies_obey_alternative_handling() {
    let mut c = context(128);
    write(
        &mut c,
        "z1",
        pack(32, &[0x7f800001, 0xffc00042, 0x40000000, 0x40000000]),
    );
    write(&mut c, "z2", pack(32, &[1, 1, 0, 1]));
    execute(&mut c, 0x65820c20);
    assert_eq!(
        read(&mut c, "z0"),
        pack(32, &[0x7fc00001, 0xffc00042, 0x40800000, 0xc0800000])
    );
    assert_eq!(read(&mut c, "fpsr"), 1u32.into());
    write(&mut c, "fpsr", 0x80u32.into());
    write(&mut c, "z2", pack(32, &[2, 2, 2, 3]));
    let r = c.register("fpcr").unwrap();
    let control = c
        .symbolize_register(&r, "alternative NaN signs".into())
        .unwrap();
    c.set_register_taint(&r, true).unwrap();
    execute(&mut c, 0x04a2b020);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    assert_eq!(
        result.evaluate(),
        pack(32, &[0xff800001, 0x7fc00042, 0xc0000000, 0xbf800000])
    );
    c.set_concrete_variable_value(&control, 2u32.into())
        .unwrap();
    assert_eq!(
        result.evaluate(),
        pack(32, &[0x7f800001, 0xffc00042, 0xc0000000, 0xbf800000])
    );
    assert!(c.is_register_tainted(&dst).unwrap());
    assert_eq!(read(&mut c, "fpsr"), 0x80u32.into());

    write(&mut c, "z0", pack(32, &[0x40000000; 4]));
    write(
        &mut c,
        "z2",
        pack(32, &[0x40400000, 0xc0400000, 0x7f800001, 0xff800001]),
    );
    execute(&mut c, 0x65918040);
    assert_eq!(
        read(&mut c, "z0") & ((BigUint::from(1u32) << 64) - 1u32),
        pack(
            32,
            &[
                (-1f32 / 6.).mul_add(1., 6.).to_bits() as u64,
                5.5f32.to_bits() as u64
            ]
        )
    );
    assert_eq!(
        read(&mut c, "fpsr") & BigUint::from(0x11u32),
        0x11u32.into()
    );
}
