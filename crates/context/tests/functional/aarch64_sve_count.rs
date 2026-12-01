//! Architectural pattern counts and signed, unsigned and wrapping counter updates.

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
fn signed(value: u64, bits: u32) -> i128 {
    if value & (1 << (bits - 1)) == 0 {
        i128::from(value)
    } else {
        i128::from(value) - (1i128 << bits)
    }
}
fn saturated(value: u64, bits: u32, unsigned: bool, subtract: bool, amount: u32) -> u64 {
    let v = if unsigned {
        i128::from(value)
    } else {
        signed(value, bits)
    };
    let v = v + if subtract {
        -i128::from(amount)
    } else {
        i128::from(amount)
    };
    v.clamp(
        if unsigned { 0 } else { -(1i128 << (bits - 1)) },
        (1i128 << (bits - u32::from(!unsigned))) - 1,
    ) as u64
}

#[test]
fn every_pattern_and_multiplier_uses_the_current_element_count() {
    for vl in [128, 384, 2048] {
        for size in 0..4 {
            let count: u32 = vl / (8 << size);
            for pattern in 0..32 {
                let decoded = match pattern {
                    0 => (1..=count).filter(|n| n.is_power_of_two()).max().unwrap(),
                    1..=8 => {
                        if pattern <= count {
                            pattern
                        } else {
                            0
                        }
                    }
                    9..=13 => {
                        let n = 16 << (pattern - 9);
                        if n <= count { n } else { 0 }
                    }
                    29 => count / 4 * 4,
                    30 => count / 3 * 3,
                    31 => count,
                    _ => 0,
                };
                let mut c = context(vl);
                for multiplier in [1, 7, 16] {
                    execute(
                        &mut c,
                        0x0420e000 | (size << 22) | (pattern << 5) | ((multiplier - 1) << 16),
                    );
                    assert_eq!(
                        read(&mut c, "x0"),
                        (decoded * multiplier).into(),
                        "VL{vl}, size{size}, pattern{pattern}"
                    );
                }
            }
        }
    }
}

