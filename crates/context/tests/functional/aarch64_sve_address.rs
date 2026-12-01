//! SVE address and predicate indexing across scalar overflow and vector boundaries.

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
fn pack(bits: u32, values: impl Iterator<Item = u64>) -> BigUint {
    values.enumerate().fold(0u32.into(), |v, (i, x)| {
        v | (BigUint::from(x & (u64::MAX >> (64 - bits))) << (i as u32 * bits))
    })
}
fn predicate(vl: u32, bits: u32, active: impl Fn(u32) -> bool) -> BigUint {
    (0..vl / bits)
        .filter(|n| active(*n))
        .fold(0u32.into(), |p, n| {
            p | (BigUint::from(1u32) << (n * bits / 8))
        })
}

#[test]
fn vector_adr_scales_full_width_or_extended_word_offsets_in_each_lane() {
    for vl in [128, 384, 2048] {
        for mode in 0..4 {
            let bits = if mode == 2 { 32 } else { 64 };
            for shift in 0..4 {
                let mut c = context(vl);
                let bases = [u64::MAX, 0, 0x12345678, 0x8000000000000000];
                let offsets = [
                    0xffffffff80000000,
                    0x123456787fffffff,
                    0xfedcba98ffffffff,
                    7,
                ];
                write(
                    &mut c,
                    "z1",
                    pack(bits, (0..vl / bits).map(|i| bases[i as usize % 4])),
                );
                write(
                    &mut c,
                    "z2",
                    pack(bits, (0..vl / bits).map(|i| offsets[i as usize % 4])),
                );
                execute(&mut c, 0x0422a020 | (mode << 22) | (shift << 10));
                let expected = pack(
                    bits,
                    (0..vl / bits).map(|i| {
                        let raw = offsets[i as usize % 4];
                        let offset = match mode {
                            0 => raw as u32 as i32 as i64 as u64,
                            1 => raw as u32 as u64,
                            _ => raw,
                        };
                        bases[i as usize % 4].wrapping_add(offset.wrapping_shl(shift))
                    }),
                );
                assert_eq!(
                    read(&mut c, "z0"),
                    expected,
                    "VL{vl}, mode{mode}, shift{shift}"
                );
            }
        }
    }
}

#[test]
fn address_arithmetic_preserves_aliases_symbolic_inputs_and_taint() {
    let vl = 384;
    let mut c = context(vl);
    write(&mut c, "z1", pack(64, (0..vl / 64).map(|_| 0x1000)));
    write(&mut c, "z2", pack(64, (0..vl / 64).map(|_| 0xffffffff)));
    let base = c
        .symbolize_register(&c.register("z1").unwrap(), "bases".into())
        .unwrap();
    let offset = c
        .symbolize_register(&c.register("z2").unwrap(), "offsets".into())
        .unwrap();
    c.set_register_taint(&c.register("z2").unwrap(), true)
        .unwrap();
    execute(&mut c, 0x0422a421); // ADR Z1.D, [Z1.D,Z2.D,SXTW #1]
    assert_eq!(read(&mut c, "z1"), pack(64, (0..vl / 64).map(|_| 0xffe)));
    let z1 = c.register("z1").unwrap();
    assert!(c.is_register_tainted(&z1).unwrap());
    let output = c.register_ast(&z1).unwrap();
    c.set_concrete_variable_value(&base, pack(64, (0..vl / 64).map(|_| 0x2000)))
        .unwrap();
    c.set_concrete_variable_value(&offset, pack(64, (0..vl / 64).map(|_| 3)))
        .unwrap();
    assert_eq!(output.evaluate(), pack(64, (0..vl / 64).map(|_| 0x2006)));
}

