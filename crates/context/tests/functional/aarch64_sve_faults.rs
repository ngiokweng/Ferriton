//! First/non-faulting SVE loads against independently assembled encodings.

use ferriton_arm_context_core::{
    Aarch64MemoryFaultAccess, Architecture, ArmContext, CallbackId, ExecutionFault,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

fn context(vl: u32) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.set_sve_vector_length(vl).unwrap();
    write(&mut ctx, "x1", 0x1000u32.into());
    write(&mut ctx, "p0", (BigUint::from(1u32) << (vl / 8)) - 1u32);
    write(&mut ctx, "ffr", (BigUint::from(1u32) << (vl / 8)) - 1u32);
    write(&mut ctx, "pc", 0x4000u32.into());
    ctx
}
fn write(ctx: &mut ArmContext, name: &str, value: BigUint) {
    ctx.write_register(&ctx.register(name).unwrap(), &value, false)
        .unwrap();
}
fn read(ctx: &mut ArmContext, name: &str) -> BigUint {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
}
fn execute(ctx: &mut ArmContext, word: u32) -> (ExecutionFault, String) {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    let fault = ctx
        .processing(&instruction)
        .unwrap_or_else(|e| panic!("{word:08x}: {e}"));
    let name = instruction
        .borrow()
        .disassembly()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    (fault, name)
}
fn pack(lanes: &[u64], bits: u32) -> BigUint {
    lanes.iter().rev().fold(BigUint::default(), |n, &v| {
        (n << bits) | (BigUint::from(v) & ((BigUint::from(1u32) << bits) - 1u32))
    })
}

// (first-fault opcode, destination width, memory width, sign extension).
const FORMS: &[(u32, u32, u32, bool)] = &[
    (0xa41f6020, 8, 8, false),
    (0xa43f6020, 16, 8, false),
    (0xa45f6020, 32, 8, false),
    (0xa47f6020, 64, 8, false),
    (0xa4bf6020, 16, 16, false),
    (0xa4df6020, 32, 16, false),
    (0xa4ff6020, 64, 16, false),
    (0xa55f6020, 32, 32, false),
    (0xa57f6020, 64, 32, false),
    (0xa5ff6020, 64, 64, false),
    (0xa5df6020, 16, 8, true),
    (0xa5bf6020, 32, 8, true),
    (0xa59f6020, 64, 8, true),
    (0xa53f6020, 32, 16, true),
    (0xa51f6020, 64, 16, true),
    (0xa49f6020, 64, 32, true),
];

#[test]
fn all_14_first_and_non_faulting_ids_extend_each_contiguous_arrangement_at_multiple_lengths() {
    let mut names = BTreeSet::new();
    for vl in [128, 384, 2048] {
        for &(first, bits, msize, signed) in FORMS {
            for nonfault in [false, true] {
                let word = if nonfault {
                    (first & !0x000f_c000) | 0x0000_a000
                } else {
                    first
                };
                let mut ctx = context(vl);
                let bytes: Vec<_> = (0..vl / 8)
                    .map(|i| (i as u8).wrapping_mul(29).wrapping_add(0x83))
                    .collect();
                ctx.write_memory_area(0x1000, &bytes, false).unwrap();
                let (fault, name) = execute(&mut ctx, word);
                assert_eq!(fault, ExecutionFault::NoFault);
                names.insert(name);
                let expected: Vec<_> = bytes
                    .chunks((msize / 8) as usize)
                    .take((vl / bits) as usize)
                    .map(|chunk| {
                        let mut value = 0u64;
                        for (i, &byte) in chunk.iter().enumerate() {
                            value |= u64::from(byte) << (i * 8);
                        }
                        if signed && value & (1 << (msize - 1)) != 0 {
                            value |= u64::MAX << msize;
                        }
                        value
                    })
                    .collect();
                assert_eq!(
                    read(&mut ctx, "z0"),
                    pack(&expected, bits),
                    "{word:08x} VL{vl}"
                );
                assert_eq!(
                    read(&mut ctx, "ffr"),
                    (BigUint::from(1u32) << (vl / 8)) - 1u32
                );
                assert_eq!(read(&mut ctx, "pc"), 0x4004u32.into());
                assert_eq!(ctx.aarch64_data_abort().unwrap(), None);
            }
        }
    }
    let expected: BTreeSet<_> = ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .filter(|i| i.mnemonic.starts_with("ldff1") || i.mnemonic.starts_with("ldnf1"))
        .map(|i| i.mnemonic.to_owned())
        .collect();
    assert_eq!(names.len(), 14);
    assert_eq!(names, expected);
}

