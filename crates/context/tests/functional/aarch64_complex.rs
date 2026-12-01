//! Complex FP rotations, lane masks and matrix ordering using encoded instructions.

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
fn floats(values: &[f32]) -> BigUint {
    pack(
        32,
        &values
            .iter()
            .map(|v| v.to_bits() as u64)
            .collect::<Vec<_>>(),
    )
}
fn doubles(values: &[f64]) -> BigUint {
    pack(64, &values.iter().map(|v| v.to_bits()).collect::<Vec<_>>())
}
fn execute(c: &mut ArmContext, word: u32) {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&i)
            .unwrap_or_else(|e| panic!("{word:08x} {}: {e}", i.borrow().disassembly())),
        ExecutionFault::NoFault
    );
}

#[test]
fn simd_complex_rotations_and_indexed_pairs() {
    for (word, expected) in [
        (0x6e82e420, vec![-5., 7., -10., 15.]),
        (0x2e82f420, vec![9., -3.]),
        (0x6e82c420, vec![11., 17., 37., 48.]),
        (0x6e82cc20, vec![-13., 13., -48., 53.]),
        (0x6e82d420, vec![-9., -11., -29., -30.]),
        (0x6e82dc20, vec![15., -7., 56., -35.]),
        (0x6f823820, vec![-25., 25., -48., 53.]),
    ] {
        let mut c = context(512);
        write(
            &mut c,
            "z0",
            (BigUint::from(1u32) << 511) | floats(&[1., 3., 4., 9.]),
        );
        write(&mut c, "q1", floats(&[2., 2., 3., 4.]));
        write(&mut c, "q2", floats(&[5., 7., 11., 13.]));
        execute(&mut c, word);
        assert_eq!(read(&mut c, "z0"), floats(&expected), "{word:08x}");
    }
    let mut c = context(128);
    write(&mut c, "q1", doubles(&[2., 3.]));
    write(&mut c, "q2", doubles(&[5., 7.]));
    execute(&mut c, 0x6ec2e420);
    assert_eq!(read(&mut c, "q0"), doubles(&[-5., 8.]));
    write(&mut c, "q1", pack(16, &[0x3c00; 8]));
    write(&mut c, "q2", pack(16, &[0x4000; 8]));
    execute(&mut c, 0x6e42f420);
    assert_eq!(
        read(&mut c, "q0"),
        pack(
            16,
            &[
                0x4200, 0xbc00, 0x4200, 0xbc00, 0x4200, 0xbc00, 0x4200, 0xbc00
            ]
        )
    );
}

#[test]
fn scalable_complex_mask_is_independent_for_real_and_imaginary_parts() {
    let mut c = context(256);
    write(&mut c, "z0", floats(&[1., 2., 3., 4., 5., 6., 7., 8.]));
    write(&mut c, "z1", floats(&[2.; 8]));
    write(&mut c, "z2", floats(&[3.; 8]));
    write(&mut c, "p0", 0x0101_1010u32.into());
    let predicate = c.register("p0").unwrap();
    let variable = c
        .symbolize_register(&predicate, "complex masks".into())
        .unwrap();
    c.set_register_taint(&predicate, true).unwrap();
    execute(&mut c, 0x64826020);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    assert_eq!(
        result.evaluate(),
        floats(&[1., -4., 3., -2., 11., 6., 13., 8.])
    );
    c.set_concrete_variable_value(&variable, 0x1010_0101u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), floats(&[7., 2., 9., 4., 5., 0., 7., 2.]));
    assert!(c.is_register_tainted(&dst).unwrap());
}

#[test]
fn scalable_indexed_complex_pairs_select_their_own_segment() {
    let mut c = context(256);
    write(&mut c, "z0", floats(&[1.; 8]));
    write(&mut c, "z1", floats(&[2.; 8]));
    write(&mut c, "z2", floats(&[3., 4., 5., 6., 7., 8., 9., 10.]));
    execute(&mut c, 0x64f21820);
    assert_eq!(
        read(&mut c, "z0"),
        floats(&[-9., -11., -9., -11., -17., -19., -17., -19.])
    );
}

#[test]
fn inactive_complex_signaling_nans_do_not_raise_exceptions() {
    let mut c = context(128);
    write(&mut c, "z0", floats(&[1., 2., 3., 4.]));
    write(&mut c, "z1", pack(32, &[0x7f80_0001; 4]));
    write(&mut c, "z2", floats(&[1.; 4]));
    write(&mut c, "p0", 0u32.into());
    execute(&mut c, 0x64826020);
    assert_eq!(read(&mut c, "z0"), floats(&[1., 2., 3., 4.]));
    assert_eq!(read(&mut c, "fpsr"), 0u32.into());
    write(&mut c, "p0", 1u32.into());
    execute(&mut c, 0x64826020);
    assert_eq!(read(&mut c, "fpsr") & BigUint::from(1u32), 1u32.into());
}

