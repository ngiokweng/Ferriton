//! Ordinary data transfers checked against Arm's element byte order and alignment rules.

use ferriton_arm_context_core::{
    Aarch64MemoryFaultAccess, Architecture, ArmContext, CallbackId, ExecutionFault,
    InstructionHandle,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    context.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    write(&mut context, "x1", 0x1000u32);
    write(&mut context, "pc", 0x4000u32);
    context
}

fn write(c: &mut ArmContext, name: &str, value: impl Into<BigUint>) {
    c.write_register(&c.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn read(c: &mut ArmContext, name: &str) -> BigUint {
    c.read_register(&c.register(name).unwrap(), false).unwrap()
}

fn execute(c: &mut ArmContext, word: u32, fault: ExecutionFault) -> InstructionHandle {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&instruction)
            .unwrap_or_else(|e| panic!("{word:08x}: {e}")),
        fault,
        "{}",
        instruction.borrow().disassembly()
    );
    instruction
}

fn element(bytes: &[u8], big_endian: bool, bits: u32, signed: bool) -> BigUint {
    let raw = if big_endian {
        BigUint::from_bytes_be(bytes)
    } else {
        BigUint::from_bytes_le(bytes)
    };
    let source_bits = bytes.len() as u32 * 8;
    if signed && raw.bit(u64::from(source_bits - 1)) {
        raw | (((BigUint::from(1u32) << (bits - source_bits)) - 1u32) << source_bits)
    } else {
        raw
    }
}

#[test]
fn scalar_and_simd_loads_keep_symbolic_byte_order_before_extension() {
    for (word, destination, bytes, bits, signed) in [
        (0xf9400020, "x0", 8, 64, false),
        (0xb9400020, "w0", 4, 32, false),
        (0x3dc00020, "q0", 16, 128, false),
        (0x7d400020, "h0", 2, 16, false),
        (0x39800020, "x0", 1, 64, true),
        (0x79800020, "x0", 2, 64, true),
        (0xb9800020, "x0", 4, 64, true),
        (0xf8400820, "x0", 8, 64, false),
        (0xf85ff020, "x0", 8, 64, false),
        (0xb89ff020, "x0", 4, 64, true),
    ] {
        let mut c = context();
        let data: Vec<_> = (0..bytes).map(|i| (i * 23 + 0x81) as u8).collect();
        let address = if word == 0xf85ff020 || word == 0xb89ff020 {
            0xfff
        } else {
            0x1000
        };
        c.write_memory_area(address, &data, false).unwrap();
        write(&mut c, "sctlr_el1", 1u64 << 25);
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "EE".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        execute(&mut c, word, ExecutionFault::NoFault);
        let result = c.register_ast(&c.register(destination).unwrap()).unwrap();
        for big_endian in [true, false] {
            c.set_concrete_variable_value(&control, if big_endian { 1u64 << 25 } else { 0 }.into())
                .unwrap();
            assert_eq!(
                result.evaluate(),
                element(&data, big_endian, bits, signed),
                "{word:08x}"
            );
        }
        assert_eq!(
            c.is_register_tainted(&c.register(destination).unwrap())
                .unwrap(),
            bytes > 1
        );
    }
}

