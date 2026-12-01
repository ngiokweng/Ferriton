//! Allocation-tag transfer encodings, independent symbolic tag state and data effects.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    write(&mut ctx, "sctlr_el1", 1 << 43);
    ctx
}

fn write(ctx: &mut ArmContext, name: &str, value: u64) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn read(ctx: &mut ArmContext, name: &str) -> BigUint {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
}

fn instruction(ctx: &mut ArmContext, word: u32) -> ExecutionFault {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    ctx.processing(&instruction)
        .unwrap_or_else(|e| panic!("{word:08x} {}: {e}", instruction.borrow().disassembly()))
}

fn process(ctx: &mut ArmContext, word: u32) {
    assert_eq!(instruction(ctx, word), ExecutionFault::NoFault);
}

#[test]
fn tag_stores_cover_single_double_preindex_postindex_and_sp_sources() {
    for (word, base, address, next, count) in [
        (0xd9200820, "x1", 0x1000u64, 0x1000u64, 1),
        (0xd93ff420, "x1", 0x1000, 0xff0, 1),
        (0xd9bff820, "x1", 0xff0, 0x1000, 2),
        (0xd9e01c20, "x1", 0x1010, 0x1010, 2),
        (0xd9202fff, "sp", 0x1020, 0x1020, 1),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x0", 0x0500000000001234);
        write(
            &mut ctx,
            base,
            if base == "sp" {
                0x0500000000001000
            } else {
                0x1000
            },
        );
        write(&mut ctx, "tcr_el1", 1 << 37);
        ctx.write_memory_area(0xff0, &[0xab; 80], false).unwrap();
        process(&mut ctx, word);
        for granule in 0..count {
            assert_eq!(
                ctx.allocation_tag(address + granule * 16).unwrap(),
                5,
                "{word:08x}"
            );
        }
        assert_eq!(ctx.allocation_tag(address.wrapping_sub(16)).unwrap(), 0);
        assert_eq!(ctx.allocation_tag(address + count * 16).unwrap(), 0);
        assert_eq!(
            read(&mut ctx, base),
            (next | if base == "sp" { 5 << 56 } else { 0 }).into()
        );
        if word == 0xd9e01c20 {
            assert_eq!(ctx.read_memory_area(0x1010, 32, false).unwrap(), [0; 32]);
        } else {
            assert_eq!(ctx.read_memory_area(0xff0, 80, false).unwrap(), [0xab; 80]);
        }
    }
}

#[test]
fn ldg_aligns_its_address_and_replaces_only_the_destination_tag() {
    let mut ctx = context();
    ctx.write_allocation_tag(0x101e, 12).unwrap();
    ctx.set_allocation_tag_taint(0x1010, true).unwrap();
    write(&mut ctx, "x1", 0x1007);
    write(&mut ctx, "x0", 0xa123456789abcdef);
    process(&mut ctx, 0xd9601020);
    assert_eq!(read(&mut ctx, "x0"), 0xac23456789abcdefu64.into());
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x0").unwrap())
    );
    assert_eq!(read(&mut ctx, "x1"), 0x1007u64.into());
    assert!(ctx.concrete_memory().unwrap().is_empty());
    write(&mut ctx, "sctlr_el1", 0);
    write(&mut ctx, "x0", 0xaf23456789abcdef);
    ctx.set_register_taint(&ctx.register("x0").unwrap(), false)
        .unwrap();
    process(&mut ctx, 0xd9601020);
    assert_eq!(read(&mut ctx, "x0"), 0xa023456789abcdefu64.into());
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x0").unwrap())
    );
}

