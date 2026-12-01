//! Encoded SVE interleaved and replicated loads, conditional stores and dependencies.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context(vl: u32) -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c.set_sve_vector_length(vl).unwrap();
    write(&mut c, "x1", 0x1000u32.into());
    c
}
fn write(c: &mut ArmContext, name: &str, value: BigUint) {
    c.write_register(&c.register(name).unwrap(), &value, false)
        .unwrap();
}
fn read(c: &mut ArmContext, name: &str) -> BigUint {
    c.read_register(&c.register(name).unwrap(), false).unwrap()
}
fn execute(c: &mut ArmContext, word: u32) -> Rc<RefCell<Instruction>> {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&i)
            .unwrap_or_else(|e| panic!("{word:08x} {}: {e}", i.borrow().disassembly())),
        ExecutionFault::NoFault
    );
    i
}
fn predicate(vl: u32, bits: u32, active: impl Fn(u32) -> bool) -> BigUint {
    (0..vl / bits)
        .filter(|n| active(*n))
        .fold(0u32.into(), |p, n| {
            p | (BigUint::from(1u32) << (n * bits / 8))
        })
}
fn pack(bits: u32, values: impl Iterator<Item = u64>) -> BigUint {
    values.enumerate().fold(0u32.into(), |v, (i, x)| {
        v | (BigUint::from(x & (u64::MAX >> (64 - bits))) << (i as u32 * bits))
    })
}
fn element(data: &[u8], index: usize, bytes: usize) -> u64 {
    data[index * bytes..(index + 1) * bytes]
        .iter()
        .enumerate()
        .fold(0, |v, (i, b)| v | (u64::from(*b) << (i * 8)))
}

#[test]
fn all_structure_widths_interleave_active_lanes_and_skip_inactive_accesses() {
    for vl in [128, 384, 2048] {
        for count in 2..=4 {
            for size in 0..4 {
                let bits = 8 << size;
                let bytes = (bits / 8) as usize;
                let mut c = context(vl);
                let data = (0..count * vl / 8)
                    .map(|i| (i * 17 + 5) as u8)
                    .collect::<Vec<_>>();
                c.write_memory_area(0x1000, &data, false).unwrap();
                write(&mut c, "p0", predicate(vl, bits, |i| i % 3 != 1));
                let reads = Rc::new(RefCell::new(Vec::new()));
                let captured = reads.clone();
                c.on_memory_read(CallbackId(300), move |_, m| {
                    captured.borrow_mut().push(m.address());
                    Ok(())
                });
                let load = 0xa400e020 | ((count - 1) << 21) | (size << 23);
                execute(&mut c, load);
                for r in 0..count {
                    assert_eq!(
                        read(&mut c, &format!("z{r}")),
                        pack(
                            bits,
                            (0..vl / bits).map(|lane| {
                                if lane % 3 == 1 {
                                    0
                                } else {
                                    element(&data, (lane * count + r) as usize, bytes)
                                }
                            })
                        ),
                        "VL{vl}, count{count}, bits{bits}, z{r}"
                    );
                }
                let expected_addresses = (0..vl / bits)
                    .filter(|i| i % 3 != 1)
                    .flat_map(|lane| {
                        (0..count).map(move |r| 0x1000 + u64::from((lane * count + r) * bits / 8))
                    })
                    .collect::<Vec<_>>();
                assert_eq!(*reads.borrow(), expected_addresses);
                write(&mut c, "x1", 0x2000u32.into());
                c.write_memory_area(0x2000, &vec![0xcc; data.len()], false)
                    .unwrap();
                let stores = Rc::new(RefCell::new(Vec::new()));
                let captured = stores.clone();
                c.on_memory_write(CallbackId(301), move |_, m, _| {
                    captured.borrow_mut().push(m.address());
                    Ok(())
                });
                execute(&mut c, 0xe410e020 | ((count - 1) << 21) | (size << 23));
                let actual = c.read_memory_area(0x2000, data.len(), false).unwrap();
                for (i, b) in actual.iter().enumerate() {
                    assert_eq!(
                        *b,
                        if (i / bytes / count as usize) % 3 == 1 {
                            0xcc
                        } else {
                            data[i]
                        }
                    );
                }
                assert_eq!(stores.borrow().len(), reads.borrow().len());
            }
        }
    }
}