#[test]
fn saturating_scalar_counters_honor_both_source_widths_and_writeback_extension() {
    for vl in [128, 384, 2048] {
        for size in 0..4 {
            for bits in [32, 64] {
                let maximum = u64::MAX >> (64 - bits);
                for unsigned in [false, true] {
                    for subtract in [false, true] {
                        let mut c = context(vl);
                        for input in [0, 1, maximum, maximum / 2 - 1, maximum / 2 + 1, maximum - 1]
                        {
                            write(
                                &mut c,
                                "x0",
                                (input | if bits == 32 { 0xabcd00000000 } else { 0 }).into(),
                            );
                            let amount = vl / (8 << size) * 16;
                            let word = 0x042ff3e0
                                | (size << 22)
                                | if bits == 64 { 0x100000 } else { 0 }
                                | if unsigned { 0x400 } else { 0 }
                                | if subtract { 0x800 } else { 0 };
                            execute(&mut c, word);
                            assert_eq!(
                                read(&mut c, "x0"),
                                saturated(input, bits, unsigned, subtract, amount).into(),
                                "{word:08x}, input{input:x}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn saturating_vector_patterns_update_every_lane_without_qc_or_nzcv_effects() {
    for vl in [128, 384, 2048] {
        for size in 1..4 {
            let bits = 8 << size;
            let maximum = u64::MAX >> (64 - bits);
            let values = [0, 1, maximum, maximum / 2 - 1, maximum / 2 + 1, maximum - 1];
            for unsigned in [false, true] {
                for subtract in [false, true] {
                    let mut c = context(vl);
                    write(
                        &mut c,
                        "z0",
                        pack(
                            bits,
                            (0..vl / bits).map(|i| values[i as usize % values.len()]),
                        ),
                    );
                    write(&mut c, "fpsr", 0x8000000u32.into());
                    write(&mut c, "n", 1u32.into());
                    write(&mut c, "c", 1u32.into());
                    let word = 0x042fc3e0
                        | (size << 22)
                        | if unsigned { 0x400 } else { 0 }
                        | if subtract { 0x800 } else { 0 };
                    execute(&mut c, word);
                    assert_eq!(
                        read(&mut c, "z0"),
                        pack(
                            bits,
                            (0..vl / bits).map(|i| saturated(
                                values[i as usize % values.len()],
                                bits,
                                unsigned,
                                subtract,
                                vl / bits * 16
                            ))
                        )
                    );
                    assert_eq!(read(&mut c, "fpsr"), 0x8000000u32.into());
                    assert_eq!(read(&mut c, "n"), 1u32.into());
                    assert_eq!(read(&mut c, "c"), 1u32.into());
                }
            }
        }
    }
}

#[test]
fn predicate_counters_count_only_element_bits_for_wrapping_and_saturating_updates() {
    for vl in [128, 384, 2048] {
        for size in 0..4 {
            let bits = 8 << size;
            for vector in [false, true] {
                if vector && bits == 8 {
                    continue;
                }
                let width = if vector { bits } else { 64 };
                let maximum = u64::MAX >> (64 - width);
                for (code, saturating, unsigned, subtract) in [
                    (12, false, true, false),
                    (13, false, true, true),
                    (8, true, false, false),
                    (10, true, false, true),
                    (9, true, true, false),
                    (11, true, true, true),
                ] {
                    let mut c = context(vl);
                    // Bits outside the element positions must not contribute to the count.
                    let mask = predicate(vl, bits, |i| i % 3 != 1)
                        | (predicate(vl, 8, |i| i % (bits / 8) != 0));
                    write(&mut c, "p1", mask);
                    let amount = (0..vl / bits).filter(|i| i % 3 != 1).count() as u32;
                    let dst = if vector { "z0" } else { "x0" };
                    let input = if subtract { 1 } else { maximum - 1 };
                    write(
                        &mut c,
                        dst,
                        pack(
                            width,
                            (0..if vector { vl / bits } else { 1 }).map(|_| input),
                        ),
                    );
                    execute(
                        &mut c,
                        0x25208020
                            | (size << 22)
                            | (code << 16)
                            | if vector {
                                0
                            } else if saturating {
                                0xc00
                            } else {
                                0x800
                            },
                    );
                    let expected = if saturating {
                        saturated(input, width, unsigned, subtract, amount)
                    } else if subtract {
                        input.wrapping_sub(u64::from(amount))
                    } else {
                        input.wrapping_add(u64::from(amount))
                    };
                    assert_eq!(
                        read(&mut c, dst),
                        pack(
                            width,
                            (0..if vector { vl / bits } else { 1 }).map(|_| expected)
                        )
                    );
                }
            }
        }
    }
}

#[test]
fn predicate_counts_and_saturation_remain_symbolic_and_tainted() {
    let vl = 384;
    for (word, source, bits, signed32) in [
        (0x25a88c20, "x0", 64, false),
        (0x25a88820, "w0", 32, true),
        (0x25a98820, "w0", 32, false),
        (0x25e98020, "z0", 64, false),
    ] {
        let mut c = context(vl);
        write(&mut c, "p1", predicate(vl, 32, |i| i % 2 == 0));
        write(
            &mut c,
            source,
            if source.starts_with('z') {
                pack(bits, (0..vl / bits).map(|_| 1))
            } else {
                1u32.into()
            },
        );
        let p1 = c.register("p1").unwrap();
        let mask = c
            .symbolize_register(&p1, "counted predicate".into())
            .unwrap();
        c.set_register_taint(&p1, true).unwrap();
        let input = c
            .symbolize_register(&c.register(source).unwrap(), "accumulator".into())
            .unwrap();
        execute(&mut c, word);
        let dst = c
            .register(if source.starts_with('z') {
                source
            } else {
                "x0"
            })
            .unwrap();
        let output = c.register_ast(&dst).unwrap();
        assert!(c.is_register_tainted(&dst).unwrap());
        c.set_concrete_variable_value(&mask, 0u32.into()).unwrap();
        assert_eq!(
            output.evaluate(),
            if source.starts_with('z') {
                pack(bits, (0..vl / bits).map(|_| 1))
            } else {
                1u32.into()
            }
        );
        if !source.starts_with('z') {
            c.set_concrete_variable_value(
                &input,
                (if signed32 {
                    0x80000000
                } else {
                    u64::MAX >> (64 - bits)
                })
                .into(),
            )
            .unwrap();
            assert_eq!(
                output.evaluate(),
                if signed32 {
                    0xffffffff80000000u64.into()
                } else {
                    (u64::MAX >> (64 - bits)).into()
                }
            );
            c.set_concrete_variable_value(&mask, predicate(vl, 32, |_| true))
                .unwrap();
            assert_eq!(
                output.evaluate(),
                if signed32 {
                    0xffffffff8000000cu64.into()
                } else if bits == 64 {
                    11u32.into()
                } else {
                    u32::MAX.into()
                }
            );
        }
    }
}