#[test]
fn matrix_fp_operations_keep_separate_roundings_and_zero_partial_blocks() {
    for (word, bits, vl) in [(0x64a2e420, 32, 256), (0x64e2e420, 64, 384)] {
        let mut c = context(vl);
        let value = |v: &[f64]| {
            if bits == 32 {
                floats(&v.iter().map(|v| *v as f32).collect::<Vec<_>>())
            } else {
                doubles(v)
            }
        };
        let a = if bits == 32 {
            vec![1., 2., 3., 4., 5., 6., 7., 8.]
        } else {
            vec![1., 2., 3., 4., 999., 999.]
        };
        let b = if bits == 32 {
            vec![9., 10., 11., 12., 13., 14., 15., 16.]
        } else {
            vec![9., 10., 11., 12., 999., 999.]
        };
        let old = vec![1.; (vl / bits) as usize];
        write(&mut c, "z0", value(&old));
        write(&mut c, "z1", value(&a));
        write(&mut c, "z2", value(&b));
        execute(&mut c, word);
        let expected = if bits == 32 {
            vec![30., 36., 68., 82., 150., 172., 204., 234.]
        } else {
            vec![30., 36., 68., 82., 0., 0.]
        };
        assert_eq!(read(&mut c, "z0"), value(&expected));
    }
}

#[test]
fn widening_half_fma_selects_fixed_halves_and_scalable_alternating_lanes() {
    for (word, vl, expected) in [
        (0x4e22ec20, 128, vec![3., 5., 7., 9.]),
        (0x6e22cc20, 128, vec![11., 13., 15., 17.]),
        (0x0ea2ec20, 128, vec![-1., -3.]),
        (0x2f92c820, 128, vec![-9., -11.]),
        (0x64a28020, 256, vec![3., 7., 11., 15., 3., 7., 11., 15.]),
        (0x64aa4c20, 256, vec![5., 9., 13., 17., 5., 9., 13., 17.]),
        (
            0x64a2a020,
            256,
            vec![-1., -5., -9., -13., -1., -5., -9., -13.],
        ),
        (
            0x64b26c20,
            256,
            vec![-3., -7., -11., -15., -3., -7., -11., -15.],
        ),
    ] {
        let mut c = context(vl);
        let old = vec![1.; (vl / 32) as usize];
        let a = [
            0x3c00, 0x4000, 0x4200, 0x4400, 0x4500, 0x4600, 0x4700, 0x4800,
        ]
        .repeat((vl / 128) as usize);
        let b = vec![0x4000; (vl / 16) as usize];
        write(&mut c, "z0", floats(&old));
        write(&mut c, "z1", pack(16, &a));
        write(&mut c, "z2", pack(16, &b));
        execute(&mut c, word);
        assert_eq!(read(&mut c, "z0"), floats(&expected), "{word:08x}");
    }
}

#[test]
fn widening_half_fma_flush_and_nan_controls_remain_symbolic() {
    let mut c = context(128);
    write(&mut c, "q0", floats(&[0.; 4]));
    write(&mut c, "q1", pack(16, &[1, 0x7c00, 0x7c01, 0x8000]));
    write(&mut c, "q2", pack(16, &[0x3c00; 4]));
    write(&mut c, "fpcr", (1u32 << 26).into());
    execute(&mut c, 0x4e22ec20);
    assert_eq!(
        read(&mut c, "q0"),
        pack(32, &[0x33800000, 0x7f800000, 0x7fc02000, 0])
    );
    assert_eq!(read(&mut c, "fpsr"), 1u32.into());
    let mut c = context(128);
    write(&mut c, "q1", pack(16, &[1; 4]));
    write(&mut c, "q2", pack(16, &[0x3c00; 4]));
    let control = c.register("fpcr").unwrap();
    let variable = c.symbolize_register(&control, "FZ16".into()).unwrap();
    execute(&mut c, 0x4e22ec20);
    let out = c.register_ast(&c.register("q0").unwrap()).unwrap();
    assert_eq!(out.evaluate(), pack(32, &[0x33800000; 4]));
    c.set_concrete_variable_value(&variable, (1u32 << 19).into())
        .unwrap();
    assert_eq!(out.evaluate(), 0u32.into());
}

#[test]
fn simd_rounded_doubling_multiply_add_saturates_once_and_sets_qc() {
    let mut c = context(128);
    write(
        &mut c,
        "q0",
        pack(16, &[0x8000, 0x7fff, 1, 0xffff, 0, 0, 0, 0]),
    );
    write(
        &mut c,
        "q1",
        pack(16, &[0x8000, 0x7fff, 0x4000, 0xffff, 0, 0, 0, 0]),
    );
    write(
        &mut c,
        "q2",
        pack(16, &[0x8000, 0x7fff, 0x4000, 0x4000, 0, 0, 0, 0]),
    );
    execute(&mut c, 0x6e428420);
    assert_eq!(
        read(&mut c, "q0"),
        pack(16, &[0, 0x7fff, 0x2001, 0xffff, 0, 0, 0, 0])
    );
    assert_eq!(read(&mut c, "fpsr"), 0x08000000u32.into());
    write(&mut c, "s0", 1u32.into());
    write(&mut c, "s1", 0x40000000u32.into());
    write(&mut c, "q2", pack(32, &[0, 0, 0, 0x40000000]));
    execute(&mut c, 0x7fa2d820);
    assert_eq!(read(&mut c, "q0"), 0x20000001u32.into());
}