#[test]
fn structure_offsets_lists_and_address_asts_follow_decoded_operands() {
    for vl in [128, 384] {
        let mut c = context(vl);
        let data = (0..512).map(|i| (i * 13 + 7) as u8).collect::<Vec<_>>();
        c.write_memory_area(0x1000, &data, false).unwrap();
        write(&mut c, "p0", predicate(vl, 8, |_| true));
        execute(&mut c, 0xa421e020); // LD2B [X1,#2,MUL VL]
        assert_eq!(
            read(&mut c, "z0"),
            pack(
                8,
                (0..vl / 8).map(|i| data[(2 * vl / 8 + 2 * i) as usize] as u64)
            )
        );
        write(&mut c, "x1", (0x1000 + 3 * vl / 8).into());
        write(&mut c, "p0", predicate(vl, 16, |_| true));
        execute(&mut c, 0xa4cfe020); // LD3H [X1,#-3,MUL VL]
        assert_eq!(
            read(&mut c, "z2"),
            pack(
                16,
                (0..vl / 16).map(|i| element(&data, (3 * i + 2) as usize, 2))
            )
        );
        write(&mut c, "x1", 0x1000u32.into());
        write(&mut c, "x2", 7u32.into());
        write(&mut c, "p0", predicate(vl, 8, |_| true));
        let base = c
            .symbolize_register(&c.register("x1").unwrap(), "base".into())
            .unwrap();
        let i = execute(&mut c, 0xa422c03f); // LD2B {Z31.B,Z0.B}, [X1,X2]
        assert_eq!(
            read(&mut c, "z31"),
            pack(8, (0..vl / 8).map(|i| data[(7 + 2 * i) as usize] as u64))
        );
        assert_eq!(
            read(&mut c, "z0"),
            pack(8, (0..vl / 8).map(|i| data[(8 + 2 * i) as usize] as u64))
        );
        let lea = i
            .borrow()
            .loads()
            .groups()
            .next()
            .unwrap()
            .members()
            .next()
            .unwrap()
            .value()
            .lea()
            .unwrap();
        let original = lea.evaluate();
        c.set_concrete_variable_value(&base, 0x3000u32.into())
            .unwrap();
        assert_eq!(lea.evaluate(), original + BigUint::from(0x2000u32));
        write(&mut c, "x1", 0x2000u32.into());
        write(&mut c, "x2", 3u32.into());
        write(&mut c, "p0", predicate(vl, 32, |_| true));
        for r in 0..4 {
            write(
                &mut c,
                &format!("z{r}"),
                pack(32, (0..vl / 32).map(|i| (r * 100 + i) as u64)),
            );
        }
        execute(&mut c, 0xe5626020); // ST4W [X1,X2,LSL #2]
        let data = c
            .read_memory_area(0x200c, (vl / 8 * 4) as usize, false)
            .unwrap();
        for i in 0..vl / 32 {
            for r in 0..4 {
                assert_eq!(
                    element(&data, (i * 4 + r) as usize, 4),
                    (r * 100 + i) as u64
                );
            }
        }
    }
}

#[test]
fn structure_symbolic_memory_predicates_and_per_register_taint_survive_publication() {
    let vl = 128;
    let mut c = context(vl);
    write(&mut c, "p0", predicate(vl, 8, |i| i % 2 == 0));
    c.write_memory_area(0x1000, &[11, 22], false).unwrap();
    let mut memory = MemoryAccess::new(0x1001, 1).unwrap();
    let data = c
        .symbolize_memory(&mut memory, "second register".into())
        .unwrap();
    c.set_memory_taint(&memory, true).unwrap();
    let mask = c
        .symbolize_register(&c.register("p0").unwrap(), "mask".into())
        .unwrap();
    execute(&mut c, 0xa420e020);
    let z0 = c.register("z0").unwrap();
    let z1 = c.register("z1").unwrap();
    assert!(!c.is_register_tainted(&z0).unwrap());
    assert!(c.is_register_tainted(&z1).unwrap());
    let output = c.register_ast(&z1).unwrap();
    c.set_concrete_variable_value(&data, 77u32.into()).unwrap();
    assert_eq!(output.evaluate(), 77u32.into());
    c.set_concrete_variable_value(&mask, 0u32.into()).unwrap();
    assert_eq!(output.evaluate(), 0u32.into());

    for word in [0xe430e020, 0xe400e020] {
        // ST2B and ST1B
        let mut c = context(vl);
        let old = MemoryAccess::new(0x1000, 1).unwrap();
        c.write_memory_area(0x1000, &[0xaa, 0xbb], false).unwrap();
        c.set_memory_taint(&old, true).unwrap();
        write(&mut c, "z0", 0x55u32.into());
        write(&mut c, "z1", 0x66u32.into());
        c.set_register_taint(&c.register("z1").unwrap(), true)
            .unwrap();
        let source = c
            .symbolize_register(&c.register("z0").unwrap(), "stored source".into())
            .unwrap();
        write(&mut c, "p0", 0u32.into());
        let mask = c
            .symbolize_register(&c.register("p0").unwrap(), "store mask".into())
            .unwrap();
        execute(&mut c, word);
        let ast = c.memory_ast(&mut old.clone()).unwrap();
        assert_eq!(ast.evaluate(), 0xaau32.into());
        assert!(c.is_memory_tainted(&old).unwrap());
        if word == 0xe430e020 {
            assert!(
                c.is_memory_tainted(&MemoryAccess::new(0x1001, 1).unwrap())
                    .unwrap()
            );
        }
        c.set_concrete_variable_value(&mask, 1u32.into()).unwrap();
        assert_eq!(ast.evaluate(), 0x55u32.into());
        c.set_concrete_variable_value(&source, 0x77u32.into())
            .unwrap();
        assert_eq!(ast.evaluate(), 0x77u32.into());
    }
}