#[test]
fn pairs_reverse_bytes_inside_each_register_and_use_element_alignment() {
    for (word, names, bytes, bits, signed) in [
        (0xa9400820, ["x0", "x2"], 8, 64, false),
        (0x29400820, ["w0", "w2"], 4, 32, false),
        (0xad400820, ["q0", "q2"], 16, 128, false),
        (0x69400820, ["x0", "x2"], 4, 64, true),
        (0x6c400820, ["d0", "d2"], 8, 64, false),
    ] {
        let mut c = context();
        // Aligned to an element, deliberately unaligned to the aggregate pair.
        let address = 0x1000 + bytes as u64;
        write(&mut c, "x1", address);
        let data: Vec<_> = (0..bytes * 2).map(|i| (i * 31 + 0x83) as u8).collect();
        c.write_memory_area(address, &data, false).unwrap();
        write(&mut c, "sctlr_el1", (1u64 << 25) | 2);
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "pair EE/A".into())
            .unwrap();
        let input = c
            .symbolize_memory(
                &mut MemoryAccess::new(address, (bytes * 2) as u32).unwrap(),
                "pair data".into(),
            )
            .unwrap();
        execute(&mut c, word, ExecutionFault::NoFault);
        let results: Vec<_> = names
            .iter()
            .map(|name| c.register_ast(&c.register(name).unwrap()).unwrap())
            .collect();
        for big_endian in [true, false] {
            c.set_concrete_variable_value(
                &control,
                ((if big_endian { 1u64 << 25 } else { 0 }) | 2).into(),
            )
            .unwrap();
            for (index, result) in results.iter().enumerate() {
                assert_eq!(
                    result.evaluate(),
                    element(
                        &data[index * bytes..(index + 1) * bytes],
                        big_endian,
                        bits,
                        signed
                    ),
                    "{word:08x}"
                );
            }
        }
        c.set_concrete_variable_value(&input, 0u32.into()).unwrap();
        for result in results {
            assert_eq!(result.evaluate(), BigUint::default());
        }
    }
}

#[test]
fn stores_retain_source_and_endianness_dependencies_for_single_and_pair_accesses() {
    for (word, names, bytes) in [
        (0xf9000020, vec!["x0"], 8),
        (0x3d800020, vec!["q0"], 16),
        (0xa9000820, vec!["x0", "x2"], 8),
        (0xad000820, vec!["q0", "q2"], 16),
        (0x79000020, vec!["w0"], 2),
    ] {
        let mut c = context();
        let sources: Vec<Vec<_>> = (0..names.len())
            .map(|n| (0..bytes).map(|i| (i * 17 + n * 51 + 3) as u8).collect())
            .collect();
        for (name, source) in names.iter().zip(&sources) {
            write(&mut c, name, BigUint::from_bytes_le(source));
        }
        let input = c
            .symbolize_register(&c.register(names[0]).unwrap(), "store source".into())
            .unwrap();
        write(&mut c, "sctlr_el1", 1u64 << 25);
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "store EE".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        execute(&mut c, word, ExecutionFault::NoFault);
        let mut memory = MemoryAccess::new(0x1000, (bytes * names.len()) as u32).unwrap();
        let result = c.memory_ast(&mut memory).unwrap();
        for big_endian in [true, false] {
            c.set_concrete_variable_value(&control, if big_endian { 1u64 << 25 } else { 0 }.into())
                .unwrap();
            let expected: Vec<_> = sources
                .iter()
                .flat_map(|source| {
                    let mut source = source.clone();
                    if big_endian {
                        source.reverse();
                    }
                    source
                })
                .collect();
            assert_eq!(
                result.evaluate(),
                BigUint::from_bytes_le(&expected),
                "{word:08x}"
            );
        }
        c.set_concrete_variable_value(&input, 0u32.into()).unwrap();
        let expected: Vec<_> = sources
            .iter()
            .enumerate()
            .flat_map(|(i, source)| {
                if i == 0 {
                    vec![0; bytes]
                } else {
                    source.clone()
                }
            })
            .collect();
        assert_eq!(result.evaluate(), BigUint::from_bytes_le(&expected));
        assert!(c.is_memory_tainted(&memory).unwrap());
    }
}