#[test]
fn symbolic_tag_values_and_store_addresses_remain_in_the_tag_array() {
    let mut ctx = context();
    write(&mut ctx, "x0", 0x0500000000001234);
    write(&mut ctx, "x1", 0x1000);
    let source = ctx
        .symbolize_register(&ctx.register("x0").unwrap(), "stored-tag".into())
        .unwrap();
    let address = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "tag-address".into())
        .unwrap();
    ctx.set_register_taint(&ctx.register("x0").unwrap(), true)
        .unwrap();
    process(&mut ctx, 0xd9200820);
    let old = ctx.allocation_tag_ast(0x1000).unwrap();
    let alternate = ctx.allocation_tag_ast(0x2000).unwrap();
    assert_eq!(old.evaluate(), 5u32.into());
    assert!(ctx.is_allocation_tag_tainted(0x1000).unwrap());
    assert!(
        !ctx.is_memory_tainted(&MemoryAccess::new(0x1000, 16).unwrap())
            .unwrap()
    );
    ctx.set_concrete_variable_value(&source, 0x0900000000001234u64.into())
        .unwrap();
    assert_eq!(old.evaluate(), 9u32.into());
    ctx.set_concrete_variable_value(&address, 0x2000u64.into())
        .unwrap();
    assert_eq!(old.evaluate(), 0u32.into());
    assert_eq!(alternate.evaluate(), 9u32.into());
    assert!(!ctx.is_allocation_tag_tainted(0x1000).unwrap());
    assert!(ctx.is_allocation_tag_tainted(0x2000).unwrap());
    write(&mut ctx, "x0", 0xa000000000001234);
    process(&mut ctx, 0xd9600020);
    assert_eq!(read(&mut ctx, "x0"), 0xa900000000001234u64.into());
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x0").unwrap())
    );
}

#[test]
fn symbolic_ata_gates_tag_writes_without_gating_zero_data_stores() {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", 0);
    write(&mut ctx, "x0", 0x0900000000001234);
    write(&mut ctx, "x1", 0x1000);
    ctx.write_allocation_tag(0x1000, 3).unwrap();
    ctx.write_memory_area(0x1000, &[0xaa; 16], false).unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x1000, 16).unwrap(), true)
        .unwrap();
    ctx.set_register_taint(&ctx.register("x0").unwrap(), true)
        .unwrap();
    let control = ctx
        .symbolize_register(&ctx.register("sctlr_el1").unwrap(), "ata".into())
        .unwrap();
    process(&mut ctx, 0xd9600820);
    let result = ctx.allocation_tag_ast(0x1000).unwrap();
    assert_eq!(result.evaluate(), 3u32.into());
    assert_eq!(ctx.allocation_tag(0x1000).unwrap(), 3);
    assert!(!ctx.is_allocation_tag_tainted(0x1000).unwrap());
    assert_eq!(ctx.read_memory_area(0x1000, 16, false).unwrap(), [0; 16]);
    assert!(
        !ctx.is_memory_tainted(&MemoryAccess::new(0x1000, 16).unwrap())
            .unwrap()
    );
    ctx.set_concrete_variable_value(&control, (1u64 << 43).into())
        .unwrap();
    assert_eq!(result.evaluate(), 9u32.into());
    assert!(ctx.is_allocation_tag_tainted(0x1000).unwrap());
    ctx.set_concrete_variable_value(&control, 0u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 3u32.into());
}

