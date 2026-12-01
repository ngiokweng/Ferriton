//! MTE data-access regressions for fault controls, access shapes and taint.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

const ATA: u64 = 1 << 43;
const SYNC: u64 = 1 << 40;
const TAGGED: u64 = 0x0a00_0000_0000_1000;

fn write(context: &mut ArmContext, name: &str, value: u64) {
    context
        .write_register(&context.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn read(context: &mut ArmContext, name: &str) -> BigUint {
    context
        .read_register(&context.register(name).unwrap(), false)
        .unwrap()
}

fn context(sctlr: u64, base: &str, address: u64) -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    context.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    write(&mut context, "sctlr_el1", sctlr);
    write(&mut context, "tcr_el1", 1 << 37);
    write(&mut context, "pc", 0x4000);
    write(&mut context, base, address);
    context
        .write_memory_area(0x1000, &[0x55; 64], false)
        .unwrap();
    context
}

fn matching_tags(context: &mut ArmContext) {
    for address in (0x1000..0x1080).step_by(16) {
        context.write_allocation_tag(address, 10).unwrap();
    }
}

fn execute(context: &mut ArmContext, word: u32, expected: ExecutionFault) -> InstructionHandle {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        context.processing(&instruction).unwrap(),
        expected,
        "{word:08x}: {}",
        instruction.borrow().disassembly()
    );
    instruction
}

#[test]
fn tcf_selects_disabled_synchronous_asynchronous_and_asymmetric_faults() {
    for ata in [0, ATA] {
        for tcf in 0..4 {
            for (word, store) in [(0xf9400020, false), (0xf9000020, true)] {
                let mut context = context(ata | (tcf << 40), "x1", TAGGED);
                context.write_allocation_tag(0x1000, 3).unwrap();
                write(&mut context, "x0", 0x1234);
                let abort = ata != 0 && (tcf == 1 || (tcf == 3 && !store));
                let instruction = execute(
                    &mut context,
                    word,
                    if abort {
                        ExecutionFault::DataAbort
                    } else {
                        ExecutionFault::NoFault
                    },
                );
                if abort {
                    assert!(instruction.borrow().loads().is_empty());
                    assert!(instruction.borrow().stores().is_empty());
                    assert_eq!(read(&mut context, "pc"), 0x4000u32.into());
                    assert_eq!(read(&mut context, "x0"), 0x1234u32.into());
                    assert_eq!(
                        context.read_memory_area(0x1000, 8, false).unwrap(),
                        [0x55; 8]
                    );
                } else {
                    assert!(context.aarch64_data_abort().unwrap().is_none());
                    assert_eq!(read(&mut context, "pc"), 0x4004u32.into());
                    if store {
                        assert_eq!(
                            context.read_memory_area(0x1000, 8, false).unwrap(),
                            0x1234u64.to_le_bytes()
                        );
                    } else {
                        assert_eq!(read(&mut context, "x0"), 0x5555555555555555u64.into());
                    }
                }
            }
        }
    }
}

#[test]
fn scalar_and_simd_pairs_check_second_and_third_granules_before_effects() {
    for (word, offset, mismatch) in [
        (0xf9400020, 12, 0x1010),
        (0xf9000020, 12, 0x1010),
        (0x3dc00020, 8, 0x1010),
        (0x3d800020, 8, 0x1010),
        (0xa9400820, 8, 0x1010),
        (0xa9000820, 8, 0x1010),
        (0xad400820, 0, 0x1010),
        (0xad000820, 0, 0x1010),
        (0xad400820, 8, 0x1020),
        (0xad000820, 8, 0x1020),
    ] {
        let mut context = context(ATA | SYNC, "x1", TAGGED + offset);
        write(&mut context, "x0", 19);
        write(&mut context, "x2", 23);
        write(&mut context, "q0", 29);
        write(&mut context, "q2", 31);
        for granule in [0x1000, 0x1010, 0x1020] {
            context
                .write_allocation_tag(granule, if granule == mismatch { 3 } else { 10 })
                .unwrap();
        }
        let instruction = execute(&mut context, word, ExecutionFault::DataAbort);
        assert!(instruction.borrow().loads().is_empty());
        assert!(instruction.borrow().stores().is_empty());
        for (name, expected) in [("x0", 19u32), ("x2", 23), ("q0", 29), ("q2", 31)] {
            assert_eq!(read(&mut context, name), expected.into());
        }
        assert_eq!(
            context.read_memory_area(0x1000, 64, false).unwrap(),
            [0x55; 64]
        );
    }
    let mut context = context(ATA | SYNC, "x1", TAGGED + 8);
    context.write_allocation_tag(0x1000, 10).unwrap();
    context.write_allocation_tag(0x1010, 3).unwrap();
    execute(&mut context, 0xf9400020, ExecutionFault::NoFault);
}