#[test]
fn tagged_addresses_and_controls_remain_symbolic_through_read_callbacks() {
    for (base, tbi) in [
        (0xab00000000001000u64, 1u64 << 37),
        (0x42ffffffffff1000, 1u64 << 38),
    ] {
        let flat = if base & (1u64 << 55) != 0 {
            0xffffffffffff1000
        } else {
            0x1000
        };
        let mut c = context();
        c.set_mode(Mode::MemoryArray, true);
        c.set_mode(Mode::SymbolizeLoad, true);
        c.set_mode(Mode::TaintThroughPointers, true);
        write(&mut c, "x1", base);
        write(&mut c, "tcr_el1", tbi);
        c.write_memory_area(flat, &11u64.to_le_bytes(), false)
            .unwrap();
        c.write_memory_area(flat + 8, &29u64.to_le_bytes(), false)
            .unwrap();
        c.write_memory_area(base, &71u64.to_le_bytes(), false)
            .unwrap();
        let pointer = c
            .symbolize_register(&c.register("x1").unwrap(), "logical address".into())
            .unwrap();
        let control = c
            .symbolize_register(&c.register("tcr_el1").unwrap(), "TBI".into())
            .unwrap();
        c.set_register_taint(&c.register("tcr_el1").unwrap(), true)
            .unwrap();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let observed = seen.clone();
        c.on_memory_read(CallbackId(301), move |_, memory| {
            observed.borrow_mut().push(memory.address());
            Ok(())
        });
        execute(&mut c, 0xf9400020, ExecutionFault::NoFault);
        assert_eq!(*seen.borrow(), [flat]);
        c.clear_callbacks();
        let result = c.register_ast(&c.register("x0").unwrap()).unwrap();
        assert_eq!(result.evaluate(), 11u32.into());
        assert!(c.is_register_tainted(&c.register("x0").unwrap()).unwrap());
        c.set_concrete_variable_value(&pointer, (base + 8).into())
            .unwrap();
        assert_eq!(result.evaluate(), 29u32.into());
        c.set_concrete_variable_value(&pointer, base.into())
            .unwrap();
        c.set_concrete_variable_value(&control, 0u32.into())
            .unwrap();
        assert_eq!(result.evaluate(), 71u32.into());
    }
}

#[test]
fn tagged_pre_and_post_index_writeback_preserves_the_logical_pointer() {
    for (word, offset, bytes, loading) in [
        (0xa9c10820, 16, 16, true),
        (0xa9810820, 16, 16, false),
        (0xf8408420, 8, 8, true),
        (0xf8008420, 8, 8, false),
    ] {
        let mut c = context();
        let base = 0xab00000000001000u64;
        write(&mut c, "x1", base);
        write(&mut c, "tcr_el1", 1u64 << 37);
        write(&mut c, "x0", 17u32);
        write(&mut c, "x2", 31u32);
        c.on_memory_read(CallbackId(302), |_, _| Ok(()));
        execute(&mut c, word, ExecutionFault::NoFault);
        assert_eq!(read(&mut c, "x1"), (base + offset).into(), "{word:08x}");
        if !loading {
            let at = if bytes == 16 { 0x1010 } else { 0x1000 };
            assert_eq!(
                c.read_memory(&MemoryAccess::new(at, 8).unwrap(), false)
                    .unwrap(),
                17u32.into()
            );
        }
    }
}

#[test]
fn alignment_faults_precede_data_effects_and_writeback() {
    for word in [
        0xf9400020, 0xf9000020, 0xa9400820, 0xa9000820, 0x3dc00020, 0x3d800020, 0xa9c10820,
        0xa9810820,
    ] {
        let mut c = context();
        write(&mut c, "x1", 0x1001u32);
        write(&mut c, "x0", 41u32);
        write(&mut c, "x2", 59u32);
        write(&mut c, "sctlr_el1", 2u32);
        let control = c
            .symbolize_register(
                &c.register("sctlr_el1").unwrap(),
                "alignment enabled".into(),
            )
            .unwrap();
        let instruction = execute(&mut c, word, ExecutionFault::AlignmentFault);
        assert_eq!(read(&mut c, "pc"), 0x4000u32.into());
        assert_eq!(read(&mut c, "x1"), 0x1001u32.into());
        assert_eq!(read(&mut c, "x0"), 41u32.into());
        assert_eq!(read(&mut c, "x2"), 59u32.into());
        assert!(instruction.borrow().loads().is_empty());
        assert!(instruction.borrow().stores().is_empty());
        let path = c.path_predicate().unwrap();
        assert_ne!(path.evaluate(), BigUint::default());
        c.set_concrete_variable_value(&control, 0u32.into())
            .unwrap();
        assert_eq!(path.evaluate(), BigUint::default());
        execute(&mut c, word, ExecutionFault::NoFault);
    }
}

