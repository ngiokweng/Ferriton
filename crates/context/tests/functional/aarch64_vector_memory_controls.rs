//! Scalable memory byte order, tagged pointers, SP alignment and control dependencies.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn write(c: &mut ArmContext, name: &str, value: impl Into<BigUint>) {
    c.write_register(&c.register(name).unwrap(), &value.into(), false)
        .unwrap();
}
fn read(c: &mut ArmContext, name: &str) -> BigUint {
    c.read_register(&c.register(name).unwrap(), false).unwrap()
}
fn context(vl: u32, sme: bool) -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    c.set_sve_vector_length(vl).unwrap();
    c.set_sme_vector_length(vl).unwrap();
    if sme {
        assert_eq!(execute(&mut c, 0xd503477f), ExecutionFault::NoFault);
    }
    write(&mut c, "x1", 0x1000u32);
    write(&mut c, "p0", (BigUint::from(1u32) << (vl / 8)) - 1u32);
    write(&mut c, "ffr", (BigUint::from(1u32) << (vl / 8)) - 1u32);
    write(&mut c, "sctlr_el1", 1u64 << 25);
    c
}
fn execute(c: &mut ArmContext, word: u32) -> ExecutionFault {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    c.processing(&i)
        .unwrap_or_else(|e| panic!("{word:08x} {}: {e}", i.borrow().disassembly()))
}
fn memory(address: u64, bytes: u32) -> MemoryAccess {
    let mut memory = MemoryAccess::new(address, 1).unwrap();
    memory.range_mut().set_bits(bytes * 8 - 1, 0).unwrap();
    memory
}
fn pack(values: &[BigUint], bits: u32) -> BigUint {
    values
        .iter()
        .enumerate()
        .fold(BigUint::default(), |v, (i, x)| v | (x << (i as u32 * bits)))
}
fn element(bytes: &[u8], big_endian: bool, bits: u32, signed: bool) -> BigUint {
    let raw = if big_endian {
        BigUint::from_bytes_be(bytes)
    } else {
        BigUint::from_bytes_le(bytes)
    };
    if signed && raw.bit((bytes.len() * 8 - 1) as u64) {
        raw | (((BigUint::from(1u32) << (bits - bytes.len() as u32 * 8)) - 1u32)
            << (bytes.len() as u32 * 8))
    } else {
        raw
    }
}

#[test]
fn contiguous_first_nonfaulting_and_scalar_replicate_loads_keep_symbolic_element_byte_order() {
    for vl in [128, 384, 2048] {
        for (word, bytes, bits, signed, replicate, ffr) in [
            (0xa4a0a020u32, 2usize, 16u32, false, false, false),
            (0xa480a020, 4, 64, true, false, false),
            (0xa55f6020, 4, 32, false, false, true),
            (0xa4d0a020, 2, 32, false, false, true),
            (0x8540c020, 4, 32, false, true, false),
        ] {
            let mut c = context(vl, false);
            let data = (0..vl as usize / 8)
                .map(|i| (i * 17 + 0x81) as u8)
                .collect::<Vec<_>>();
            c.write_memory_area(0x1000, &data, false).unwrap();
            let control = c
                .symbolize_register(&c.register("sctlr_el1").unwrap(), "vector-ee".into())
                .unwrap();
            c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
                .unwrap();
            assert_eq!(execute(&mut c, word), ExecutionFault::NoFault);
            let output = c.register_ast(&c.register("z0").unwrap()).unwrap();
            for big_endian in [true, false] {
                c.set_concrete_variable_value(
                    &control,
                    if big_endian { 1u64 << 25 } else { 0 }.into(),
                )
                .unwrap();
                let values = (0..vl as usize / bits as usize)
                    .map(|lane| {
                        let at = if replicate { 0 } else { lane * bytes };
                        element(&data[at..at + bytes], big_endian, bits, signed)
                    })
                    .collect::<Vec<_>>();
                assert_eq!(
                    output.evaluate(),
                    pack(&values, bits),
                    "{word:08x} VL{vl} BE{big_endian}"
                );
            }
            assert!(c.is_register_tainted(&c.register("z0").unwrap()).unwrap());
            if ffr {
                assert!(!c.is_register_tainted(&c.register("ffr").unwrap()).unwrap());
                assert_eq!(
                    read(&mut c, "ffr"),
                    (BigUint::from(1u32) << (vl / 8)) - 1u32
                );
            }
        }
    }
}