#[test]
fn first_active_fault_raises_without_changing_destination_ffr_or_pc() {
    for predicate in [0x1111u64, 0x1100] {
        let mut ctx = context(128);
        write(&mut ctx, "p0", predicate.into());
        write(&mut ctx, "z0", 0x12345678u32.into());
        let at = if predicate == 0x1111 { 0x1000 } else { 0x1008 };
        ctx.add_aarch64_memory_fault(at, 4, Aarch64MemoryFaultAccess::Read)
            .unwrap();
        assert_eq!(execute(&mut ctx, 0xa55f6020).0, ExecutionFault::DataAbort);
        assert_eq!(read(&mut ctx, "z0"), 0x12345678u32.into());
        assert_eq!(read(&mut ctx, "ffr"), 0xffffu32.into());
        assert_eq!(read(&mut ctx, "pc"), 0x4000u32.into());
        let abort = ctx.aarch64_data_abort().unwrap().unwrap();
        assert_eq!((abort.address, abort.size, abort.write), (at, 4, false));
    }
}

#[test]
fn subsequent_faults_are_suppressed_and_clear_complete_ffr_elements_through_the_tail() {
    for nonfault in [false, true] {
        for lane in 0..4 {
            let mut ctx = context(128);
            ctx.write_memory_area(0x1000, &[0x11; 16], false).unwrap();
            ctx.add_aarch64_memory_fault(0x1000 + lane * 4 + 2, 1, Aarch64MemoryFaultAccess::Read)
                .unwrap();
            let word = if nonfault { 0xa550a020 } else { 0xa55f6020 };
            let result = execute(&mut ctx, word).0;
            if !nonfault && lane == 0 {
                assert_eq!(result, ExecutionFault::DataAbort);
                continue;
            }
            assert_eq!(result, ExecutionFault::NoFault);
            let mut expected = vec![0u64; 4];
            expected[..lane as usize].fill(0x11111111);
            assert_eq!(read(&mut ctx, "z0"), pack(&expected, 32));
            assert_eq!(read(&mut ctx, "ffr"), ((1u32 << (lane * 4)) - 1u32).into());
            assert_eq!(read(&mut ctx, "pc"), 0x4004u32.into());
            assert!(ctx.aarch64_data_abort().unwrap().is_none());
        }
    }
}

#[test]
fn inactive_fault_addresses_never_raise_and_existing_ffr_zeros_select_the_zero_constraint() {
    for word in [0xa55f6020u32, 0xa550a020] {
        let mut ctx = context(128);
        ctx.write_memory_area(0x1000, &[0x55; 16], false).unwrap();
        write(&mut ctx, "p0", 0x1011u32.into());
        ctx.add_aarch64_memory_fault(0x1008, 4, Aarch64MemoryFaultAccess::Read)
            .unwrap();
        write(&mut ctx, "ffr", 0xff0fu32.into());
        assert_eq!(execute(&mut ctx, word).0, ExecutionFault::NoFault);
        assert_eq!(read(&mut ctx, "z0"), pack(&[0x55555555, 0, 0, 0], 32));
        assert_eq!(read(&mut ctx, "ffr"), 0xff0fu32.into());
        write(&mut ctx, "p0", 0u32.into());
        ctx.on_memory_read(CallbackId(1), |_, _| Err("inactive access".into()));
        assert_eq!(execute(&mut ctx, word).0, ExecutionFault::NoFault);
        assert_eq!(read(&mut ctx, "z0"), 0u32.into());
        assert_eq!(read(&mut ctx, "ffr"), 0xff0fu32.into());
    }
}