#[test]
fn stack_alignment_uses_the_original_sp_before_applying_an_offset() {
    for word in [0xf94007e0, 0xf90007e0] {
        let mut c = context();
        write(&mut c, "sp", 0x1008u32);
        write(&mut c, "sctlr_el1", 8u32);
        let instruction = execute(&mut c, word, ExecutionFault::AlignmentFault);
        assert!(instruction.borrow().loads().is_empty());
        assert!(instruction.borrow().stores().is_empty());
        write(&mut c, "sp", 0x1000u32);
        write(&mut c, "sctlr_el1", 10u32);
        execute(&mut c, word, ExecutionFault::NoFault);
    }
}

#[test]
fn refreshed_tagged_loads_check_the_final_flat_address_for_aborts() {
    let mut c = context();
    let base = 0xab00000000001000u64;
    write(&mut c, "x1", base);
    write(&mut c, "tcr_el1", 1u64 << 37);
    c.add_aarch64_memory_fault(0x1080, 8, Aarch64MemoryFaultAccess::Read)
        .unwrap();
    c.on_memory_read(CallbackId(303), move |owner, memory| {
        assert_eq!(memory.address(), 0x1000);
        owner.write_register(&owner.register("x1")?, &(base + 0x80).into(), false)
    });
    execute(&mut c, 0xf9400020, ExecutionFault::DataAbort);
    assert_eq!(c.aarch64_data_abort().unwrap().unwrap().address, 0x1080);
}

#[test]
fn signed_literal_word_neither_reads_nor_faults_on_the_next_word() {
    let mut c = context();
    c.write_memory_area(0x5000, &[0x80, 0x12, 0x34, 0x56], false)
        .unwrap();
    write(&mut c, "sctlr_el1", 1u64 << 25);
    c.add_aarch64_memory_fault(0x5004, 4, Aarch64MemoryFaultAccess::Read)
        .unwrap();
    let instruction = execute(&mut c, 0x98008002, ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "x2"), 0xffffffff80123456u64.into());
    assert_eq!(instruction.borrow().operands()[1].memory().size(), 4);
}

#[test]
fn structure_loads_apply_endianness_per_element_and_replicate_one_read() {
    for (word, count, bytes, replicate, sequential) in [
        (0x4c407560u32, 1, 2, false, true),
        (0x4c408560, 2, 2, false, false),
        (0x4c404560, 3, 2, false, false),
        (0x4c400960, 4, 4, false, false),
        (0x4d40c560, 1, 2, true, false),
        (0x4d60c560, 2, 2, true, false),
        (0x4d40e560, 3, 2, true, false),
        (0x4d60e960, 4, 4, true, false),
    ] {
        let mut c = context();
        write(&mut c, "x11", 0x1000u32);
        write(&mut c, "sctlr_el1", (1u64 << 25) | 2);
        let data: Vec<_> = (0..64).map(|i| (i * 17 + 0x81) as u8).collect();
        c.write_memory_area(0x1000, &data, false).unwrap();
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "structure EE".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let observed = seen.clone();
        c.on_memory_read(CallbackId(304), move |_, memory| {
            observed.borrow_mut().push(memory.address());
            Ok(())
        });
        execute(&mut c, word, ExecutionFault::NoFault);
        assert_eq!(
            seen.borrow().len(),
            count * if replicate { 1 } else { 16 / bytes }
        );
        c.clear_callbacks();
        for channel in 0..count {
            let register = c.register(&format!("v{channel}")).unwrap();
            let result = c.register_ast(&register).unwrap();
            assert!(c.is_register_tainted(&register).unwrap());
            for big_endian in [true, false] {
                c.set_concrete_variable_value(
                    &control,
                    ((if big_endian { 1u64 << 25 } else { 0 }) | 2).into(),
                )
                .unwrap();
                let expected = (0..16 / bytes).fold(BigUint::default(), |v, lane| {
                    let position = if replicate {
                        channel
                    } else if sequential {
                        channel * 16 / bytes + lane
                    } else {
                        lane * count + channel
                    };
                    v | (element(
                        &data[position * bytes..(position + 1) * bytes],
                        big_endian,
                        (bytes * 8) as u32,
                        false,
                    ) << (lane * bytes * 8))
                });
                assert_eq!(result.evaluate(), expected, "{word:08x}, v{channel}");
            }
        }
    }
}