#[test]
fn stgp_uses_the_address_tag_and_preserves_symbolic_byte_order_and_per_source_taint() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0x0900000000001000);
    write(&mut ctx, "x0", 0x0311223344556677);
    write(&mut ctx, "x2", 0x048899aabbccddee);
    write(&mut ctx, "tcr_el1", 1 << 37);
    let control = ctx
        .symbolize_register(&ctx.register("sctlr_el1").unwrap(), "endian".into())
        .unwrap();
    ctx.set_register_taint(&ctx.register("x0").unwrap(), true)
        .unwrap();
    process(&mut ctx, 0x69008820);
    assert_eq!(ctx.allocation_tag(0x1010).unwrap(), 9);
    assert!(!ctx.is_allocation_tag_tainted(0x1010).unwrap());
    let data = ctx
        .memory_ast(&mut MemoryAccess::new(0x1010, 16).unwrap())
        .unwrap();
    for big in [false, true] {
        ctx.set_concrete_variable_value(
            &control,
            ((1u64 << 43) | if big { 1 << 25 } else { 0 }).into(),
        )
        .unwrap();
        let bytes = [0x0311223344556677u64, 0x048899aabbccddee]
            .into_iter()
            .flat_map(|v| {
                if big {
                    v.to_be_bytes()
                } else {
                    v.to_le_bytes()
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(data.evaluate(), BigUint::from_bytes_le(&bytes));
    }
    assert!(
        ctx.is_memory_tainted(&MemoryAccess::new(0x1010, 8).unwrap())
            .unwrap()
    );
    assert!(
        !ctx.is_memory_tainted(&MemoryAccess::new(0x1018, 8).unwrap())
            .unwrap()
    );
    assert_eq!(read(&mut ctx, "x1"), 0x0900000000001000u64.into());
}

#[test]
fn stgp_decodes_both_writeback_forms_and_snapshots_overlapping_sources() {
    for (word, base, address, next, first, second) in [
        (0x69a00820, "x1", 0xc00u64, 0xc00u64, 0x1122u64, 0x3344u64),
        (0x689f8820, "x1", 0x1000, 0x13f0, 0x1122, 0x3344),
        (
            0x68808421,
            "x1",
            0x1000,
            0x1010,
            0x0700000000001000,
            0x0700000000001000,
        ),
        (0x68bfffff, "sp", 0x1000, 0xff0, 0, 0),
    ] {
        let mut ctx = context();
        write(&mut ctx, "tcr_el1", 1 << 37);
        write(&mut ctx, "x0", 0x1122);
        write(&mut ctx, "x2", 0x3344);
        write(&mut ctx, base, 0x0700000000001000);
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, base), (next | (7 << 56)).into());
        assert_eq!(ctx.allocation_tag(address).unwrap(), 7);
        for (offset, expected) in [(0, first), (8, second)] {
            assert_eq!(
                ctx.read_memory(&MemoryAccess::new(address + offset, 8).unwrap(), false)
                    .unwrap(),
                expected.into(),
                "{word:08x}"
            );
        }
    }
}

#[test]
fn ldg_signed_extreme_offsets_and_st2g_postindex_use_the_access_snapshot() {
    for (word, address) in [(0xd9700020, 0x1000u64), (0xd96ff020, 0x2ff0)] {
        let mut ctx = context();
        write(&mut ctx, "x1", 0x2000);
        write(&mut ctx, "x0", 0xa000000000001234);
        ctx.write_allocation_tag(address, 11).unwrap();
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "x0"), 0xab00000000001234u64.into());
    }
    let mut ctx = context();
    write(&mut ctx, "x0", 4 << 56);
    write(&mut ctx, "x1", 0x1000);
    process(&mut ctx, 0xd9a02420);
    assert_eq!(read(&mut ctx, "x1"), 0x1020u64.into());
    assert_eq!(ctx.allocation_tag(0x1000).unwrap(), 4);
    assert_eq!(ctx.allocation_tag(0x1010).unwrap(), 4);
    assert_eq!(ctx.allocation_tag(0x1020).unwrap(), 0);
}

#[test]
fn symbolic_tbi_selects_each_address_range_without_concretizing_the_tag_index() {
    for (logical, flat, bit) in [
        (0x0700000000001000u64, 0x1000u64, 37),
        (0x0780000000001000, 0xff80000000001000, 38),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x0", 9 << 56);
        write(&mut ctx, "x1", logical);
        let control = ctx
            .symbolize_register(&ctx.register("tcr_el1").unwrap(), "top-byte-control".into())
            .unwrap();
        process(&mut ctx, 0xd9200820);
        let tagged = ctx.allocation_tag_ast(logical).unwrap();
        let untagged = ctx.allocation_tag_ast(flat).unwrap();
        for bits in [0u64, 1 << (75 - bit), 1 << bit, (1 << 37) | (1 << 38)] {
            ctx.set_concrete_variable_value(&control, BigUint::from(bits))
                .unwrap();
            let tbi = bits & (1 << bit) != 0;
            assert_eq!(tagged.evaluate(), if tbi { 0u32 } else { 9 }.into());
            assert_eq!(untagged.evaluate(), if tbi { 9u32 } else { 0 }.into());
        }
    }
}

