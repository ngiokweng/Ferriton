//! Encoded SIMD/SVE dot products against integer and exactly representable BF16 references.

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
fn pack(bits: u32, values: &[u64]) -> BigUint {
    values
        .iter()
        .enumerate()
        .fold(BigUint::from(0u32), |v, (i, x)| {
            v | (BigUint::from(*x) << (i as u32 * bits))
        })
}
fn dot_reference(
    a: &[u64],
    b: &[u64],
    bits: u32,
    signed: (bool, bool),
    index: Option<usize>,
    old: &[u64],
) -> BigUint {
    let input_bits = bits / 4;
    let decode = |x: u64, signed: bool| -> i128 {
        if signed && x & (1 << (input_bits - 1)) != 0 {
            x as i128 - (1 << input_bits)
        } else {
            x as i128
        }
    };
    let lanes = a
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .map(|(e, a)| {
            let selected =
                index.map_or(e, |i| e / (128 / bits as usize) * (128 / bits as usize) + i);
            let sum = a
                .iter()
                .zip(&b[selected * 4..][..4])
                .map(|(x, y)| decode(*x, signed.0) * decode(*y, signed.1))
                .sum::<i128>();
            (old[e] as i128 + sum) as u64
                & if bits == 32 {
                    u32::MAX as u64
                } else {
                    u64::MAX
                }
        })
        .collect::<Vec<_>>();
    pack(bits, &lanes)
}

#[test]
fn fixed_dot_signedness_indexing_wraparound_and_upper_clear() {
    let a = [128, 255, 3, 7, 4, 200, 17, 9, 8, 2, 254, 11, 12, 13, 14, 15];
    let b = [255, 3, 4, 5, 6, 7, 128, 9, 10, 11, 12, 13, 14, 15, 16, 200];
    for (word, count, signed, index) in [
        (0x4e829420, 16, (true, true), None),
        (0x0e829420, 8, (true, true), None),
        (0x4f82e820, 16, (true, true), Some(2)),
        (0x6e829420, 16, (false, false), None),
        (0x4e829c20, 16, (false, true), None),
        (0x0fa2f820, 8, (false, true), Some(3)),
        (0x4f22f020, 16, (true, false), Some(1)),
        (0x2fa2e820, 8, (false, false), Some(3)),
    ] {
        let mut c = context(512);
        let old = [u32::MAX as u64, 0xffff_ff80, 0, 100];
        write(&mut c, "z0", (BigUint::from(1u32) << 511) | pack(32, &old));
        write(&mut c, "q1", pack(8, &a));
        write(&mut c, "q2", pack(8, &b));
        let source = c.register("q2").unwrap();
        let variable = c.symbolize_register(&source, "dot source".into()).unwrap();
        c.set_register_taint(&source, true).unwrap();
        write(&mut c, "fpsr", 0x800_0000u32.into());
        execute(&mut c, word);
        let expected = dot_reference(&a[..count], &b, 32, signed, index, &old);
        assert_eq!(read(&mut c, "z0"), expected, "{word:08x}");
        assert_eq!(read(&mut c, "fpsr"), 0x800_0000u32.into());
        let dst = c.register("z0").unwrap();
        let result = c.register_ast(&dst).unwrap();
        assert!(result.is_symbolized());
        assert!(c.is_register_tainted(&dst).unwrap());
        let changed = b.map(|v| v ^ 0x80);
        c.set_concrete_variable_value(&variable, pack(8, &changed))
            .unwrap();
        assert_eq!(
            result.evaluate(),
            dot_reference(&a[..count], &changed, 32, signed, index, &old)
        );
    }
}

#[test]
fn scalable_dot_indexes_each_segment_with_byte_and_halfword_products() {
    for vl in [128, 384, 2048] {
        for (word, bits, signed, index) in [
            (0x44820020, 32, (true, true), None),
            (0x44820420, 32, (false, false), None),
            (0x44ba0020, 32, (true, true), Some(3)),
            (0x44827820, 32, (false, true), None),
            (0x44b21820, 32, (false, true), Some(2)),
            (0x44aa1c20, 32, (true, false), Some(1)),
            (0x44c20420, 64, (false, false), None),
            (0x44c20020, 64, (true, true), None),
            (0x44f20020, 64, (true, true), Some(1)),
            (0x44f20420, 64, (false, false), Some(1)),
        ] {
            let n = (vl / (bits / 4)) as usize;
            let mask = (1u64 << (bits / 4)) - 1;
            let a = (0..n)
                .map(|i| (i as u64 * 59 + mask / 2) & mask)
                .collect::<Vec<_>>();
            let b = (0..n)
                .map(|i| (i as u64 * 17 + 11) & mask)
                .collect::<Vec<_>>();
            let old = vec![
                if bits == 32 {
                    u32::MAX as u64
                } else {
                    u64::MAX
                };
                (vl / bits) as usize
            ];
            let mut c = context(vl);
            write(&mut c, "z0", pack(bits, &old));
            write(&mut c, "z1", pack(bits / 4, &a));
            write(&mut c, "z2", pack(bits / 4, &b));
            execute(&mut c, word);
            assert_eq!(
                read(&mut c, "z0"),
                dot_reference(&a, &b, bits, signed, index, &old),
                "{word:08x} VL{vl}"
            );
        }
    }
}