#[test]
fn structure_symbolic_addresses_select_new_array_cells_and_stores_keep_the_address_ast() {
    let mut c = context();
    for mode in [
        Mode::MemoryArray,
        Mode::SymbolizeLoad,
        Mode::SymbolizeStore,
        Mode::TaintThroughPointers,
    ] {
        c.set_mode(mode, true);
    }
    let base = 0xab00000000001000u64;
    write(&mut c, "x11", base);
    write(&mut c, "tcr_el1", 1u64 << 37);
    write(&mut c, "sctlr_el1", 1u64 << 25);
    c.write_memory_area(0x1000, &[0x13; 48], false).unwrap();
    c.write_memory_area(0x2000, &[0x27; 48], false).unwrap();
    let pointer = c
        .symbolize_register(&c.register("x11").unwrap(), "structure base".into())
        .unwrap();
    c.set_register_taint(&c.register("x11").unwrap(), true)
        .unwrap();
    c.on_memory_read(CallbackId(305), |_, _| Ok(()));
    execute(&mut c, 0x4c404560, ExecutionFault::NoFault);
    c.clear_callbacks();
    let outputs: Vec<_> = (0..3)
        .map(|n| {
            c.register_ast(&c.register(&format!("v{n}")).unwrap())
                .unwrap()
        })
        .collect();
    c.set_concrete_variable_value(&pointer, (base + 0x1000).into())
        .unwrap();
    for (n, result) in outputs.iter().enumerate() {
        assert_eq!(result.evaluate(), BigUint::from_bytes_le(&[0x27; 16]));
        assert!(
            c.is_register_tainted(&c.register(&format!("v{n}")).unwrap())
                .unwrap()
        );
    }
    write(&mut c, "x11", base);
    write(&mut c, "v0", 0x1234u32);
    let pointer = c
        .symbolize_register(&c.register("x11").unwrap(), "structure store base".into())
        .unwrap();
    execute(&mut c, 0x4c007560, ExecutionFault::NoFault);
    let first = c
        .memory_ast(&mut MemoryAccess::new(0x1000, 2).unwrap())
        .unwrap();
    let second = c
        .memory_ast(&mut MemoryAccess::new(0x2000, 2).unwrap())
        .unwrap();
    assert_eq!(first.evaluate(), 0x3412u32.into());
    assert_eq!(second.evaluate(), 0x2727u32.into());
    c.set_concrete_variable_value(&pointer, (base + 0x1000).into())
        .unwrap();
    assert_eq!(first.evaluate(), 0x1313u32.into());
    assert_eq!(second.evaluate(), 0x3412u32.into());
}

#[test]
fn single_lane_structure_transfers_preserve_other_lanes_and_symbolic_byte_order() {
    let mut c = context();
    write(&mut c, "x11", 0x1000u32);
    write(&mut c, "v0", u128::MAX);
    write(&mut c, "sctlr_el1", 1u64 << 25);
    c.write_memory_area(0x1000, &[0x12, 0x34], false).unwrap();
    let control = c
        .symbolize_register(&c.register("sctlr_el1").unwrap(), "lane EE".into())
        .unwrap();
    execute(&mut c, 0x4d405960, ExecutionFault::NoFault);
    let result = c.register_ast(&c.register("v0").unwrap()).unwrap();
    let tail = (BigUint::from(1u32) << 112) - 1u32;
    assert_eq!(result.evaluate(), &tail | (BigUint::from(0x1234u32) << 112));
    c.set_concrete_variable_value(&control, 0u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), &tail | (BigUint::from(0x3412u32) << 112));
    execute(&mut c, 0x4d005960, ExecutionFault::NoFault);
    assert_eq!(c.read_memory_area(0x1000, 2, false).unwrap(), [0x12, 0x34]);
}