#[test]
fn replicate_blocks_use_the_first_block_predicate_and_zero_incomplete_blocks() {
    for vl in [128, 256, 384, 2048] {
        for octaword in [false, true] {
            if octaword && vl == 128 {
                continue;
            }
            let block = if octaword { 256 } else { 128 };
            for size in 0..4 {
                let bits = 8 << size;
                let bytes = (bits / 8) as usize;
                let mut c = context(vl);
                let data = (0..32).map(|i| (i * 19 + 3) as u8).collect::<Vec<_>>();
                c.write_memory_area(0x1000, &data, false).unwrap();
                write(
                    &mut c,
                    "p0",
                    predicate(vl, bits, |i| i < block / bits && i % 2 == 0),
                );
                let reads = Rc::new(RefCell::new(0));
                let captured = reads.clone();
                c.on_memory_read(CallbackId(302), move |_, _| {
                    *captured.borrow_mut() += 1;
                    Ok(())
                });
                execute(
                    &mut c,
                    0xa4002020 | (size << 23) | if octaword { 0x200000 } else { 0 },
                );
                let expected = pack(
                    bits,
                    (0..vl / bits).map(|i| {
                        if i >= vl / block * (block / bits) || (i % (block / bits)) % 2 != 0 {
                            0
                        } else {
                            element(&data, (i % (block / bits)) as usize, bytes)
                        }
                    }),
                );
                assert_eq!(
                    read(&mut c, "z0"),
                    expected,
                    "VL{vl}, block{block}, bits{bits}"
                );
                assert_eq!(*reads.borrow(), block / bits / 2);
            }
        }
    }
    let mut c = context(128);
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0xa5202020u32.to_le_bytes()).unwrap(),
    ));
    assert!(c.processing(&i).is_err());
}

#[test]
fn replicate_offsets_symbolic_inputs_and_taint_apply_to_every_complete_block() {
    for (word, offset, bits) in [
        (0xa4012020, 16, 8),
        (0xa4820020, 6, 16),
        (0xa4212020, 32, 8),
        (0xa4a20020, 6, 16),
    ] {
        let vl = 512;
        let mut c = context(vl);
        write(&mut c, "x2", 3u32.into());
        write(&mut c, "p0", predicate(vl, bits, |_| true));
        let mut memory = MemoryAccess::new(0x1000 + offset, bits / 8).unwrap();
        c.write_memory_area(memory.address(), &[0x12, 0x34], false)
            .unwrap();
        c.set_memory_taint(&memory, true).unwrap();
        let variable = c
            .symbolize_memory(&mut memory, "replicated element".into())
            .unwrap();
        execute(&mut c, word);
        let z0 = c.register("z0").unwrap();
        assert!(c.is_register_tainted(&z0).unwrap());
        let output = c.register_ast(&z0).unwrap();
        c.set_concrete_variable_value(&variable, 0x77u32.into())
            .unwrap();
        let block = if word & 0x200000 != 0 { 256 } else { 128 };
        let expected = pack(
            bits,
            (0..vl / bits).map(|i| {
                if i % (block / bits) == 0 {
                    0x77
                } else if bits == 8 && i % (block / bits) == 1 {
                    0x34
                } else {
                    0
                }
            }),
        );
        assert_eq!(output.evaluate(), expected);
    }
}