#[test]
fn tag_alignment_faults_preserve_memory_writeback_and_pc_and_record_symbolic_conditions() {
    for word in [0xd9200820, 0xd9a00820, 0xd9600820, 0xd9e00820, 0x69000820] {
        let mut ctx = context();
        write(&mut ctx, "x0", 0x0500000000001234);
        write(&mut ctx, "x1", 0x1003);
        write(&mut ctx, "pc", 0x4000);
        ctx.write_memory_area(0x1000, &[0x55; 32], false).unwrap();
        ctx.write_allocation_tag(0x1000, 3).unwrap();
        ctx.symbolize_register(&ctx.register("x1").unwrap(), "unaligned".into())
            .unwrap();
        assert_eq!(
            instruction(&mut ctx, word),
            ExecutionFault::AlignmentFault,
            "{word:08x}"
        );
        assert_eq!(ctx.read_memory_area(0x1000, 32, false).unwrap(), [0x55; 32]);
        assert_eq!(ctx.allocation_tag(0x1000).unwrap(), 3);
        assert_eq!(read(&mut ctx, "x1"), 0x1003u64.into());
        assert_eq!(read(&mut ctx, "pc"), 0x4000u64.into());
        assert_eq!(ctx.path_constraint_count().unwrap(), 1);
    }
    let mut ctx = context();
    write(&mut ctx, "sp", 0x1003);
    ctx.write_allocation_tag(0x1000, 7).unwrap();
    process(&mut ctx, 0xd96003e0);
    assert_eq!(read(&mut ctx, "x0"), (7u64 << 56).into());
    write(&mut ctx, "sctlr_el1", (1 << 43) | 8);
    assert_eq!(
        instruction(&mut ctx, 0xd96003e0),
        ExecutionFault::AlignmentFault
    );
}

#[test]
fn tag_memory_physical_state_survives_engine_reinitialization_and_transplant_but_reset_clears_it() {
    let mut source = context();
    source.write_allocation_tag(0x1000, 9).unwrap();
    source.set_allocation_tag_taint(0x1000, true).unwrap();
    source.remove_engines();
    assert_eq!(source.allocation_tag(0x1000).unwrap(), 9);
    source.init_engines().unwrap();
    assert_eq!(
        source.allocation_tag_ast(0x1000).unwrap().evaluate(),
        9u32.into()
    );
    assert!(!source.is_allocation_tag_tainted(0x1000).unwrap());
    let source = Rc::new(RefCell::new(source));
    let mut destination = context();
    destination.write_allocation_tag(0x1000, 2).unwrap();
    destination.allocation_tag_ast(0x1000).unwrap();
    destination.set_concrete_state(&source).unwrap();
    assert_eq!(destination.allocation_tag(0x1000).unwrap(), 9);
    assert_eq!(
        destination.allocation_tag_ast(0x1000).unwrap().evaluate(),
        9u32.into()
    );
    destination.reset();
    assert_eq!(destination.allocation_tag(0x1000).unwrap(), 0);
    let mut arm32 = ArmContext::new();
    arm32.set_architecture(Architecture::Arm32);
    assert!(arm32.allocation_tag(0x1000).is_err());
    assert!(arm32.write_allocation_tag(0x1000, 3).is_err());
}

#[test]
fn ldgm_stgm_cover_every_block_size_and_address_selected_packed_nibble() {
    let packed = 0xfedcba9876543210u64;
    for bs in 2..=6 {
        for offset in (0..256).step_by(16) {
            let mut ctx = context();
            let size = 4u64 << bs;
            let base = 0x1000 + offset + 7;
            let aligned = base & !(size - 1);
            write(&mut ctx, "gmid_el1", bs);
            write(&mut ctx, "x0", packed);
            write(&mut ctx, "x1", base);
            for granule in 0..16 {
                ctx.write_allocation_tag(0x1000 + granule * 16, 15).unwrap();
            }
            process(&mut ctx, 0xd9a00020);
            let mut expected = 0u64;
            for granule in 0..16 {
                let at = 0x1000 + granule * 16;
                let accessed = (aligned..aligned + size).contains(&at);
                let tag = if accessed { granule as u8 } else { 15 };
                assert_eq!(
                    ctx.allocation_tag(at).unwrap(),
                    tag,
                    "BS={bs} offset={offset}"
                );
                if accessed {
                    expected |= u64::from(tag) << (granule * 4);
                }
            }
            write(&mut ctx, "x0", u64::MAX);
            process(&mut ctx, 0xd9e00020);
            assert_eq!(
                read(&mut ctx, "x0"),
                expected.into(),
                "BS={bs} offset={offset}"
            );
            assert_eq!(read(&mut ctx, "x1"), base.into());
            assert!(ctx.concrete_memory().unwrap().is_empty());
        }
    }
}