#[test]
fn structure_alignment_checks_elements_and_sp_before_publishing_effects() {
    for word in [0x4c404560, 0x4c004560, 0x4d40e560, 0x4d405960, 0x4d005960] {
        let mut c = context();
        write(&mut c, "x11", 0x1001u32);
        write(&mut c, "sctlr_el1", 2u32);
        let instruction = execute(&mut c, word, ExecutionFault::AlignmentFault);
        assert!(instruction.borrow().loads().is_empty());
        assert!(instruction.borrow().stores().is_empty());
        write(&mut c, "x11", 0x1002u32);
        execute(&mut c, word, ExecutionFault::NoFault);
    }
    let mut c = context();
    write(&mut c, "sp", 0x1008u32);
    write(&mut c, "sctlr_el1", 8u32);
    let instruction = execute(&mut c, 0x4c4073e0, ExecutionFault::AlignmentFault);
    assert!(instruction.borrow().loads().is_empty());
}

#[test]
fn ordered_accesses_keep_symbolic_endianness_and_honor_naa_at_sixteen_byte_boundaries() {
    for word in [0xc8dffc20, 0xf8bfc020, 0xc89ffc20, 0xc8df7c20, 0xc89f7c20] {
        for offset in [1, 8, 9, 15] {
            for naa in [false, true] {
                let mut c = context();
                write(&mut c, "x1", 0x1000u32 + offset);
                write(&mut c, "sctlr_el1", if naa { 64u32 } else { 0 });
                let control = c
                    .symbolize_register(&c.register("sctlr_el1").unwrap(), "nAA".into())
                    .unwrap();
                let fault = if offset > 8 && !naa {
                    ExecutionFault::AlignmentFault
                } else {
                    ExecutionFault::NoFault
                };
                execute(&mut c, word, fault);
                if fault == ExecutionFault::AlignmentFault {
                    let path = c.path_predicate().unwrap();
                    c.set_concrete_variable_value(&control, 64u32.into())
                        .unwrap();
                    assert_eq!(path.evaluate(), BigUint::default());
                }
            }
        }
    }
    for word in [0xc8dffc20, 0xf8bfc020, 0xc8df7c20] {
        let mut c = context();
        c.write_memory_area(0x1000, &0x123456789abcdef0u64.to_be_bytes(), false)
            .unwrap();
        write(&mut c, "sctlr_el1", 1u64 << 25);
        execute(&mut c, word, ExecutionFault::NoFault);
        assert_eq!(read(&mut c, "x0"), 0x123456789abcdef0u64.into());
    }
}

#[test]
fn exclusive_roundtrips_use_flat_monitor_addresses_and_per_element_byte_order() {
    for (load, store, bytes, names) in [
        (0xc85f7c20, 0xc8037c20, 8, vec!["x0"]),
        (0xc87f0820, 0xc8230820, 8, vec!["x0", "x2"]),
        (0x887f8820, 0x88238820, 4, vec!["w0", "w2"]),
    ] {
        let mut c = context();
        let base = 0xab00000000001000u64;
        write(&mut c, "x1", base);
        write(&mut c, "tcr_el1", 1u64 << 37);
        write(&mut c, "sctlr_el1", 1u64 << 25);
        let data: Vec<_> = (0..bytes * names.len())
            .map(|i| (i * 13 + 7) as u8)
            .collect();
        c.write_memory_area(0x1000, &data, false).unwrap();
        execute(&mut c, load, ExecutionFault::NoFault);
        for (index, name) in names.iter().enumerate() {
            assert_eq!(
                read(&mut c, name),
                BigUint::from_bytes_be(&data[index * bytes..(index + 1) * bytes])
            );
        }
        let values: Vec<_> = names.iter().map(|name| read(&mut c, name)).collect();
        execute(&mut c, store, ExecutionFault::NoFault);
        assert_eq!(read(&mut c, "w3"), 0u32.into());
        assert_eq!(c.read_memory_area(0x1000, data.len(), false).unwrap(), data);
        for (name, expected) in names.iter().zip(values) {
            assert_eq!(read(&mut c, name), expected);
        }
        execute(&mut c, store, ExecutionFault::NoFault);
        assert_eq!(read(&mut c, "w3"), 1u32.into());
    }
}