#[test]
fn scalable_stores_reverse_each_element_before_predicate_preservation() {
    for vl in [128, 384] {
        let mut c = context(vl, false);
        let values = (0..vl / 16)
            .map(|i| BigUint::from(0x1234u32 + i))
            .collect::<Vec<_>>();
        write(&mut c, "z0", pack(&values, 16));
        write(
            &mut c,
            "p0",
            (0..vl / 16)
                .filter(|i| i % 2 == 0)
                .fold(BigUint::default(), |v, i| {
                    v | (BigUint::from(1u32) << (i * 2))
                }),
        );
        c.write_memory_area(0x1000, &vec![0xcc; vl as usize / 8], false)
            .unwrap();
        let predicate = c
            .symbolize_register(&c.register("p0").unwrap(), "store-mask".into())
            .unwrap();
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "store-ee".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        assert_eq!(execute(&mut c, 0xe4a0e020), ExecutionFault::NoFault);
        let output = c.memory_ast(&mut memory(0x1000, vl / 8)).unwrap();
        for big_endian in [true, false] {
            c.set_concrete_variable_value(&control, if big_endian { 1u64 << 25 } else { 0 }.into())
                .unwrap();
            let bytes = (0..vl / 16)
                .flat_map(|lane| {
                    if lane % 2 == 0 {
                        let value = 0x1234u16 + lane as u16;
                        if big_endian {
                            value.to_be_bytes()
                        } else {
                            value.to_le_bytes()
                        }
                    } else {
                        [0xcc; 2]
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(output.evaluate(), BigUint::from_bytes_le(&bytes));
        }
        c.set_concrete_variable_value(&predicate, 0u32.into())
            .unwrap();
        assert_eq!(
            output.evaluate(),
            BigUint::from_bytes_le(&vec![0xcc; vl as usize / 8])
        );
        assert!(c.is_memory_tainted(&memory(0x1000, vl / 8)).unwrap());
    }
}

#[test]
fn structure_and_block_replicate_forms_reverse_elements_without_permuting_lanes() {
    for vl in [128, 384] {
        for count in 2..=4u32 {
            for size in 0..4 {
                let bits = 8 << size;
                let bytes = bits as usize / 8;
                let mut c = context(vl, false);
                let data = (0..count * vl / 8)
                    .map(|i| (i * 13 + 7) as u8)
                    .collect::<Vec<_>>();
                c.write_memory_area(0x1000, &data, false).unwrap();
                let control = c
                    .symbolize_register(&c.register("sctlr_el1").unwrap(), "structure-ee".into())
                    .unwrap();
                assert_eq!(
                    execute(&mut c, 0xa400e020 | ((count - 1) << 21) | (size << 23)),
                    ExecutionFault::NoFault
                );
                let outputs = (0..count)
                    .map(|i| {
                        c.register_ast(&c.register(&format!("z{i}")).unwrap())
                            .unwrap()
                    })
                    .collect::<Vec<_>>();
                for big_endian in [true, false] {
                    c.set_concrete_variable_value(
                        &control,
                        if big_endian { 1u64 << 25 } else { 0 }.into(),
                    )
                    .unwrap();
                    for r in 0..count {
                        let values = (0..vl / bits)
                            .map(|lane| {
                                let at = (lane * count + r) as usize * bytes;
                                element(&data[at..at + bytes], big_endian, bits, false)
                            })
                            .collect::<Vec<_>>();
                        assert_eq!(outputs[r as usize].evaluate(), pack(&values, bits));
                    }
                }
                c.set_concrete_variable_value(&control, (1u64 << 25).into())
                    .unwrap();
                write(&mut c, "x1", 0x2000u32);
                assert_eq!(
                    execute(&mut c, 0xe410e020 | ((count - 1) << 21) | (size << 23)),
                    ExecutionFault::NoFault
                );
                assert_eq!(c.read_memory_area(0x2000, data.len(), false).unwrap(), data);
            }
        }
        let mut c = context(vl, false);
        let data = (0..16).map(|i| (i * 17 + 3) as u8).collect::<Vec<_>>();
        c.write_memory_area(0x1000, &data, false).unwrap();
        assert_eq!(execute(&mut c, 0xa4802020), ExecutionFault::NoFault);
        let values = (0..vl as usize / 16)
            .map(|lane| element(&data[(lane % 8) * 2..(lane % 8) * 2 + 2], true, 16, false))
            .collect::<Vec<_>>();
        assert_eq!(read(&mut c, "z0"), pack(&values, 16));
    }
}

#[test]
fn tagged_gather_scatter_preserve_symbolic_base_and_control_in_memory_arrays() {
    for upper in [false, true] {
        let mut c = context(128, false);
        for mode in [Mode::MemoryArray, Mode::SymbolizeLoad, Mode::SymbolizeStore] {
            c.set_mode(mode, true);
        }
        let address = if upper { 0xfffffffffffff000u64 } else { 0x1000 };
        let other = address.wrapping_add(0x400);
        for (at, byte) in [(address, 0x11u8), (other, 0x22)] {
            c.write_memory_area(at, &[byte; 16], false).unwrap();
            for offset in 0..16 {
                c.concretize_memory(&MemoryAccess::new(at.wrapping_add(offset), 1).unwrap())
                    .unwrap();
            }
        }
        write(
            &mut c,
            "x1",
            (address & 0x00ffffffffffffff) | 0xab00000000000000u64,
        );
        write(&mut c, "tcr_el1", 1u64 << if upper { 38 } else { 37 });
        write(
            &mut c,
            "z2",
            pack(&[0u32.into(), 2u32.into(), 1u32.into(), 3u32.into()], 32),
        );
        let base = c
            .symbolize_register(&c.register("x1").unwrap(), "tagged-gather".into())
            .unwrap();
        c.set_register_taint(&c.register("tcr_el1").unwrap(), true)
            .unwrap();
        c.on_memory_read(CallbackId(3), |_, _| Ok(()));
        assert_eq!(execute(&mut c, 0x85224020), ExecutionFault::NoFault);
        let loaded = c.register_ast(&c.register("z0").unwrap()).unwrap();
        assert_eq!(loaded.evaluate(), BigUint::from_bytes_le(&[0x11; 16]));
        c.set_concrete_variable_value(
            &base,
            ((other & 0x00ffffffffffffff) | 0xcd00000000000000u64).into(),
        )
        .unwrap();
        assert_eq!(loaded.evaluate(), BigUint::from_bytes_le(&[0x22; 16]));
        assert!(c.is_register_tainted(&c.register("z0").unwrap()).unwrap());
        write(
            &mut c,
            "z0",
            pack(
                &[
                    0x12345678u32.into(),
                    0x9abcdef0u32.into(),
                    0x11223344u32.into(),
                    0x55667788u32.into(),
                ],
                32,
            ),
        );
        assert_eq!(execute(&mut c, 0xe5628020), ExecutionFault::NoFault);
        let expected = [0x12345678u32, 0x11223344, 0x9abcdef0, 0x55667788]
            .iter()
            .flat_map(|v| v.to_be_bytes())
            .collect::<Vec<_>>();
        assert_eq!(c.read_memory_area(other, 16, false).unwrap(), expected);
    }
}

#[test]
fn sme_slices_apply_symbolic_endianness_and_tagged_addresses() {
    for vl in [128, 384] {
        let mut c = context(vl, true);
        let data = (0..vl / 8)
            .map(|i| (i * 17 + 0x81) as u8)
            .collect::<Vec<_>>();
        c.write_memory_area(0x1000, &data, false).unwrap();
        write(&mut c, "x1", 0xab00000000001000u64);
        write(&mut c, "tcr_el1", 1u64 << 37);
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "sme-ee".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        assert_eq!(execute(&mut c, 0xe05f0020), ExecutionFault::NoFault);
        let row = c.register_ast(&c.register("za_row0").unwrap()).unwrap();
        for big_endian in [true, false] {
            c.set_concrete_variable_value(&control, if big_endian { 1u64 << 25 } else { 0 }.into())
                .unwrap();
            let values = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| element(b, big_endian, 16, false))
                .collect::<Vec<_>>();
            assert_eq!(row.evaluate(), pack(&values, 16));
        }
        c.set_concrete_variable_value(&control, (1u64 << 25).into())
            .unwrap();
        write(&mut c, "x1", 0xcd00000000002000u64);
        assert_eq!(execute(&mut c, 0xe07f0020), ExecutionFault::NoFault);
        assert_eq!(c.read_memory_area(0x2000, data.len(), false).unwrap(), data);
        assert!(c.is_memory_tainted(&memory(0x2000, vl / 8)).unwrap());
    }
}

#[test]
fn scalable_sp_alignment_checks_precede_data_access_even_for_inactive_predicates() {
    for (word, sme) in [
        (0xa4a0a3e0u32, false),
        (0xa4a0e3e0, false),
        (0xa4bf63e0, false),
        (0xa4b0a3e0, false),
        (0x858043e0, false),
        (0xe58043e0, false),
        (0xe05f03e0, true),
    ] {
        for active in [false, true] {
            let mut c = context(128, sme);
            write(&mut c, "sp", 0x1002u32);
            write(&mut c, "pc", 0x4000u32);
            write(&mut c, "sctlr_el1", 8u32);
            if !active {
                write(&mut c, "p0", 0u32);
            }
            let control = c
                .symbolize_register(&c.register("sctlr_el1").unwrap(), "sa-control".into())
                .unwrap();
            c.on_memory_read(CallbackId(1), |_, _| Err("SP check read data".into()));
            c.on_memory_write(CallbackId(2), |_, _, _| Err("SP check wrote data".into()));
            assert_eq!(
                execute(&mut c, word),
                ExecutionFault::AlignmentFault,
                "{word:08x}"
            );
            assert_eq!(read(&mut c, "pc"), 0x4000u32.into());
            let path = c.path_predicate().unwrap();
            assert!(path.evaluate() != BigUint::default());
            c.set_concrete_variable_value(&control, 0u32.into())
                .unwrap();
            assert_eq!(path.evaluate(), BigUint::default());
        }
    }
}

#[test]
fn whole_vector_and_predicate_transfers_use_bytes_independent_of_endianness() {
    let mut c = context(384, false);
    let data = (0..48).map(|i| (i * 13 + 7) as u8).collect::<Vec<_>>();
    c.write_memory_area(0x1000, &data, false).unwrap();
    write(&mut c, "sp", 0xab00000000001000u64);
    write(&mut c, "tcr_el1", 1u64 << 37);
    assert_eq!(execute(&mut c, 0x858043e0), ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "z0"), BigUint::from_bytes_le(&data));
    write(&mut c, "sp", 0xcd00000000002000u64);
    assert_eq!(execute(&mut c, 0xe58043e0), ExecutionFault::NoFault);
    assert_eq!(c.read_memory_area(0x2000, data.len(), false).unwrap(), data);
    assert_eq!(execute(&mut c, 0x85800020), ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "p0"), BigUint::from_bytes_le(&data[..6]));
    write(&mut c, "x1", 0x3000u32);
    assert_eq!(execute(&mut c, 0xe5800020), ExecutionFault::NoFault);
    assert_eq!(c.read_memory_area(0x3000, 6, false).unwrap(), data[..6]);
}