#[test]
fn stzgm_clears_all_supported_block_sizes_using_the_low_source_nibble_even_with_ata_clear() {
    for bs in 2..=9 {
        for ata in [false, true] {
            let mut ctx = context();
            let size = 4usize << bs;
            write(&mut ctx, "dczid_el0", bs as u64 | 0x10);
            write(&mut ctx, "sctlr_el1", if ata { 1 << 43 } else { 0 });
            write(&mut ctx, "x0", 0x090000000000000b);
            write(&mut ctx, "x1", 0x1000 + size as u64 - 1);
            ctx.set_register_taint(&ctx.register("x0").unwrap(), true)
                .unwrap();
            ctx.write_memory_area(0xff0, &vec![0xab; size + 32], false)
                .unwrap();
            ctx.set_memory_taint(&MemoryAccess::new(0x1000, 16).unwrap(), true)
                .unwrap();
            process(&mut ctx, 0xd9200020);
            assert_eq!(
                ctx.read_memory_area(0x1000, size, false).unwrap(),
                vec![0; size]
            );
            assert_eq!(ctx.read_memory_area(0xff0, 16, false).unwrap(), [0xab; 16]);
            assert_eq!(
                ctx.read_memory_area(0x1000 + size as u64, 16, false)
                    .unwrap(),
                [0xab; 16]
            );
            for offset in (0..size).step_by(16) {
                let at = 0x1000 + offset as u64;
                assert_eq!(ctx.allocation_tag(at).unwrap(), if ata { 11 } else { 0 });
                assert_eq!(ctx.is_allocation_tag_tainted(at).unwrap(), ata);
                assert!(
                    !ctx.is_memory_tainted(&MemoryAccess::new(at, 16).unwrap())
                        .unwrap()
                );
            }
        }
    }
}

#[test]
fn grouped_tag_transfers_preserve_symbolic_nibble_selection_tags_and_ata() {
    let mut ctx = context();
    write(&mut ctx, "gmid_el1", 2);
    write(&mut ctx, "x0", 0xfedcba9876543210);
    write(&mut ctx, "x1", 0x1033);
    let packed = ctx
        .symbolize_register(&ctx.register("x0").unwrap(), "packed-tags".into())
        .unwrap();
    let address = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "packed-address".into())
        .unwrap();
    let control = ctx
        .symbolize_register(&ctx.register("sctlr_el1").unwrap(), "packed-ata".into())
        .unwrap();
    process(&mut ctx, 0xd9a00020);
    let at3 = ctx.allocation_tag_ast(0x1030).unwrap();
    let at7 = ctx.allocation_tag_ast(0x1070).unwrap();
    ctx.set_concrete_variable_value(&packed, 0x0123456789abcdefu64.into())
        .unwrap();
    assert_eq!(at3.evaluate(), 12u32.into());
    ctx.set_concrete_variable_value(&address, 0x107fu64.into())
        .unwrap();
    assert_eq!(at3.evaluate(), 0u32.into());
    assert_eq!(at7.evaluate(), 8u32.into());
    process(&mut ctx, 0xd9e00020);
    let result = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
    assert_eq!(result.evaluate(), (8u64 << 28).into());
    ctx.set_concrete_variable_value(&packed, 0xfedcba9876543210u64.into())
        .unwrap();
    assert_eq!(result.evaluate(), (7u64 << 28).into());
    ctx.set_concrete_variable_value(&address, 0x1031u64.into())
        .unwrap();
    assert_eq!(result.evaluate(), (3u64 << 12).into());
    ctx.set_concrete_variable_value(&control, 0u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0u32.into());
}