#[test]
fn signed_scalar_replication_extends_each_active_lane_and_reads_once() {
    for vl in [128, 384, 2048] {
        for (word, source_bits, bits) in [
            (0x85c0c020, 8, 16),
            (0x85c0a020, 8, 32),
            (0x85c08020, 8, 64),
            (0x8540a020, 16, 32),
            (0x85408020, 16, 64),
            (0x84c08020, 32, 64),
        ] {
            let mut c = context(vl);
            c.write_memory_area(0x1000, &[0x80, 0xff, 0xff, 0xff], false)
                .unwrap();
            write(&mut c, "p0", predicate(vl, bits, |i| i % 2 == 0));
            let mut memory = MemoryAccess::new(0x1000, source_bits / 8).unwrap();
            c.set_memory_taint(&memory, true).unwrap();
            let variable = c
                .symbolize_memory(&mut memory, "signed scalar".into())
                .unwrap();
            let reads = Rc::new(RefCell::new(0));
            let captured = reads.clone();
            c.on_memory_read(CallbackId(303), move |_, _| {
                *captured.borrow_mut() += 1;
                Ok(())
            });
            execute(&mut c, word);
            assert_eq!(*reads.borrow(), 1);
            let mask = u64::MAX >> (64 - bits);
            assert_eq!(
                read(&mut c, "z0"),
                pack(
                    bits,
                    (0..vl / bits).map(|i| if i % 2 == 0 {
                        (-128i64 as u64) & mask
                    } else {
                        0
                    })
                )
            );
            let z0 = c.register("z0").unwrap();
            assert!(c.is_register_tainted(&z0).unwrap());
            let output = c.register_ast(&z0).unwrap();
            c.set_concrete_variable_value(&variable, 0x7fu32.into())
                .unwrap();
            assert_eq!(
                output.evaluate(),
                pack(
                    bits,
                    (0..vl / bits).map(|i| if i % 2 == 0 { 127 } else { 0 })
                )
            );
            write(&mut c, "p0", 0u32.into());
            *reads.borrow_mut() = 0;
            execute(&mut c, word);
            assert_eq!(*reads.borrow(), 0);
            assert_eq!(read(&mut c, "z0"), 0u32.into());
            assert!(!c.is_register_tainted(&z0).unwrap());
        }
    }
}

#[test]
fn nontemporal_contiguous_transfers_use_vl_and_scaled_scalar_offsets() {
    for vl in [128, 384, 2048] {
        for size in 0..4 {
            let bits = 8 << size;
            let bytes = (bits / 8) as usize;
            let mut c = context(vl);
            let data = (0..vl / 8).map(|i| (i * 31 + 9) as u8).collect::<Vec<_>>();
            c.write_memory_area(0x1000, &data, false).unwrap();
            write(&mut c, "p0", predicate(vl, bits, |i| i % 2 == 0));
            write(&mut c, "x1", (0x1000 + vl / 8).into());
            execute(&mut c, 0xa40fe020 | (size << 23));
            assert_eq!(
                read(&mut c, "z0"),
                pack(
                    bits,
                    (0..vl / bits).map(|i| if i % 2 == 0 {
                        element(&data, i as usize, bytes)
                    } else {
                        0
                    })
                )
            );
            write(&mut c, "x1", 0x2000u32.into());
            execute(&mut c, 0xe411e020 | (size << 23));
            let output = c
                .read_memory_area(0x2000 + u64::from(vl / 8), data.len(), false)
                .unwrap();
            for (i, b) in output.iter().enumerate() {
                assert_eq!(
                    *b,
                    if (i / bytes).is_multiple_of(2) {
                        data[i]
                    } else {
                        0
                    }
                );
            }
            write(&mut c, "x1", (0x1000 - 3 * bits / 8).into());
            write(&mut c, "x2", 3u32.into());
            execute(&mut c, 0xa402c020 | (size << 23));
            assert_eq!(
                read(&mut c, "z0"),
                pack(
                    bits,
                    (0..vl / bits).map(|i| if i % 2 == 0 {
                        element(&data, i as usize, bytes)
                    } else {
                        0
                    })
                )
            );
        }
    }
}

