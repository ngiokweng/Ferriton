//! Encoded integer data operations at vector and 128-bit segment boundaries.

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
fn signed(v: u64, bits: u32) -> i128 {
    if v & (1 << (bits - 1)) == 0 {
        v as i128
    } else {
        v as i128 - (1i128 << bits)
    }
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
fn unpack_selects_vector_halves_instead_of_alternating_elements() {
    for vl in [128, 384, 2048] {
        for (bits, size) in [(16, 0x400000), (32, 0x800000), (64, 0xc00000)] {
            let count = (vl / (bits / 2)) as usize;
            let source = (0..count)
                .map(|i| {
                    ((i as u64 * 13) | if i % 3 == 0 { 1 << (bits / 2 - 1) } else { 0 })
                        & (u64::MAX >> (64 - bits / 2))
                })
                .collect::<Vec<_>>();
            for high in [false, true] {
                for unsigned in [false, true] {
                    let mut c = context(vl);
                    write(&mut c, "z1", pack(bits / 2, &source));
                    let old = c.register("z0").unwrap();
                    c.symbolize_register(&old, "discarded destination".into())
                        .unwrap();
                    c.set_register_taint(&old, true).unwrap();
                    let word = 0x05303820
                        | size
                        | if high { 0x10000 } else { 0 }
                        | if unsigned { 0x20000 } else { 0 };
                    execute(&mut c, word);
                    let start = if high { count / 2 } else { 0 };
                    let expected = source[start..start + count / 2]
                        .iter()
                        .map(|v| {
                            if unsigned {
                                *v
                            } else {
                                signed(*v, bits / 2) as u64
                            }
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(read(&mut c, "z0"), pack(bits, &expected));
                    assert!(!c.is_register_tainted(&old).unwrap());
                    assert!(!c.register_ast(&old).unwrap().is_symbolized());
                }
            }
        }
    }
}

#[test]
fn clamp_and_reverse_subtraction_handle_inverted_bounds_and_saturation() {
    let values = [0x80, 0x7f, 10, 250, 100, 0, 30, 200, 1, 2, 3, 4, 5, 6, 7, 8];
    let lower = [0x90, 0x81, 20, 10, 200, 255, 100, 0, 8, 7, 6, 5, 4, 3, 2, 1];
    let upper = [0x10, 0x7e, 15, 255, 50, 1, 40, 255, 8, 7, 6, 5, 4, 3, 2, 1];
    for unsigned in [false, true] {
        let mut c = context(128);
        write(&mut c, "z0", pack(8, &values));
        write(&mut c, "z1", pack(8, &lower));
        write(&mut c, "z2", pack(8, &upper));
        execute(&mut c, if unsigned { 0x4402c420 } else { 0x4402c020 });
        let interpret = |v| if unsigned { v as i128 } else { signed(v, 8) };
        let expected = values
            .iter()
            .zip(lower)
            .zip(upper)
            .map(|((v, lo), hi)| interpret(*v).max(interpret(lo)).min(interpret(hi)) as u64)
            .collect::<Vec<_>>();
        assert_eq!(read(&mut c, "z0"), pack(8, &expected));
        write(&mut c, "z0", pack(8, &values));
        write(&mut c, "z2", pack(8, &lower));
        write(&mut c, "p0", 0x5555u32.into());
        execute(&mut c, if unsigned { 0x441f8040 } else { 0x441e8040 });
        let expected = values
            .iter()
            .zip(lower)
            .enumerate()
            .map(|(i, (a, b))| {
                if i % 2 == 1 {
                    *a
                } else {
                    (interpret(b) - interpret(*a)).clamp(
                        if unsigned { 0 } else { -128 },
                        if unsigned { 255 } else { 127 },
                    ) as u64
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(read(&mut c, "z0"), pack(8, &expected));
        assert_eq!(read(&mut c, "fpsr"), 0u32.into());
    }
}

#[test]
fn conditional_not_and_quadword_reverse_keep_symbolic_predicate_lanes() {
    let mut c = context(384);
    write(&mut c, "z0", pack(8, &[9; 48]));
    let source = (0..48)
        .map(|i| if i % 3 == 0 { 0 } else { i })
        .collect::<Vec<_>>();
    write(&mut c, "z1", pack(8, &source));
    write(&mut c, "p0", 0x555555555555u64.into());
    let predicate = c.register("p0").unwrap();
    let variable = c
        .symbolize_register(&predicate, "conditional-not mask".into())
        .unwrap();
    c.set_register_taint(&predicate, true).unwrap();
    execute(&mut c, 0x041ba020);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    let expected = |odd| {
        source
            .iter()
            .enumerate()
            .map(|(i, v)| if i % 2 == odd { u64::from(*v == 0) } else { 9 })
            .collect::<Vec<_>>()
    };
    assert_eq!(result.evaluate(), pack(8, &expected(0)));
    c.set_concrete_variable_value(&variable, 0xaaaaaaaaaaaau64.into())
        .unwrap();
    assert_eq!(result.evaluate(), pack(8, &expected(1)));
    assert!(c.is_register_tainted(&dst).unwrap());

    let mut c = context(384);
    write(&mut c, "z0", pack(64, &[9; 6]));
    write(&mut c, "z1", pack(64, &[1, 2, 3, 4, 5, 6]));
    write(&mut c, "p0", 0x000100000001u64.into());
    let source = c.register("z1").unwrap();
    let variable = c
        .symbolize_register(&source, "quadword components".into())
        .unwrap();
    c.set_register_taint(&source, true).unwrap();
    execute(&mut c, 0x052e8020);
    let result = c.register_ast(&c.register("z0").unwrap()).unwrap();
    assert_eq!(result.evaluate(), pack(64, &[2, 1, 9, 9, 6, 5]));
    c.set_concrete_variable_value(&variable, pack(64, &[7, 8, 9, 10, 11, 12]))
        .unwrap();
    assert_eq!(result.evaluate(), pack(64, &[8, 7, 9, 9, 12, 11]));
}

#[test]
fn integer_complex_accumulation_rotates_and_wraps_at_every_width() {
    for vl in [128, 384] {
        for (bits, size) in [(8, 0), (16, 0x400000), (32, 0x800000), (64, 0xc00000)] {
            let count = (vl / bits) as usize;
            let mask = u64::MAX >> (64 - bits);
            let old = (0..count)
                .map(|i| if i % 2 == 0 { mask } else { 100 })
                .collect::<Vec<_>>();
            let left = (0..count)
                .map(|i| [1 << (bits - 1), 3, 7, mask][i % 4])
                .collect::<Vec<_>>();
            let right = (0..count)
                .map(|i| [5, mask, 2, 1 << (bits - 1)][i % 4])
                .collect::<Vec<_>>();
            for rotation in 0..4 {
                let mut c = context(vl);
                write(&mut c, "z0", pack(bits, &old));
                write(&mut c, "z1", pack(bits, &left));
                write(&mut c, "z2", pack(bits, &right));
                execute(&mut c, 0x44022020 | size | (rotation * 0x400));
                let select = (rotation % 2) as usize;
                let expected = (0..count)
                    .map(|e| {
                        let a = signed(left[e / 2 * 2 + select], bits);
                        let b = signed(
                            right[e / 2 * 2 + if e % 2 == 0 { select } else { 1 - select }],
                            bits,
                        );
                        let subtract = if e % 2 == 0 {
                            matches!(rotation, 1 | 2)
                        } else {
                            matches!(rotation, 2 | 3)
                        };
                        (signed(old[e], bits) + if subtract { -(a * b) } else { a * b }) as u64
                    })
                    .collect::<Vec<_>>();
                assert_eq!(read(&mut c, "z0"), pack(bits, &expected));
                assert_eq!(read(&mut c, "fpsr"), 0u32.into());
            }
        }
    }
}

#[test]
fn indexed_integer_complex_pairs_and_duplicate_masks_retain_dependencies() {
    let mut c = context(256);
    write(&mut c, "z1", pack(32, &[2, 3, 4, 5, 6, 7, 8, 9]));
    write(&mut c, "z2", pack(32, &[1, 2, 3, 4, 5, 6, 7, 8]));
    let src = c.register("z2").unwrap();
    let variable = c
        .symbolize_register(&src, "indexed complex pair".into())
        .unwrap();
    c.set_register_taint(&src, true).unwrap();
    execute(&mut c, 0x44f26420);
    let dst = c.register("z0").unwrap();
    let result = c.register_ast(&dst).unwrap();
    assert_eq!(
        result.evaluate(),
        pack(
            32,
            &[
                (-12i32) as u32 as u64,
                9,
                (-20i32) as u32 as u64,
                15,
                (-56i32) as u32 as u64,
                49,
                (-72i32) as u32 as u64,
                63
            ]
        )
    );
    c.set_concrete_variable_value(&variable, pack(32, &[1; 8]))
        .unwrap();
    assert_eq!(
        result.evaluate(),
        pack(
            32,
            &[
                (-3i32) as u32 as u64,
                3,
                (-5i32) as u32 as u64,
                5,
                (-7i32) as u32 as u64,
                7,
                (-9i32) as u32 as u64,
                9
            ]
        )
    );
    assert!(c.is_register_tainted(&dst).unwrap());
    execute(&mut c, 0x05c044e0);
    assert_eq!(read(&mut c, "z0"), pack(16, &[0xff00; 16]));
    assert!(!c.is_register_tainted(&dst).unwrap());
    assert!(!c.register_ast(&dst).unwrap().is_symbolized());
}