#[test]
fn gather_and_scalar_scaled_offsets_and_nonfaulting_mul_vl_use_the_element_address() {
    let mut ctx = context(128);
    write(&mut ctx, "z2", pack(&[0, 3, 1, 2], 32));
    ctx.write_memory_area(0x1000, &[0x11; 16], false).unwrap();
    ctx.add_aarch64_memory_fault(0x100c, 4, Aarch64MemoryFaultAccess::Read)
        .unwrap();
    assert_eq!(execute(&mut ctx, 0x85226020).0, ExecutionFault::NoFault);
    assert_eq!(read(&mut ctx, "z0"), pack(&[0x11111111, 0, 0, 0], 32));
    assert_eq!(read(&mut ctx, "ffr"), 15u32.into());

    let mut ctx = context(128);
    write(&mut ctx, "z2", pack(&[u64::MAX, 2], 64));
    ctx.write_memory_area(0xffc, &[0xff, 0xff, 0xff, 0xff], false)
        .unwrap();
    ctx.add_aarch64_memory_fault(0x1008, 4, Aarch64MemoryFaultAccess::Read)
        .unwrap();
    assert_eq!(execute(&mut ctx, 0xc5622020).0, ExecutionFault::NoFault);
    assert_eq!(read(&mut ctx, "z0"), pack(&[u64::MAX, 0], 64));
    assert_eq!(read(&mut ctx, "ffr"), 255u32.into());

    let mut ctx = context(128);
    write(&mut ctx, "z1", pack(&[0x1000, 0x2000], 64));
    ctx.write_memory_area(0x1002, &[0x34, 0x12], false).unwrap();
    ctx.add_aarch64_memory_fault(0x2002, 2, Aarch64MemoryFaultAccess::Read)
        .unwrap();
    assert_eq!(execute(&mut ctx, 0xc4a1e020).0, ExecutionFault::NoFault);
    assert_eq!(read(&mut ctx, "z0"), pack(&[0x1234, 0], 64));

    let mut ctx = context(128);
    ctx.write_memory_area(0xffe, &[0x12, 0x34], false).unwrap();
    assert_eq!(execute(&mut ctx, 0xa47fa020).0, ExecutionFault::NoFault);
    assert_eq!(read(&mut ctx, "z0"), pack(&[0x12, 0x34], 64));
    write(&mut ctx, "x2", 2u32.into());
    write(&mut ctx, "ffr", 0xffffu32.into());
    ctx.write_memory_area(0x1008, &[0x55; 16], false).unwrap();
    assert_eq!(execute(&mut ctx, 0xa5426020).0, ExecutionFault::NoFault);
    assert_eq!(read(&mut ctx, "z0"), pack(&[0x55555555; 4], 32));
}

#[test]
fn symbolic_predicate_addresses_ffr_and_data_keep_their_distinct_dependencies() {
    let mut ctx = context(128);
    for mode in [Mode::MemoryArray, Mode::SymbolizeLoad, Mode::SymbolizeStore] {
        ctx.set_mode(mode, true);
    }
    ctx.write_memory_area(
        0x1000,
        &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
        false,
    )
    .unwrap();
    let data = ctx
        .symbolize_memory(&mut MemoryAccess::new(0x1000, 4).unwrap(), "ff-data".into())
        .unwrap();
    let address = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "ff-address".into())
        .unwrap();
    let predicate = ctx
        .symbolize_register(&ctx.register("p0").unwrap(), "ff-predicate".into())
        .unwrap();
    let old_ffr = ctx
        .symbolize_register(&ctx.register("ffr").unwrap(), "old-ffr".into())
        .unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x1000, 4).unwrap(), true)
        .unwrap();
    ctx.add_aarch64_memory_fault(0x1008, 4, Aarch64MemoryFaultAccess::Read)
        .unwrap();
    assert_eq!(execute(&mut ctx, 0xa55f6020).0, ExecutionFault::NoFault);
    let result = ctx.register_ast(&ctx.register("z0").unwrap()).unwrap();
    let ffr = ctx.register_ast(&ctx.register("ffr").unwrap()).unwrap();
    assert_eq!(result.evaluate(), pack(&[0x04030201, 0x08070605, 0, 0], 32));
    assert_eq!(ffr.evaluate(), 255u32.into());
    ctx.set_concrete_variable_value(&data, 0xdeadbeefu32.into())
        .unwrap();
    assert_eq!(result.evaluate(), pack(&[0xdeadbeef, 0x08070605, 0, 0], 32));
    assert_eq!(ffr.evaluate(), 255u32.into());
    ctx.set_concrete_variable_value(&old_ffr, 0xff0fu32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0xdeadbeefu32.into());
    ctx.set_concrete_variable_value(&old_ffr, 0xffffu32.into())
        .unwrap();
    ctx.set_concrete_variable_value(&predicate, 0x1000u32.into())
        .unwrap();
    assert_eq!(ctx.path_predicate().unwrap().evaluate(), BigUint::default());
    ctx.set_concrete_variable_value(&predicate, 0xffffu32.into())
        .unwrap();
    ctx.set_concrete_variable_value(&address, 0x1008u32.into())
        .unwrap();
    assert_eq!(ctx.path_predicate().unwrap().evaluate(), BigUint::default());
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("z0").unwrap())
    );
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("ffr").unwrap())
    );
}