#[test]
fn literals_and_non_writeback_sp_accesses_bypass_tag_checking() {
    for word in [
        0xf94003e0, 0xf90003e0, 0xa9400be0, 0xa9000be0, 0x4c4073e0, 0x4c0073e0, 0xf82007e0,
        0xf8a007e0, 0x58000000, 0x98000000, 0x9c000000,
    ] {
        let mut context = context(ATA | SYNC, "sp", TAGGED);
        context
            .write_memory_area(0x4000, &[0x55; 16], false)
            .unwrap();
        context.write_allocation_tag(0x1000, 3).unwrap();
        context.write_allocation_tag(0x4000, 3).unwrap();
        execute(&mut context, word, ExecutionFault::NoFault);
    }
}

#[test]
fn sp_writeback_and_register_offset_accesses_check_tags() {
    for word in [
        0xf84087e0, 0xf80087e0, 0xf8408fe0, 0xa9c10be0, 0xa9810be0, 0xf8626be0, 0xf8226be0,
        0x4cdf73e0, 0x4c9f73e0, 0xf8200fe0, 0xf8a00fe0,
    ] {
        let mut context = context(ATA | SYNC, "sp", TAGGED);
        context.write_allocation_tag(0x1000, 3).unwrap();
        context.write_allocation_tag(0x1010, 3).unwrap();
        let instruction = execute(&mut context, word, ExecutionFault::DataAbort);
        assert_eq!(read(&mut context, "sp"), TAGGED.into());
        assert!(instruction.borrow().loads().is_empty());
        assert!(instruction.borrow().stores().is_empty());
    }
}

#[test]
fn structure_loads_stores_lanes_and_replicates_check_tags() {
    for word in [
        0x4c407560, 0x4c007560, 0x4c408560, 0x4c008560, 0x4d40c560, 0x4d60c560, 0x4d405960,
        0x4d005960,
    ] {
        let mut context = context(ATA | SYNC, "x11", TAGGED);
        matching_tags(&mut context);
        context.write_allocation_tag(0x1000, 3).unwrap();
        write(&mut context, "v0", 0x1234);
        let instruction = execute(&mut context, word, ExecutionFault::DataAbort);
        assert!(instruction.borrow().loads().is_empty());
        assert!(instruction.borrow().stores().is_empty());
        assert_eq!(read(&mut context, "v0"), 0x1234u32.into());
        assert_eq!(
            context.read_memory_area(0x1000, 64, false).unwrap(),
            [0x55; 64]
        );
        matching_tags(&mut context);
        let tag = context.allocation_tag_ast(0x1000).unwrap();
        assert_eq!(tag.evaluate(), 10u32.into());
        execute(&mut context, word, ExecutionFault::NoFault);
    }
}

#[test]
fn structure_accesses_detect_mismatches_in_later_granules() {
    for word in [0x4c407560, 0x4c007560] {
        let mut context = context(ATA | SYNC, "x11", TAGGED + 8);
        context.write_allocation_tag(0x1000, 10).unwrap();
        matching_tags(&mut context);
        context.write_allocation_tag(0x1010, 3).unwrap();
        execute(&mut context, word, ExecutionFault::DataAbort);
        assert_eq!(read(&mut context, "x11"), (TAGGED + 8).into());
        assert_eq!(read(&mut context, "pc"), 0x4000u32.into());
    }
}

#[test]
fn tag_fault_consumes_each_passed_exclusive_store_monitor() {
    for (load, store, status) in [
        (0xc85f7c20, 0xc8027c20, "w2"),
        (0xc85ffc20, 0xc802fc20, "w2"),
        (0xc87f0820, 0xc8230820, "w3"),
        (0xc87f8820, 0xc8238820, "w3"),
    ] {
        let mut context = context(ATA | SYNC, "x1", TAGGED);
        context.write_allocation_tag(0x1000, 10).unwrap();
        execute(&mut context, load, ExecutionFault::NoFault);
        write(&mut context, status, 19);
        context.write_allocation_tag(0x1000, 3).unwrap();
        let instruction = execute(&mut context, store, ExecutionFault::DataAbort);
        assert!(instruction.borrow().stores().is_empty());
        assert_eq!(read(&mut context, status), 19u32.into());
        context.write_allocation_tag(0x1000, 10).unwrap();
        execute(&mut context, store, ExecutionFault::NoFault);
        assert_eq!(read(&mut context, status), 1u32.into());
        execute(&mut context, load, ExecutionFault::NoFault);
        execute(&mut context, store, ExecutionFault::NoFault);
        assert_eq!(read(&mut context, status), 0u32.into());
    }
}

#[test]
fn tag_control_taint_is_independent_of_symbolization() {
    for symbolic in [false, true] {
        for tainted in [false, true] {
            for (word, base, store, vector) in [
                (0x39400020, "x1", false, false),
                (0x39000020, "x1", true, false),
                (0x4c407160, "x11", false, true),
                (0x4c007160, "x11", true, true),
            ] {
                let mut context = context(ATA | SYNC, base, TAGGED);
                matching_tags(&mut context);
                let control = context.register("sctlr_el1").unwrap();
                if symbolic {
                    context
                        .symbolize_register(&control, "MTE control".into())
                        .unwrap();
                }
                context.set_register_taint(&control, tainted).unwrap();
                execute(&mut context, word, ExecutionFault::NoFault);
                let result = if store {
                    context
                        .is_memory_tainted(&MemoryAccess::new(0x1000, 1).unwrap())
                        .unwrap()
                } else {
                    context
                        .is_register_tainted(
                            &context.register(if vector { "v0" } else { "w0" }).unwrap(),
                        )
                        .unwrap()
                };
                assert_eq!(
                    result, tainted,
                    "{word:08x}: symbolic={symbolic}, tainted={tainted}"
                );
            }
        }
    }
}