#[test]
fn element_alignment_checks_use_memory_width_and_honor_inactive_predicates() {
    for (word, bytes, sme) in [
        (0xa4a0a020u32, 2u32, false),
        (0xe4a0e020, 2, false),
        (0xa480a020, 4, false),
        (0x8540c020, 4, false),
        (0xa4802020, 2, false),
        (0xa4a0e020, 2, false),
        (0xe4b0e020, 2, false),
        (0xe05f0020, 2, true),
        (0xe07f0020, 2, true),
        (0xe1df0020, 16, true),
    ] {
        for residue in 1..bytes {
            for (enabled, active) in [(true, true), (false, true), (true, false)] {
                let mut c = context(128, sme);
                c.write_memory_area(0x1000, &[0x11; 64], false).unwrap();
                write(&mut c, "x1", 0x1000u32 + residue);
                write(&mut c, "sctlr_el1", if enabled { 2u32 } else { 0 });
                write(&mut c, "pc", 0x4000u32);
                write(&mut c, "z0", 0xa5u32);
                if !active {
                    write(&mut c, "p0", 0u32);
                }
                let fault = execute(&mut c, word);
                if enabled && active {
                    assert_eq!(fault, ExecutionFault::AlignmentFault, "{word:08x}");
                    assert_eq!(read(&mut c, "pc"), 0x4000u32.into());
                    assert_eq!(read(&mut c, "z0"), 0xa5u32.into());
                    assert_eq!(c.read_memory_area(0x1000, 64, false).unwrap(), [0x11; 64]);
                    assert!(c.aarch64_data_abort().unwrap().is_none());
                } else {
                    assert_eq!(fault, ExecutionFault::NoFault, "{word:08x}");
                    assert_eq!(read(&mut c, "pc"), 0x4004u32.into());
                }
            }
        }
    }
    let mut c = context(128, false);
    write(&mut c, "sp", 0x1001u32);
    write(&mut c, "sctlr_el1", 2u32);
    assert_eq!(execute(&mut c, 0x858043e0), ExecutionFault::NoFault);
    assert_eq!(execute(&mut c, 0xe58043e0), ExecutionFault::NoFault);
}