#[test]
fn matrix_products_use_rows_and_columns_in_each_block() {
    for vl in [128, 384, 2048] {
        for (fixed, scalable, signed) in [
            (0x4e82a420, 0x45029820, (true, true)),
            (0x6e82a420, 0x45c29820, (false, false)),
            (0x4e82ac20, 0x45829820, (false, true)),
        ] {
            for word in if vl == 128 {
                vec![fixed, scalable]
            } else {
                vec![scalable]
            } {
                let mut c = context(vl);
                let a = (0..vl / 8)
                    .map(|i| ((i * 11 + 120) % 256) as u64)
                    .collect::<Vec<_>>();
                let b = (0..vl / 8)
                    .map(|i| ((i * 29 + 3) % 256) as u64)
                    .collect::<Vec<_>>();
                let old = vec![0xffff_ff80; (vl / 32) as usize];
                write(&mut c, "z0", pack(32, &old));
                write(&mut c, "z1", pack(8, &a));
                write(&mut c, "z2", pack(8, &b));
                let mut expected = Vec::new();
                let convert = |v: u64, sign: bool| {
                    if sign {
                        (v as u8 as i8) as i64
                    } else {
                        v as i64
                    }
                };
                for (left, right) in a.as_chunks::<16>().0.iter().zip(b.as_chunks::<16>().0) {
                    for row in left.as_chunks::<8>().0 {
                        for col in right.as_chunks::<8>().0 {
                            expected.push(
                                (0xffff_ff80i64
                                    + row
                                        .iter()
                                        .zip(col)
                                        .map(|(x, y)| convert(*x, signed.0) * convert(*y, signed.1))
                                        .sum::<i64>()) as u32
                                    as u64,
                            );
                        }
                    }
                }
                execute(&mut c, word);
                assert_eq!(read(&mut c, "z0"), pack(32, &expected), "{word:08x} VL{vl}");
            }
        }
    }
}

fn bf(values: &[f32]) -> BigUint {
    pack(
        16,
        &values
            .iter()
            .map(|v| (v.to_bits() >> 16) as u64)
            .collect::<Vec<_>>(),
    )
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

#[test]
fn sve_bfloat_dot_matrix_and_long_fma_respect_segments() {
    let a = [
        1., 2., 3., 4., 5., 6., 7., 8., -1., -2., -3., -4., -5., -6., -7., -8.,
    ];
    let b = [
        2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12., 13., 14., 15., 16., 17.,
    ];
    for (word, expected) in [
        (
            0x64628020,
            vec![9., 33., 73., 129., -31., -87., -159., -247.],
        ),
        (
            0x6462e420,
            vec![41., 81., 97., 201., -119., -159., -303., -407.],
        ),
        (0x64e28020, vec![3., 13., 31., 57., -9., -35., -69., -111.]),
        (
            0x64ea4c20,
            vec![11., 21., 31., 41., -25., -51., -77., -103.],
        ),
    ] {
        let mut c = context(256);
        write(&mut c, "z0", floats(&[1.; 8]));
        write(&mut c, "z1", bf(&a));
        write(&mut c, "z2", bf(&b));
        write(&mut c, "fpsr", 0x800_0080u32.into());
        execute(&mut c, word);
        assert_eq!(read(&mut c, "z0"), floats(&expected), "{word:08x}");
        assert_eq!(read(&mut c, "fpsr"), 0x800_0080u32.into());
    }
}

#[test]
fn sve_bfloat_index_and_accumulator_retain_symbolic_dependencies() {
    let mut c = context(256);
    write(&mut c, "z0", floats(&[1.; 8]));
    write(&mut c, "z1", bf(&[1.; 16]));
    write(&mut c, "z2", bf(&[2.; 16]));
    let src = c.register("z2").unwrap();
    let variable = c
        .symbolize_register(&src, "BF16 indexed source".into())
        .unwrap();
    c.set_register_taint(&src, true).unwrap();
    execute(&mut c, 0x647a4020);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    assert_eq!(result.evaluate(), floats(&[5.; 8]));
    let mut changed = [3.; 16];
    changed[14] = 4.;
    changed[15] = 5.;
    c.set_concrete_variable_value(&variable, bf(&changed))
        .unwrap();
    assert_eq!(
        result.evaluate(),
        floats(&[7., 7., 7., 7., 10., 10., 10., 10.])
    );
    assert!(c.is_register_tainted(&dst).unwrap());
}