#[test]
fn group_sizes_are_explicit_symbolic_paths_and_invalid_sizes_have_no_memory_effects() {
    let mut ctx = context();
    write(&mut ctx, "x0", 0x76543210);
    write(&mut ctx, "x1", 0x1000);
    let size = ctx
        .symbolize_register(
            &ctx.register("gmid_el1").unwrap(),
            "block-configuration".into(),
        )
        .unwrap();
    process(&mut ctx, 0xd9a00020);
    assert_eq!(ctx.path_constraint_count().unwrap(), 1);
    let path = ctx.path_predicate().unwrap();
    assert!(path.evaluate() != BigUint::default());
    ctx.set_concrete_variable_value(&size, 6u32.into()).unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
    for (name, word, invalid) in [("gmid_el1", 0xd9a00020u32, 7), ("dczid_el0", 0xd9200020, 1)] {
        let mut ctx = context();
        write(&mut ctx, name, invalid);
        write(&mut ctx, "x1", 0x1000);
        ctx.write_memory_area(0x1000, &[0xab; 64], false).unwrap();
        ctx.write_allocation_tag(0x1000, 12).unwrap();
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
        ));
        assert!(
            ctx.processing(&instruction)
                .unwrap_err()
                .contains("block size")
        );
        assert_eq!(ctx.read_memory_area(0x1000, 64, false).unwrap(), [0xab; 64]);
        assert_eq!(ctx.allocation_tag(0x1000).unwrap(), 12);
    }
}

#[test]
fn grouped_tags_handle_xzr_sp_alignment_base_overlap_and_read_only_size_registers() {
    let mut ctx = context();
    assert_eq!(read(&mut ctx, "gmid_el1"), 4u32.into());
    assert_eq!(read(&mut ctx, "dczid_el0"), 4u32.into());
    process(&mut ctx, 0xd5390080);
    assert_eq!(read(&mut ctx, "x0"), 4u32.into());
    process(&mut ctx, 0xd53b00e0);
    assert_eq!(read(&mut ctx, "x0"), 4u32.into());
    write(&mut ctx, "x1", 0x1000);
    for offset in 0..4 {
        ctx.write_allocation_tag(0x1000 + offset * 16, (offset + 1) as u8)
            .unwrap();
    }
    process(&mut ctx, 0xd9e00021);
    assert_eq!(read(&mut ctx, "x1"), 0x4321u32.into());
    write(&mut ctx, "sp", 0x1000);
    process(&mut ctx, 0xd9a003ff);
    for offset in 0..4 {
        assert_eq!(ctx.allocation_tag(0x1000 + offset * 16).unwrap(), 0);
    }
    process(&mut ctx, 0xd9e003ff);
    assert_eq!(read(&mut ctx, "xzr"), BigUint::default());
    ctx.write_memory_area(0x1000, &[0xab; 64], false).unwrap();
    process(&mut ctx, 0xd92003ff);
    assert_eq!(ctx.read_memory_area(0x1000, 64, false).unwrap(), [0; 64]);
    write(&mut ctx, "sp", 0x1003);
    write(&mut ctx, "sctlr_el1", (1 << 43) | 8);
    for word in [0xd9e003ff, 0xd9a003ff, 0xd92003ff] {
        assert_eq!(instruction(&mut ctx, word), ExecutionFault::AlignmentFault);
    }
    for word in [0xd5190080u32, 0xd51b00e0] {
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
        ));
        assert!(ctx.processing(&instruction).is_err());
    }
}