#[test]
fn first_nonfaulting_alignment_keeps_symbolic_controls_in_ffr_and_fault_paths() {
    let mut c = context(128, false);
    c.write_memory_area(0x1000, &[0x11; 32], false).unwrap();
    write(
        &mut c,
        "z2",
        pack(&[0u32.into(), 5u32.into(), 8u32.into(), 12u32.into()], 32),
    );
    write(&mut c, "sctlr_el1", 2u32);
    let control = c
        .symbolize_register(
            &c.register("sctlr_el1").unwrap(),
            "alignment-control".into(),
        )
        .unwrap();
    c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
        .unwrap();
    assert_eq!(execute(&mut c, 0x85026020), ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "ffr"), 15u32.into());
    assert_eq!(read(&mut c, "z0"), 0x11111111u32.into());
    assert!(c.aarch64_data_abort().unwrap().is_none());
    assert!(c.is_register_tainted(&c.register("ffr").unwrap()).unwrap());
    let data = c.register_ast(&c.register("z0").unwrap()).unwrap();
    let ffr = c.register_ast(&c.register("ffr").unwrap()).unwrap();
    c.set_concrete_variable_value(&control, 0u32.into())
        .unwrap();
    assert_eq!(data.evaluate(), BigUint::from_bytes_le(&[0x11; 16]));
    assert_eq!(ffr.evaluate(), 0xffffu32.into());

    let mut c = context(128, false);
    write(&mut c, "x1", 0x1001u32);
    write(&mut c, "sctlr_el1", 2u32);
    write(&mut c, "z0", 0x55u32);
    write(&mut c, "pc", 0x4000u32);
    let control = c
        .symbolize_register(&c.register("sctlr_el1").unwrap(), "first-alignment".into())
        .unwrap();
    assert_eq!(execute(&mut c, 0xa55f6020), ExecutionFault::AlignmentFault);
    assert_eq!(read(&mut c, "z0"), 0x55u32.into());
    assert_eq!(read(&mut c, "ffr"), 0xffffu32.into());
    assert_eq!(read(&mut c, "pc"), 0x4000u32.into());
    let path = c.path_predicate().unwrap();
    assert!(path.evaluate() != BigUint::default());
    c.set_concrete_variable_value(&control, 0u32.into())
        .unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
    write(&mut c, "sctlr_el1", 2u32);
    assert_eq!(execute(&mut c, 0xa550a020), ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "z0"), 0u32.into());
    assert_eq!(read(&mut c, "ffr"), 0u32.into());
}