#[test]
fn dependency_predicates_use_mathematical_address_distances_and_predtest_flags() {
    for vl in [128, 384, 2048] {
        for size in 0..4 {
            let bits = 8 << size;
            let bytes = bits / 8;
            for readwrite in [false, true] {
                let mut c = context(vl);
                for (a, b) in [
                    (0, 0),
                    (0, 1),
                    (0, u64::from(bytes)),
                    (0x1000, 0x1000 + u64::from(bytes) * 3 + 1),
                    (0x1000, 0x1000 - u64::from(bytes) * 3 - 1),
                    (0, u64::MAX),
                    (u64::MAX, 0),
                    (0x8000000000000000, 1),
                ] {
                    write(&mut c, "x1", a.into());
                    write(&mut c, "x2", b.into());
                    execute(
                        &mut c,
                        0x25223020 | (size << 22) | if readwrite { 0x10 } else { 0 },
                    );
                    let difference = i128::from(b) - i128::from(a);
                    let difference = if readwrite {
                        difference.abs()
                    } else {
                        difference
                    };
                    let distance = difference.div_euclid(i128::from(bytes));
                    let active = |i: u32| distance <= 0 || i128::from(i) < distance;
                    assert_eq!(
                        read(&mut c, "p0"),
                        predicate(vl, bits, active),
                        "VL{vl}, bits{bits}, a{a:x}, b{b:x}, RW{readwrite}"
                    );
                    assert_eq!(read(&mut c, "n"), 1u32.into());
                    assert_eq!(read(&mut c, "z"), 0u32.into());
                    assert_eq!(read(&mut c, "c"), u32::from(!active(vl / bits - 1)).into());
                    assert_eq!(read(&mut c, "v"), 0u32.into());
                }
            }
        }
    }
}

#[test]
fn dependency_predicate_and_flags_reevaluate_symbolic_addresses() {
    let vl = 384;
    let mut c = context(vl);
    write(&mut c, "x1", 0x1000u32.into());
    write(&mut c, "x2", 0x1008u32.into());
    let x2 = c.register("x2").unwrap();
    let variable = c
        .symbolize_register(&x2, "dependent address".into())
        .unwrap();
    c.set_register_taint(&x2, true).unwrap();
    execute(&mut c, 0x25a23030);
    let predicate_ast = c.register_ast(&c.register("p0").unwrap()).unwrap();
    let carry = c.register_ast(&c.register("c").unwrap()).unwrap();
    assert!(c.is_register_tainted(&c.register("p0").unwrap()).unwrap());
    assert!(!c.is_register_tainted(&c.register("v").unwrap()).unwrap());
    c.set_concrete_variable_value(&variable, 0x1000u32.into())
        .unwrap();
    assert_eq!(predicate_ast.evaluate(), predicate_value(vl, 32));
    assert_eq!(carry.evaluate(), 0u32.into());
    c.set_concrete_variable_value(&variable, 0xff4u32.into())
        .unwrap();
    assert_eq!(predicate_ast.evaluate(), predicate(vl, 32, |i| i < 3));
    assert_eq!(carry.evaluate(), 1u32.into());
}

fn predicate_value(vl: u32, bits: u32) -> BigUint {
    predicate(vl, bits, |_| true)
}

#[test]
fn psel_wraps_the_widened_index_and_copies_all_predicate_bits() {
    for vl in [128, 384, 2048] {
        for (word, bits, register, immediate) in [
            (0x25ff4440, 8, "w15", 15),
            (0x25f94440, 16, "w13", 7),
            (0x25f04440, 32, "w12", 3),
            (0x25e24440, 64, "w14", 1),
        ] {
            let mut c = context(vl);
            let source = predicate(vl, 8, |i| i % 3 == 1);
            let selection = predicate(vl, bits, |i| i % 3 != 1);
            write(&mut c, "p1", source.clone());
            write(&mut c, "p2", selection);
            for index in [0, 1, vl / bits - 1, vl / bits, u32::MAX] {
                write(&mut c, register, index.into());
                execute(&mut c, word);
                let selected = (u64::from(index) + immediate) % u64::from(vl / bits);
                assert_eq!(
                    read(&mut c, "p0"),
                    if selected % 3 != 1 {
                        source.clone()
                    } else {
                        0u32.into()
                    },
                    "{word:08x}, VL{vl}, index{index}"
                );
            }
        }
    }
}

#[test]
fn psel_retains_index_and_predicate_dependencies_when_destination_aliases_selection() {
    let vl = 384;
    let mut c = context(vl);
    write(&mut c, "p1", 0xaaaaaaaau32.into());
    write(&mut c, "p2", predicate(vl, 32, |i| i == 3));
    let index = c
        .symbolize_register(&c.register("w12").unwrap(), "predicate index".into())
        .unwrap();
    let selection = c
        .symbolize_register(&c.register("p2").unwrap(), "selector".into())
        .unwrap();
    let source = c
        .symbolize_register(&c.register("p1").unwrap(), "copied predicate".into())
        .unwrap();
    c.set_register_taint(&c.register("w12").unwrap(), true)
        .unwrap();
    execute(&mut c, 0x25f04442);
    let p2 = c.register("p2").unwrap();
    assert_eq!(read(&mut c, "p2"), 0xaaaaaaaau32.into());
    assert!(c.is_register_tainted(&p2).unwrap());
    let output = c.register_ast(&p2).unwrap();
    c.set_concrete_variable_value(&index, 1u32.into()).unwrap();
    assert_eq!(output.evaluate(), 0u32.into());
    c.set_concrete_variable_value(&selection, predicate(vl, 32, |i| i == 4))
        .unwrap();
    c.set_concrete_variable_value(&source, 0x12345u32.into())
        .unwrap();
    assert_eq!(output.evaluate(), 0x12345u32.into());
}