#[test]
fn nontemporal_gathers_zero_extend_word_bases_and_sign_extend_loaded_data() {
    for vl in [128, 384, 2048] {
        for (word, source_bits, bits, signed) in [
            (0x8402a020, 8, 32, false),
            (0xc482c020, 16, 64, false),
            (0x84028020, 8, 32, true),
            (0xc4028020, 8, 64, true),
            (0x84828020, 16, 32, true),
            (0xc4828020, 16, 64, true),
            (0xc5028020, 32, 64, true),
        ] {
            let mut c = context(vl);
            let n = vl / bits;
            let addresses = (0..n)
                .map(|i| 0x1000 + u64::from((n - i) * 16))
                .collect::<Vec<_>>();
            write(&mut c, "z1", pack(bits, addresses.iter().copied()));
            write(&mut c, "x2", 7u32.into());
            write(&mut c, "p0", predicate(vl, bits, |i| i % 2 == 0));
            for address in &addresses {
                c.write_memory_area(*address + 7, &[0x80, 0xff, 0xff, 0xff], false)
                    .unwrap();
            }
            let mut memory = MemoryAccess::new(addresses[0] + 7, source_bits / 8).unwrap();
            let variable = c
                .symbolize_memory(&mut memory, "gathered element".into())
                .unwrap();
            c.set_memory_taint(&memory, true).unwrap();
            let reads = Rc::new(RefCell::new(Vec::new()));
            let captured = reads.clone();
            c.on_memory_read(CallbackId(304), move |_, m| {
                captured.borrow_mut().push(m.address());
                Ok(())
            });
            execute(&mut c, word);
            let mask = u64::MAX >> (64 - bits);
            let expected = if signed {
                -128i64 as u64 & mask
            } else {
                if source_bits == 8 { 0x80 } else { 0xff80 }
            };
            assert_eq!(
                read(&mut c, "z0"),
                pack(bits, (0..n).map(|i| if i % 2 == 0 { expected } else { 0 }))
            );
            assert_eq!(
                *reads.borrow(),
                addresses
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| i % 2 == 0)
                    .map(|(_, a)| *a + 7)
                    .collect::<Vec<_>>()
            );
            let z0 = c.register("z0").unwrap();
            assert!(c.is_register_tainted(&z0).unwrap());
            let output = c.register_ast(&z0).unwrap();
            c.set_concrete_variable_value(&variable, 0x7fu32.into())
                .unwrap();
            assert_eq!(
                output.evaluate(),
                pack(
                    bits,
                    (0..n).map(|i| if i == 0 {
                        0x7f
                    } else if i % 2 == 0 {
                        expected
                    } else {
                        0
                    })
                )
            );
        }
    }
}

#[test]
fn nontemporal_scatters_truncate_to_memory_width_and_preserve_symbolic_masks() {
    for (word, bits, bytes) in [
        (0xe4422020, 32, 1),
        (0xe4822020, 64, 2),
        (0xe5422020, 32, 4),
        (0xe5822020, 64, 8),
    ] {
        let vl = 384;
        let mut c = context(vl);
        let addresses = (0..vl / bits)
            .map(|i| 0x1000 + u64::from(i * 16))
            .collect::<Vec<_>>();
        write(&mut c, "z1", pack(bits, addresses.iter().copied()));
        write(
            &mut c,
            "z0",
            pack(
                bits,
                (0..vl / bits).map(|i| 0xfedcba9876543200 + u64::from(i)),
            ),
        );
        write(&mut c, "x2", 5u32.into());
        write(&mut c, "p0", predicate(vl, bits, |i| i % 2 == 0));
        let mask = c
            .symbolize_register(&c.register("p0").unwrap(), "scatter mask".into())
            .unwrap();
        for address in &addresses {
            c.write_memory_area(*address + 5, &[0xaa; 8], false)
                .unwrap();
        }
        execute(&mut c, word);
        for (i, address) in addresses.iter().enumerate() {
            let actual = c
                .read_memory_area(*address + 5, bytes as usize, false)
                .unwrap();
            let expected = if i % 2 == 0 {
                (0xfedcba9876543200u64 + i as u64).to_le_bytes()[..bytes as usize].to_vec()
            } else {
                vec![0xaa; bytes as usize]
            };
            assert_eq!(actual, expected);
        }
        let memory = c
            .memory_ast(&mut MemoryAccess::new(addresses[1] + 5, bytes).unwrap())
            .unwrap();
        c.set_concrete_variable_value(&mask, predicate(vl, bits, |_| true))
            .unwrap();
        assert_eq!(
            memory.evaluate(),
            (BigUint::from(0xfedcba9876543201u64) & ((BigUint::from(1u32) << (bytes * 8)) - 1u32))
        );
    }
}