#[test]
fn dc_zero_and_tag_variants_apply_their_distinct_data_effects_and_pointer_tag() {
    for (word, tags, data) in [
        (0xd50b7420, false, true),
        (0xd50b7460, true, false),
        (0xd50b7480, true, true),
    ] {
        for bs in 2..=9 {
            let size = 4usize << bs;
            let mut ctx = context();
            write(&mut ctx, "tcr_el1", 1 << 37);
            write(&mut ctx, "dczid_el0", bs as u64);
            write(&mut ctx, "x0", 0x0900000000001003);
            ctx.write_memory_area(0xff0, &vec![0xab; size + 32], false)
                .unwrap();
            for offset in (0..size).step_by(16) {
                ctx.write_allocation_tag(0x1000 + offset as u64, 5).unwrap();
            }
            process(&mut ctx, word);
            for offset in (0..size).step_by(16) {
                assert_eq!(
                    ctx.allocation_tag(0x1000 + offset as u64).unwrap(),
                    if tags { 9 } else { 5 }
                );
            }
            assert_eq!(
                ctx.read_memory_area(0x1000, size, false).unwrap(),
                vec![if data { 0 } else { 0xab }; size]
            );
            assert_eq!(ctx.read_memory_area(0xff0, 16, false).unwrap(), [0xab; 16]);
            assert_eq!(
                ctx.read_memory_area(0x1000 + size as u64, 16, false)
                    .unwrap(),
                [0xab; 16]
            );
            assert_eq!(read(&mut ctx, "x0"), 0x0900000000001003u64.into());
        }
    }
    for word in [0xd50b743f, 0xd50b747f, 0xd50b749f] {
        let mut ctx = context();
        ctx.write_memory_area(0, &[0xab; 64], false).unwrap();
        process(&mut ctx, word);
        assert_eq!(
            ctx.read_memory_area(0, 64, false).unwrap(),
            [if word == 0xd50b747f { 0xab } else { 0 }; 64]
        );
    }
}

#[test]
fn dc_symbolic_address_tag_and_ata_survive_tag_array_re_evaluation() {
    let mut ctx = context();
    write(&mut ctx, "tcr_el1", 1 << 37);
    write(&mut ctx, "x0", 0x0900000000001003);
    let pointer = ctx
        .symbolize_register(&ctx.register("x0").unwrap(), "dc-pointer".into())
        .unwrap();
    let control = ctx
        .symbolize_register(&ctx.register("sctlr_el1").unwrap(), "dc-ata".into())
        .unwrap();
    ctx.set_register_taint(&ctx.register("x0").unwrap(), true)
        .unwrap();
    process(&mut ctx, 0xd50b7460);
    let before = ctx.allocation_tag_ast(0x1000).unwrap();
    let after = ctx.allocation_tag_ast(0x2000).unwrap();
    assert!(ctx.is_allocation_tag_tainted(0x1000).unwrap());
    ctx.set_concrete_variable_value(&pointer, 0x0c0000000000203fu64.into())
        .unwrap();
    assert_eq!(before.evaluate(), 0u32.into());
    assert_eq!(after.evaluate(), 12u32.into());
    ctx.set_concrete_variable_value(&control, 0u32.into())
        .unwrap();
    assert_eq!(after.evaluate(), 0u32.into());
    assert!(!ctx.is_allocation_tag_tainted(0x2000).unwrap());
    assert!(ctx.concrete_memory().unwrap().is_empty());
}

#[test]
fn dc_gzva_publishes_the_entire_tag_block_before_data_callbacks_even_if_a_write_fails() {
    for fail in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "tcr_el1", 1 << 37);
        write(&mut ctx, "x0", 0x0900000000001003);
        ctx.write_memory_area(0x1000, &[0xab; 64], false).unwrap();
        ctx.on_memory_write(CallbackId(1), move |owner, _, _| {
            for at in (0x1000..0x1040).step_by(16) {
                assert_eq!(owner.allocation_tag(at)?, 9);
            }
            if fail {
                Err("data write failed".into())
            } else {
                Ok(())
            }
        });
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &0xd50b7480u32.to_le_bytes()).unwrap(),
        ));
        if fail {
            assert_eq!(
                ctx.processing(&instruction).unwrap_err(),
                "data write failed"
            );
            assert_eq!(ctx.read_memory_area(0x1000, 64, false).unwrap(), [0xab; 64]);
        } else {
            assert_eq!(
                ctx.processing(&instruction).unwrap(),
                ExecutionFault::NoFault
            );
            assert_eq!(ctx.read_memory_area(0x1000, 64, false).unwrap(), [0; 64]);
        }
        for at in (0x1000..0x1040).step_by(16) {
            assert_eq!(ctx.allocation_tag(at).unwrap(), 9);
        }
    }
}