#[test]
fn lse2_atomic_alignment_and_sctlr_a_select_distinct_symbolic_fault_paths() {
    for word in [0xc85f7c20, 0xf8200022, 0xf8208022] {
        for (offset, alignment, expected) in [
            (1, false, ExecutionFault::NoFault),
            (1, true, ExecutionFault::AlignmentFault),
            (8, true, ExecutionFault::NoFault),
            (9, false, ExecutionFault::AlignmentFault),
        ] {
            let mut c = context();
            write(&mut c, "x1", 0x1000u32 + offset);
            write(&mut c, "sctlr_el1", if alignment { 2u32 } else { 0 });
            execute(&mut c, word, expected);
        }
    }
    let mut c = context();
    // An exclusive pair's natural alignment is the whole pair, unlike LDP.
    write(&mut c, "x1", 0x1008u32);
    execute(&mut c, 0xc87f0820, ExecutionFault::AlignmentFault);
}

#[test]
fn atomic_arithmetic_and_swap_preserve_symbolic_byte_order_for_both_memory_directions() {
    for (word, add) in [(0xf8200022, true), (0xf8208022, false)] {
        let mut c = context();
        c.write_memory_area(0x1000, &0x1020304050607080u64.to_be_bytes(), false)
            .unwrap();
        write(&mut c, "x0", 0x1234u32);
        write(&mut c, "sctlr_el1", 1u64 << 25);
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "atomic EE".into())
            .unwrap();
        let source = c
            .symbolize_register(&c.register("x0").unwrap(), "atomic operand".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        execute(&mut c, word, ExecutionFault::NoFault);
        let old = c.register_ast(&c.register("x2").unwrap()).unwrap();
        let memory = MemoryAccess::new(0x1000, 8).unwrap();
        let updated = c.memory_ast(&mut memory.clone()).unwrap();
        assert!(c.is_register_tainted(&c.register("x2").unwrap()).unwrap());
        assert!(c.is_memory_tainted(&memory).unwrap());
        for big_endian in [true, false] {
            c.set_concrete_variable_value(&control, if big_endian { 1u64 << 25 } else { 0 }.into())
                .unwrap();
            let original = if big_endian {
                0x1020304050607080u64
            } else {
                0x8070605040302010
            };
            for operand in [0x1234u64, u64::MAX] {
                c.set_concrete_variable_value(&source, operand.into())
                    .unwrap();
                let value = if add {
                    original.wrapping_add(operand)
                } else {
                    operand
                };
                assert_eq!(old.evaluate(), original.into());
                assert_eq!(
                    updated.evaluate(),
                    (if big_endian {
                        value.swap_bytes()
                    } else {
                        value
                    })
                    .into()
                );
            }
        }
    }
}

#[test]
fn casp_compares_and_replaces_two_big_endian_elements_without_swapping_registers() {
    let mut c = context();
    write(&mut c, "x4", 0xab00000000001000u64);
    write(&mut c, "tcr_el1", 1u64 << 37);
    write(&mut c, "sctlr_el1", 1u64 << 25);
    let expected = [0x123456789abcdef0u64, 0xfedcba9876543210];
    let desired = [0x1122334455667788u64, 0x8877665544332211];
    for (name, value) in ["x0", "x1"]
        .into_iter()
        .zip(expected)
        .chain(["x2", "x3"].into_iter().zip(desired))
    {
        write(&mut c, name, value);
    }
    let data: Vec<_> = expected.into_iter().flat_map(u64::to_be_bytes).collect();
    c.write_memory_area(0x1000, &data, false).unwrap();
    execute(&mut c, 0x48207c82, ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "x0"), expected[0].into());
    assert_eq!(read(&mut c, "x1"), expected[1].into());
    assert_eq!(
        c.read_memory_area(0x1000, 16, false).unwrap(),
        desired
            .into_iter()
            .flat_map(u64::to_be_bytes)
            .collect::<Vec<_>>()
    );
}