#[test]
fn later_granule_tag_taint_reaches_loads_and_stores() {
    for (word, base, vector, store) in [
        (0xf9400020, "x1", false, false),
        (0xf9000020, "x1", false, true),
        (0x4c407560, "x11", true, false),
        (0x4c007560, "x11", true, true),
    ] {
        let mut context = context(ATA | SYNC, base, TAGGED + 12);
        matching_tags(&mut context);
        context.set_allocation_tag_taint(0x1010, true).unwrap();
        execute(&mut context, word, ExecutionFault::NoFault);
        if store {
            assert!(
                context
                    .is_memory_tainted(&MemoryAccess::new(0x1010, 1).unwrap())
                    .unwrap()
            );
        } else {
            assert!(
                context
                    .is_register_tainted(
                        &context.register(if vector { "v0" } else { "x0" }).unwrap()
                    )
                    .unwrap()
            );
        }
    }
}

#[test]
fn symbolic_tcf_and_cross_granule_addresses_remain_in_fault_paths() {
    let mut c = context(ATA | SYNC, "x1", TAGGED);
    c.write_allocation_tag(0x1000, 3).unwrap();
    let control = c
        .symbolize_register(&c.register("sctlr_el1").unwrap(), "TCF".into())
        .unwrap();
    execute(&mut c, 0xf9400020, ExecutionFault::DataAbort);
    let path = c.path_predicate().unwrap();
    for (tcf, expected) in [(0u64, false), (1, true), (2, false), (3, true)] {
        c.set_concrete_variable_value(&control, (ATA | (tcf << 40)).into())
            .unwrap();
        assert_eq!(path.evaluate() != BigUint::default(), expected);
    }

    let mut c = context(ATA | SYNC, "x1", TAGGED);
    c.write_allocation_tag(0x1000, 10).unwrap();
    c.write_allocation_tag(0x1010, 3).unwrap();
    let pointer = c
        .symbolize_register(&c.register("x1").unwrap(), "granule crossing".into())
        .unwrap();
    execute(&mut c, 0xf9400020, ExecutionFault::NoFault);
    let path = c.path_predicate().unwrap();
    c.set_concrete_variable_value(&pointer, (TAGGED + 12).into())
        .unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
    c.set_concrete_variable_value(&pointer, (TAGGED + 8).into())
        .unwrap();
    assert_ne!(path.evaluate(), BigUint::default());
}

#[test]
fn authenticated_loads_check_tags_before_loading_or_writing_back() {
    // Keep EnDA/EnDB clear to isolate the authenticated-load memory path from QARMA.
    for (word, address) in [
        (0xf8200420, 0x1000),
        (0xf8a00420, 0x1000),
        (0xf8203c20, 0x1018),
        (0xf8a03c20, 0x1018),
    ] {
        let mut context = context(ATA | SYNC, "x1", TAGGED);
        write(&mut context, "x0", 19);
        context.write_allocation_tag(address, 3).unwrap();
        let instruction = execute(&mut context, word, ExecutionFault::DataAbort);
        assert!(instruction.borrow().loads().is_empty());
        assert_eq!(read(&mut context, "x0"), 19u32.into());
        assert_eq!(read(&mut context, "x1"), TAGGED.into());
        assert_eq!(read(&mut context, "pc"), 0x4000u32.into());
        context.write_allocation_tag(address, 10).unwrap();
        execute(&mut context, word, ExecutionFault::NoFault);
        assert_eq!(read(&mut context, "x0"), 0x5555555555555555u64.into());
        assert_eq!(read(&mut context, "x1"), (TAGGED + address - 0x1000).into());
    }
}

#[test]
fn structure_and_authenticated_loads_check_callback_replaced_logical_addresses() {
    for (word, base, bytes) in [(0x4d40c560, "x11", 2), (0xf8200420, "x1", 8)] {
        let mut context = context(ATA | SYNC, base, TAGGED);
        context.write_allocation_tag(0x1000, 10).unwrap();
        context.write_allocation_tag(0x1020, 3).unwrap();
        context.on_memory_read_mut(CallbackId(902), move |_, access| {
            access.set_address(TAGGED + 0x20);
            access.set_lea(None);
            Ok(())
        });
        let instruction = execute(&mut context, word, ExecutionFault::DataAbort);
        assert!(instruction.borrow().loads().is_empty());
        let fault = context.aarch64_data_abort().unwrap().unwrap();
        assert_eq!(fault.address, 0x1020);
        assert_eq!(fault.size, bytes);
    }
}