#[test]
#[ignore = "Requires Python with the z3-solver package"]
fn allocation_tag_arrays_solve_symbolic_addresses_tags_and_ata_with_external_z3() {
    use ferriton_numeric_core::BinaryOp;
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    let mut ctx = context();
    write(&mut ctx, "tcr_el1", (1 << 37) | (1 << 38));
    write(&mut ctx, "x0", 5 << 56);
    write(&mut ctx, "x1", 0x0700000000001000);
    ctx.write_allocation_tag(0x1000, 3).unwrap();
    ctx.symbolize_register(&ctx.register("x0").unwrap(), "Memory".into())
        .unwrap();
    ctx.symbolize_register(&ctx.register("x1").unwrap(), "smt-address".into())
        .unwrap();
    ctx.symbolize_register(&ctx.register("sctlr_el1").unwrap(), "smt-ata".into())
        .unwrap();
    let address = ctx.register_ast(&ctx.register("x1").unwrap()).unwrap();
    let source = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
    let control = ctx
        .register_ast(&ctx.register("sctlr_el1").unwrap())
        .unwrap();
    process(&mut ctx, 0xd9200820);
    let actual = ctx.allocation_tag_ast(0x1000).unwrap();
    let ast = ctx.ast_context();
    let c = |value: u64, bits| AstContext::bitvector(&ast, value.into(), bits).unwrap();
    let flat = AstContext::sx(
        &ast,
        8,
        &AstContext::extract(&ast, 55, 0, &address).unwrap(),
    )
    .unwrap();
    let granule = AstContext::binary(&ast, BinaryOp::And, &flat, &c(!15, 64)).unwrap();
    let selected = AstContext::equal(&ast, &granule, &c(0x1000, 64)).unwrap();
    let enabled = AstContext::equal(
        &ast,
        &AstContext::extract(&ast, 43, 43, &control).unwrap(),
        &c(1, 1),
    )
    .unwrap();
    let hit = AstContext::land(&ast, &selected, &enabled).unwrap();
    let tag = AstContext::extract(&ast, 59, 56, &source).unwrap();
    let expected = AstContext::ite(&ast, &hit, &tag, &c(3, 4)).unwrap();
    let path = ctx.path_predicate().unwrap();
    let different = AstContext::distinct(&ast, &actual, &expected).unwrap();
    let array = AstContext::array(&ast, 32);
    let array = ctx
        .new_expression(Some(&array), "Independent 32-bit zero array".into())
        .unwrap();
    let reference = AstContext::reference(&ast, array).unwrap();
    let empty = AstContext::select(&ast, &reference, 0u32.into()).unwrap();
    let nonzero = AstContext::distinct(&ast, &empty, &c(0, 8)).unwrap();
    let different = AstContext::lor(&ast, &different, &nonzero).unwrap();
    let proof = AstContext::land(&ast, &path, &different).unwrap();
    let nine = AstContext::equal(&ast, &actual, &c(9, 4)).unwrap();
    let witness = AstContext::land(&ast, &path, &nine).unwrap();
    let disabled = AstContext::lnot(&ast, &enabled).unwrap();
    let impossible = AstContext::land_many(&ast, &[path, nine, disabled]).unwrap();
    let queries = [proof, witness, impossible]
        .into_iter()
        .map(|query| {
            let expression = ctx
                .new_expression(Some(&query), "Tag-array solver check".into())
                .unwrap();
            ctx.lift_to_smt(Some(&expression), true, false).unwrap()
        })
        .collect::<Vec<_>>();
    let mut child = Command::new("python")
        .arg("-c")
        .arg("import json,sys,z3\nfor query,expected in zip(json.load(sys.stdin),['unsat','sat','unsat'],strict=True):\n s=z3.Solver(); s.from_string(query); result=str(s.check()); assert result==expected,(result,expected); print(result)")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(serde_json::to_string(&queries).unwrap().as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&result.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["unsat", "sat", "unsat"]
    );
}