#[test]
fn authenticated_loads_apply_data_controls_after_authentication_and_preserve_logical_writeback() {
    for word in [0xf8203c20, 0xf8a03c20] {
        let mut c = context();
        let base = 0xab00000000001000u64;
        // Disable the key to isolate data controls from PAC computation.
        write(&mut c, "x1", base);
        write(&mut c, "tcr_el1", 1u64 << 37);
        write(&mut c, "sctlr_el1", 1u64 << 25);
        c.write_memory_area(0x1018, &0x123456789abcdef0u64.to_be_bytes(), false)
            .unwrap();
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "authenticated EE".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        execute(&mut c, word, ExecutionFault::NoFault);
        let result = c.register_ast(&c.register("x0").unwrap()).unwrap();
        assert_eq!(result.evaluate(), 0x123456789abcdef0u64.into());
        assert!(c.is_register_tainted(&c.register("x0").unwrap()).unwrap());
        assert_eq!(read(&mut c, "x1"), (base + 24).into());
        c.set_concrete_variable_value(&control, 0u32.into())
            .unwrap();
        assert_eq!(result.evaluate(), 0xf0debc9a78563412u64.into());
    }
    let mut c = context();
    write(&mut c, "x1", 0x1001u32);
    write(&mut c, "sctlr_el1", 2u32);
    let instruction = execute(&mut c, 0xf8203c20, ExecutionFault::AlignmentFault);
    assert!(instruction.borrow().loads().is_empty());
    assert_eq!(read(&mut c, "x1"), 0x1001u32.into());
}

#[test]
fn ordinary_data_accesses_check_mte_allocation_tags_before_load_store_effects() {
    let tagged = 0x0a00_0000_0000_1000u64;
    let mut c = context();
    write(&mut c, "x1", tagged);
    write(&mut c, "tcr_el1", 1u64 << 37);
    write(&mut c, "sctlr_el1", (1u64 << 43) | (1u64 << 40));
    c.write_memory_area(0x1000, &0x123456789abcdef0u64.to_le_bytes(), false)
        .unwrap();
    c.write_allocation_tag(0x1000, 0x0a).unwrap();
    execute(&mut c, 0xf9400020, ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "x0"), 0x123456789abcdef0u64.into());

    let mut c = context();
    write(&mut c, "x1", tagged);
    write(&mut c, "x0", 0xfeedu32);
    write(&mut c, "tcr_el1", 1u64 << 37);
    write(&mut c, "sctlr_el1", (1u64 << 43) | (1u64 << 40));
    c.write_memory_area(0x1000, &[0x55; 8], false).unwrap();
    c.write_allocation_tag(0x1000, 3).unwrap();
    let store = execute(&mut c, 0xf9000020, ExecutionFault::DataAbort);
    assert_eq!(c.read_memory_area(0x1000, 8, false).unwrap(), [0x55; 8]);
    assert_eq!(read(&mut c, "pc"), 0x4000u32.into());
    assert!(store.borrow().stores().is_empty());

    let mut c = context();
    write(&mut c, "x1", tagged);
    write(&mut c, "tcr_el1", 1u64 << 37);
    write(&mut c, "sctlr_el1", (1u64 << 43) | (1u64 << 40));
    c.write_memory_area(0x1000, &[0x11; 8], false).unwrap();
    c.write_allocation_tag(0x1000, 3).unwrap();
    let pointer = c
        .symbolize_register(&c.register("x1").unwrap(), "MTE logical tag".into())
        .unwrap();
    let fault = execute(&mut c, 0xf9400020, ExecutionFault::DataAbort);
    assert!(fault.borrow().loads().is_empty());
    c.set_concrete_variable_value(&pointer, 0x0300_0000_0000_1000u64.into())
        .unwrap();
    execute(&mut c, 0xf9400020, ExecutionFault::NoFault);
    assert_eq!(read(&mut c, "x0"), 0x1111111111111111u64.into());
}