#[test]
fn wide_comparisons_share_doublewords_without_truncating_their_values() {
    for vl in [128, 384, 2048] {
        for size in 0..3 {
            let bits = 8 << size;
            let values = [
                0,
                1,
                u64::MAX >> (64 - bits),
                1 << (bits - 1),
                (1 << (bits - 1)) - 1,
            ];
            let wide_values = [u64::MAX, 0, 0x100000000, 0x80000000, 0x8000000000000000, 1];
            for (opcode, compare) in [
                (0x2000, "eq"),
                (0x2010, "ne"),
                (0x4000, "ge"),
                (0x4010, "gt"),
                (0x6000, "lt"),
                (0x6010, "le"),
                (0xc000, "hs"),
                (0xc010, "hi"),
                (0xe000, "lo"),
                (0xe010, "ls"),
            ] {
                let mut c = context(vl);
                write(
                    &mut c,
                    "z2",
                    pack(
                        bits,
                        (0..vl / bits).map(|i| values[i as usize % values.len()]),
                    ),
                );
                write(
                    &mut c,
                    "z3",
                    pack(
                        64,
                        (0..vl / 64).map(|i| wide_values[i as usize % wide_values.len()]),
                    ),
                );
                write(&mut c, "p1", predicate(vl, bits, |i| i % 3 != 1));
                execute(&mut c, 0x24030440 | (size << 22) | opcode);
                let expected = predicate(vl, bits, |i| {
                    let a = values[i as usize % values.len()];
                    let b = wide_values[(i * bits / 64) as usize % wide_values.len()];
                    let signed_a = if a & (1 << (bits - 1)) == 0 {
                        a as i128
                    } else {
                        a as i128 - (1i128 << bits)
                    };
                    let signed_b = b as i64 as i128;
                    i % 3 != 1
                        && match compare {
                            "eq" => signed_a == signed_b,
                            "ne" => signed_a != signed_b,
                            "ge" => signed_a >= signed_b,
                            "gt" => signed_a > signed_b,
                            "lt" => signed_a < signed_b,
                            "le" => signed_a <= signed_b,
                            "hs" => a >= b,
                            "hi" => a > b,
                            "lo" => a < b,
                            "ls" => a <= b,
                            _ => unreachable!(),
                        }
                });
                assert_eq!(
                    read(&mut c, "p0"),
                    expected,
                    "VL{vl}, bits{bits}, {compare}"
                );
            }
        }
    }
}

#[test]
fn wide_comparison_predicates_flags_and_taint_keep_the_full_source_dependency() {
    let vl = 384;
    let mut c = context(vl);
    write(&mut c, "z2", pack(8, (0..vl / 8).map(|_| 0xff)));
    write(&mut c, "z3", pack(64, (0..vl / 64).map(|_| 0xffffffff)));
    write(&mut c, "p1", predicate(vl, 8, |_| true));
    let z3 = c.register("z3").unwrap();
    let variable = c
        .symbolize_register(&z3, "wide comparison values".into())
        .unwrap();
    c.set_register_taint(&z3, true).unwrap();
    execute(&mut c, 0x24032440);
    let p0 = c.register("p0").unwrap();
    let output = c.register_ast(&p0).unwrap();
    let zero = c.register_ast(&c.register("z").unwrap()).unwrap();
    assert_eq!(output.evaluate(), 0u32.into());
    assert_eq!(zero.evaluate(), 1u32.into());
    c.set_concrete_variable_value(
        &variable,
        pack(
            64,
            (0..vl / 64).map(|i| if i == 0 { u64::MAX } else { 0xffffffff }),
        ),
    )
    .unwrap();
    assert_eq!(output.evaluate(), 0xffu32.into());
    assert_eq!(zero.evaluate(), 0u32.into());
    assert!(c.is_register_tainted(&p0).unwrap());
    assert!(!c.is_register_tainted(&c.register("v").unwrap()).unwrap());
}