#[test]
fn sme_quadword_slices_preserve_orientation_predicates_symbols_and_byte_order() {
    for vl in [128, 384, 2048] {
        for vertical in [false, true] {
            let mut c = context(vl, true);
            let dim = vl / 128;
            let tile = if vertical { 5 } else { 3 };
            let index = dim - 1;
            write(&mut c, if vertical { "w14" } else { "w13" }, index);
            write(&mut c, "x2", 4u32);
            write(&mut c, "p2", (BigUint::from(1u32) << (vl / 8)) - 1u32);
            let address = if vertical { 0x1000 } else { 0x1040 };
            let data = (0..vl / 8)
                .map(|i| (i * 17 + 0x81) as u8)
                .collect::<Vec<_>>();
            c.write_memory_area(address, &data, false).unwrap();
            let input = c
                .symbolize_memory(&mut memory(address, 16), "sme-q-data".into())
                .unwrap();
            c.set_memory_taint(&memory(address, 16), true).unwrap();
            let predicate = c
                .symbolize_register(
                    &c.register(if vertical { "p0" } else { "p2" }).unwrap(),
                    "sme-q-mask".into(),
                )
                .unwrap();
            let load = if vertical { 0xe1dfc025 } else { 0xe1c22823 };
            assert_eq!(execute(&mut c, load), ExecutionFault::NoFault);
            let expected = data
                .as_chunks::<16>()
                .0
                .iter()
                .map(|b| BigUint::from_bytes_be(b))
                .collect::<Vec<_>>();
            for row in 0..dim {
                let expected_row = if vertical {
                    &expected[row as usize] << (index * 128)
                } else if row == index {
                    pack(&expected, 128)
                } else {
                    BigUint::default()
                };
                assert_eq!(
                    read(&mut c, &format!("za_row{}", tile + row * 16)),
                    expected_row
                );
            }
            let affected = format!("za_row{}", tile + if vertical { 0 } else { index * 16 });
            assert!(
                c.is_register_tainted(&c.register(&affected).unwrap())
                    .unwrap()
            );
            let output = c.register_ast(&c.register(&affected).unwrap()).unwrap();
            c.set_concrete_variable_value(&input, 0x1234u32.into())
                .unwrap();
            let low = BigUint::from_bytes_be(&0x1234u128.to_le_bytes());
            let changed = if vertical {
                low << (index * 128)
            } else {
                let mut changed = expected.clone();
                changed[0] = low;
                pack(&changed, 128)
            };
            assert_eq!(output.evaluate(), changed);
            c.set_concrete_variable_value(&predicate, 0u32.into())
                .unwrap();
            assert_eq!(output.evaluate(), BigUint::default());
            c.set_concrete_variable_value(&predicate, (BigUint::from(1u32) << (vl / 8)) - 1u32)
                .unwrap();
            c.set_concrete_variable_value(&input, BigUint::from_bytes_le(&data[..16]))
                .unwrap();
            write(&mut c, "x1", 0x2000u32);
            let store = if vertical { 0xe1ffc025 } else { 0xe1e22823 };
            assert_eq!(execute(&mut c, store), ExecutionFault::NoFault);
            let address = if vertical { 0x2000 } else { 0x2040 };
            assert_eq!(
                c.read_memory_area(address, data.len(), false).unwrap(),
                data
            );
            assert!(c.is_memory_tainted(&memory(address, 16)).unwrap());
        }
    }
}