#[test]
fn ordinary_sve_predication_gates_faults_and_preserving_stores_do_not_read_memory() {
    // LD1W/ST1W {z0.s}, p0/z or p0, [x1].
    for (word, write_fault) in [(0xa540a020u32, false), (0xe540e020, true)] {
        let mut ctx = context(128);
        write(&mut ctx, "p0", 0x11u32.into());
        ctx.write_memory_area(0x1000, &[0xab; 16], false).unwrap();
        let predicate = ctx
            .symbolize_register(&ctx.register("p0").unwrap(), "fault-predicate".into())
            .unwrap();
        ctx.add_aarch64_memory_fault(
            0x1008,
            4,
            if write_fault {
                Aarch64MemoryFaultAccess::Write
            } else {
                Aarch64MemoryFaultAccess::Read
            },
        )
        .unwrap();
        if write_fault {
            ctx.add_aarch64_memory_fault(0x1000, 8, Aarch64MemoryFaultAccess::Read)
                .unwrap();
            ctx.on_memory_read(CallbackId(1), |_, _| {
                Err("store performed an architectural read".into())
            });
        }
        assert_eq!(execute(&mut ctx, word).0, ExecutionFault::NoFault);
        let path = ctx.path_predicate().unwrap();
        assert!(path.evaluate() != BigUint::default());
        ctx.set_concrete_variable_value(&predicate, 0x111u32.into())
            .unwrap();
        assert_eq!(path.evaluate(), BigUint::default());
    }
}

#[test]
fn callback_errors_on_performed_nonfaulting_loads_propagate_instead_of_being_suppressed() {
    let mut ctx = context(128);
    ctx.on_memory_read(CallbackId(1), |_, _| Err("provider failed".into()));
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0xa550a020u32.to_le_bytes()).unwrap(),
    ));
    assert_eq!(ctx.processing(&instruction).unwrap_err(), "provider failed");
    assert!(ctx.aarch64_data_abort().unwrap().is_none());
}

#[test]
fn sve_first_and_nonfaulting_loads_test_callback_redirected_addresses_once_per_lane() {
    for (word, redirect_lane, expected_fault, expected_ffr) in [
        (0xa55f6020u32, 0x1000, ExecutionFault::DataAbort, 0xffffu32),
        (0xa55f6020, 0x1004, ExecutionFault::NoFault, 0x000f),
        (0xa550a020, 0x1000, ExecutionFault::NoFault, 0),
        (0xa540a020, 0x1004, ExecutionFault::DataAbort, 0xffff),
    ] {
        let mut ctx = context(128);
        ctx.write_memory_area(0x1000, &[0x5a; 16], false).unwrap();
        ctx.add_aarch64_memory_fault(0x2000, 4, Aarch64MemoryFaultAccess::Read)
            .unwrap();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let seen = calls.clone();
        ctx.on_memory_read_mut(CallbackId(2), move |_, memory| {
            seen.borrow_mut().push(memory.address());
            if memory.address() == redirect_lane {
                memory.set_lea(None);
                memory.set_address(0x2000);
            }
            Ok(())
        });
        assert_eq!(execute(&mut ctx, word).0, expected_fault);
        assert_eq!(read(&mut ctx, "ffr"), expected_ffr.into());
        let expected_reads = if expected_fault == ExecutionFault::DataAbort {
            (redirect_lane - 0x1000) / 4 + 1
        } else {
            4
        };
        assert_eq!(calls.borrow().len() as u64, expected_reads);
        if expected_fault == ExecutionFault::DataAbort {
            assert_eq!(ctx.aarch64_data_abort().unwrap().unwrap().address, 0x2000);
        } else {
            assert!(ctx.aarch64_data_abort().unwrap().is_none());
            assert_eq!(
                read(&mut ctx, "z0"),
                if redirect_lane == 0x1000 {
                    0u32.into()
                } else {
                    0x5a5a5a5au32.into()
                }
            );
        }
    }
}
