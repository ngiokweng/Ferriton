//! Encoded limited-ordering transfers and eight-register LS64 access snapshots.

use ferriton_arm_context_core::{
    Aarch64Ls64Response, Aarch64MemoryFaultAccess, Architecture, ArmContext, CallbackId,
    ExecutionFault,
};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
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

#[test]
fn limited_ordering_transfers_honor_memory_width_symbolic_values_and_taint() {
    for (load, store, bytes) in [
        (0x08df7c20, 0x089f7c20, 1),
        (0x48df7c20, 0x489f7c20, 2),
        (0x88df7c20, 0x889f7c20, 4),
        (0xc8df7c20, 0xc89f7c20, 8),
    ] {
        let mut c = context();
        c.write_memory_area(
            0x1000,
            &[0x80, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde],
            false,
        )
        .unwrap();
        let mut memory = MemoryAccess::new(0x1000, bytes).unwrap();
        let source = c
            .symbolize_memory(&mut memory, "limited ordering input".into())
            .unwrap();
        c.set_memory_taint(&memory, true).unwrap();
        let i = execute(&mut c, load);
        let x0 = c.register("x0").unwrap();
        assert_eq!(
            read(&mut c, "x0"),
            BigUint::from(0xdebc9a7856341280u64) & ((BigUint::from(1u32) << (bytes * 8)) - 1u32)
        );
        assert!(c.is_register_tainted(&x0).unwrap());
        assert_eq!(
            i.borrow()
                .loads()
                .groups()
                .next()
                .unwrap()
                .members()
                .next()
                .unwrap()
                .value()
                .size(),
            bytes
        );
        let result = c.register_ast(&x0).unwrap();
        c.set_concrete_variable_value(&source, 0x7fu32.into())
            .unwrap();
        assert_eq!(result.evaluate(), 0x7fu32.into());
        write(&mut c, "x1", 0x2000u32.into());
        write(&mut c, "x0", 0xfedcba9876543210u64.into());
        let input = c
            .symbolize_register(&x0, "limited ordering output".into())
            .unwrap();
        c.set_register_taint(&x0, true).unwrap();
        c.write_memory_area(0x2000, &[0xaa; 16], false).unwrap();
        execute(&mut c, store);
        let output = c.read_memory_area(0x2000, 16, false).unwrap();
        assert_eq!(
            &output[..bytes as usize],
            &0xfedcba9876543210u64.to_le_bytes()[..bytes as usize]
        );
        assert!(output[bytes as usize..].iter().all(|v| *v == 0xaa));
        let mut destination = MemoryAccess::new(0x2000, bytes).unwrap();
        assert!(c.is_memory_tainted(&destination).unwrap());
        let stored = c.memory_ast(&mut destination).unwrap();
        c.set_concrete_variable_value(&input, 0x34u32.into())
            .unwrap();
        assert_eq!(stored.evaluate(), 0x34u32.into());
    }
}

#[test]
fn ls64_loads_snapshot_all_eight_values_even_when_the_group_overwrites_the_base() {
    for first in (0..24).step_by(2) {
        let mut c = context();
        let values = (0..8)
            .map(|i| 0x1234567800000000u64 + i * 0x1234567)
            .collect::<Vec<_>>();
        let data = values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        c.write_memory_area(0x1000, &data, false).unwrap();
        let mut input = MemoryAccess::new(0x1018, 8).unwrap();
        let variable = c
            .symbolize_memory(&mut input, "fourth ls64 register".into())
            .unwrap();
        c.set_memory_taint(&input, true).unwrap();
        let reads = Rc::new(RefCell::new(Vec::new()));
        let captured = reads.clone();
        c.on_memory_read(CallbackId(310), move |_, memory| {
            captured
                .borrow_mut()
                .push((memory.address(), memory.size()));
            Ok(())
        });
        let i = execute(&mut c, 0xf83fd020 | first);
        assert_eq!(*reads.borrow(), [(0x1000, 64)]);
        assert_eq!(
            i.borrow()
                .loads()
                .groups()
                .next()
                .unwrap()
                .members()
                .next()
                .unwrap()
                .value()
                .size(),
            64
        );
        for r in 0..8 {
            let name = format!("x{}", first + r);
            assert_eq!(read(&mut c, &name), values[r as usize].into());
            assert_eq!(
                c.is_register_tainted(&c.register(&name).unwrap()).unwrap(),
                r == 3
            );
        }
        let output = c
            .register_ast(&c.register(&format!("x{}", first + 3)).unwrap())
            .unwrap();
        c.set_concrete_variable_value(&variable, 0xabcdefu32.into())
            .unwrap();
        assert_eq!(output.evaluate(), 0xabcdefu32.into());
    }
}

#[test]
fn ls64_stores_preserve_each_register_dependency_and_memory_taint_range() {
    for first in [0, 14, 22] {
        let mut c = context();
        write(&mut c, "sp", 0x2000u32.into());
        let mut variables = Vec::new();
        let values = (0..8)
            .map(|i| 0xfedcba9800000000u64 + i * 0x1234)
            .collect::<Vec<_>>();
        for r in 0..8 {
            let name = format!("x{}", first + r);
            write(&mut c, &name, values[r as usize].into());
            let register = c.register(&name).unwrap();
            variables.push(c.symbolize_register(&register, name).unwrap());
            c.set_register_taint(&register, r == 2).unwrap();
        }
        let stores = Rc::new(RefCell::new(Vec::new()));
        let captured = stores.clone();
        c.on_memory_write(CallbackId(311), move |_, memory, _| {
            captured
                .borrow_mut()
                .push((memory.address(), memory.size()));
            Ok(())
        });
        execute(&mut c, 0xf83f93e0 | first);
        assert_eq!(*stores.borrow(), [(0x2000, 64)]);
        assert_eq!(
            c.read_memory_area(0x2000, 64, false).unwrap(),
            values
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>()
        );
        for (r, variable) in variables.iter().enumerate() {
            let mut memory = MemoryAccess::new(0x2000 + r as u64 * 8, 8).unwrap();
            assert_eq!(c.is_memory_tainted(&memory).unwrap(), r == 2);
            let output = c.memory_ast(&mut memory).unwrap();
            c.set_concrete_variable_value(variable, (r as u32 + 1).into())
                .unwrap();
            assert_eq!(output.evaluate(), (r as u32 + 1).into());
        }
    }
}

#[test]
fn ls64_checks_every_alignment_residue_before_memory_and_keeps_symbolic_alignment_paths() {
    for word in [0xf83fd020u32, 0xf83f9020] {
        for residue in 1..64 {
            let mut c = context();
            write(&mut c, "x1", (0x1000u64 + residue).into());
            write(&mut c, "pc", 0x4000u32.into());
            c.on_memory_read(CallbackId(1), |_, _| Err("unaligned read".into()));
            c.on_memory_write(CallbackId(2), |_, _, _| Err("unaligned write".into()));
            let i = Rc::new(RefCell::new(
                Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
            ));
            assert_eq!(c.processing(&i).unwrap(), ExecutionFault::AlignmentFault);
            assert_eq!(read(&mut c, "pc"), 0x4000u32.into());
            assert_eq!(read(&mut c, "x1"), (0x1000u64 + residue).into());
        }
    }
    let mut c = context();
    let pointer = c
        .symbolize_register(&c.register("x1").unwrap(), "aligned-ls64".into())
        .unwrap();
    execute(&mut c, 0xf83fd020);
    let path = c.path_predicate().unwrap();
    assert!(path.evaluate() != BigUint::default());
    c.set_concrete_variable_value(&pointer, 0x1001u32.into())
        .unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
}

#[test]
fn ls64_big_endian_reverses_each_word_without_reversing_the_register_group() {
    for loading in [true, false] {
        let mut c = context();
        write(&mut c, "sctlr_el1", (1u64 << 25).into());
        let control = c
            .symbolize_register(&c.register("sctlr_el1").unwrap(), "ls64-ee".into())
            .unwrap();
        c.set_register_taint(&c.register("sctlr_el1").unwrap(), true)
            .unwrap();
        let values: Vec<_> = (0u64..8).map(|i| 0x1020304050607080 + i).collect();
        if loading {
            c.write_memory_area(
                0x1000,
                &values
                    .iter()
                    .flat_map(|v| v.to_be_bytes())
                    .collect::<Vec<_>>(),
                false,
            )
            .unwrap();
            execute(&mut c, 0xf83fd028);
            for (i, &value) in values.iter().enumerate() {
                let name = format!("x{}", i + 8);
                assert_eq!(read(&mut c, &name), value.into());
                assert!(c.is_register_tainted(&c.register(&name).unwrap()).unwrap());
                let output = c.register_ast(&c.register(&name).unwrap()).unwrap();
                c.set_concrete_variable_value(&control, 0u32.into())
                    .unwrap();
                assert_eq!(output.evaluate(), value.swap_bytes().into());
                c.set_concrete_variable_value(&control, (1u64 << 25).into())
                    .unwrap();
            }
        } else {
            for (i, &value) in values.iter().enumerate() {
                write(&mut c, &format!("x{}", i + 8), value.into());
            }
            execute(&mut c, 0xf83f9028);
            assert_eq!(
                c.read_memory_area(0x1000, 64, false).unwrap(),
                values
                    .iter()
                    .flat_map(|v| v.to_be_bytes())
                    .collect::<Vec<_>>()
            );
            for (i, &value) in values.iter().enumerate() {
                let mut access = MemoryAccess::new(0x1000 + i as u64 * 8, 8).unwrap();
                let output = c.memory_ast(&mut access).unwrap();
                c.set_concrete_variable_value(&control, 0u32.into())
                    .unwrap();
                assert_eq!(output.evaluate(), value.into());
                assert!(c.is_memory_tainted(&access).unwrap());
                c.set_concrete_variable_value(&control, (1u64 << 25).into())
                    .unwrap();
            }
        }
    }
}

#[test]
fn ls64_tbi_and_symbolic_memory_arrays_retain_the_original_pointer_snapshot() {
    use ferriton_modes_core::Mode;
    let mut c = context();
    for mode in [Mode::MemoryArray, Mode::SymbolizeLoad, Mode::SymbolizeStore] {
        c.set_mode(mode, true);
    }
    write(&mut c, "x1", 0xab00000000001000u64.into());
    write(&mut c, "tcr_el1", (1u64 << 37).into());
    for (at, byte) in [(0x1000, 0x11), (0x2000, 0x22)] {
        c.write_memory_area(at, &[byte; 64], false).unwrap();
        for i in 0..64 {
            c.concretize_memory(&MemoryAccess::new(at + i, 1).unwrap())
                .unwrap();
        }
    }
    let pointer = c
        .symbolize_register(&c.register("x1").unwrap(), "ls64-pointer".into())
        .unwrap();
    c.set_register_taint(&c.register("x1").unwrap(), true)
        .unwrap();
    execute(&mut c, 0xf83fd020);
    let loaded = c.register_ast(&c.register("x0").unwrap()).unwrap();
    assert_eq!(loaded.evaluate(), 0x1111111111111111u64.into());
    c.set_concrete_variable_value(&pointer, 0xcd00000000002000u64.into())
        .unwrap();
    assert_eq!(loaded.evaluate(), 0x2222222222222222u64.into());
    assert!(c.is_register_tainted(&c.register("x0").unwrap()).unwrap());
}

#[test]
fn ls64_status_defaults_to_unsupported_and_gives_memory_a_fresh_unknown_input() {
    for word in [0xf820b022u32, 0xf820a022] {
        let mut c = context();
        c.write_memory_area(0x1000, &[0x5a; 64], false).unwrap();
        write(&mut c, "x0", 0x1234u32.into());
        write(&mut c, "x2", 0xabcdefu32.into());
        let instruction = execute(&mut c, word);
        assert_eq!(read(&mut c, "x0"), u64::MAX.into());
        assert_eq!(instruction.borrow().operands().len(), 3);
        assert_eq!(instruction.borrow().stores().len(), 1);
        assert!(instruction.borrow().loads().is_empty());
        let output = c
            .memory_ast(&mut MemoryAccess::new(0x1000, 64).unwrap())
            .unwrap();
        assert!(output.is_symbolized());
        let unknown = c
            .symbolic_variable_by_name("LS64 unsupported memory")
            .unwrap();
        c.set_concrete_variable_value(&unknown, 0x12345678u32.into())
            .unwrap();
        assert_eq!(output.evaluate(), 0x12345678u32.into());
        let previous_id = unknown.borrow().get_id();
        execute(&mut c, word);
        let newer = c
            .memory_ast(&mut MemoryAccess::new(0x1000, 64).unwrap())
            .unwrap();
        assert!(newer.is_symbolized());
        assert!(c.symbolic_variables().unwrap().iter().any(
            |(&id, v)| id != previous_id && v.borrow().get_alias() == "LS64 unsupported memory"
        ));
    }
}

#[test]
fn ls64_device_status_and_data_remain_symbolic_when_status_overwrites_a_source() {
    for first in (0..24).step_by(2) {
        for status in [first, 30, 31] {
            let mut c = context();
            write(&mut c, "sp", 0x2000u32.into());
            for offset in 0..8 {
                write(
                    &mut c,
                    &format!("x{}", first + offset),
                    (0x1020u32 + offset).into(),
                );
            }
            let input = c
                .symbolize_register(
                    &c.register(&format!("x{first}")).unwrap(),
                    "ls64-data".into(),
                )
                .unwrap();
            c.set_register_taint(&c.register(&format!("x{first}")).unwrap(), true)
                .unwrap();
            c.set_aarch64_ls64_device(|owner, request| {
                assert!(!request.accdata);
                assert_eq!(request.memory.size(), 64);
                Ok(Aarch64Ls64Response {
                    status: AstContext::extract(&owner.ast_context(), 63, 0, &request.data)?,
                    status_tainted: request.data_taint[0],
                    memory: request.data.clone(),
                    memory_taint: request.data_taint,
                })
            });
            execute(&mut c, 0xf820b3e0 | (status << 16) | first);
            assert_eq!(
                c.read_memory(&MemoryAccess::new(0x2000, 8).unwrap(), false)
                    .unwrap(),
                0x1020u32.into()
            );
            let output = c
                .memory_ast(&mut MemoryAccess::new(0x2000, 8).unwrap())
                .unwrap();
            assert!(
                c.is_memory_tainted(&MemoryAccess::new(0x2000, 8).unwrap())
                    .unwrap()
            );
            let status_node = if status == 31 {
                None
            } else {
                let register = c.register(&format!("x{status}")).unwrap();
                assert_eq!(read(&mut c, &format!("x{status}")), 0x1020u32.into());
                assert!(c.is_register_tainted(&register).unwrap());
                Some(c.register_ast(&register).unwrap())
            };
            c.set_concrete_variable_value(&input, 0xaabbccddu32.into())
                .unwrap();
            assert_eq!(output.evaluate(), 0xaabbccddu32.into());
            if let Some(status) = status_node {
                assert_eq!(status.evaluate(), 0xaabbccddu32.into());
            }
        }
    }
}

#[test]
fn ls64_accdata_replaces_only_the_first_low_half_before_endian_conversion() {
    for big_endian in [false, true] {
        let mut c = context();
        write(
            &mut c,
            "sctlr_el1",
            if big_endian { 1u64 << 25 } else { 0 }.into(),
        );
        write(&mut c, "x2", 0x1122334455667788u64.into());
        write(&mut c, "x3", 0x123456789abcdef0u64.into());
        write(&mut c, "accdata_el1", 0xffff0000aabbccddu64.into());
        let accdata = c
            .symbolize_register(&c.register("accdata_el1").unwrap(), "ls64-accdata".into())
            .unwrap();
        c.set_register_taint(&c.register("accdata_el1").unwrap(), true)
            .unwrap();
        c.set_aarch64_ls64_device(|owner, request| {
            assert!(request.accdata);
            Ok(Aarch64Ls64Response {
                status: AstContext::bitvector(&owner.ast_context(), 0x1234u32.into(), 64)?,
                status_tainted: false,
                memory: request.data.clone(),
                memory_taint: request.data_taint,
            })
        });
        execute(&mut c, 0xf820a022);
        let expected = 0x11223344aabbccddu64;
        assert_eq!(
            c.read_memory_area(0x1000, 8, false).unwrap(),
            if big_endian {
                expected.to_be_bytes()
            } else {
                expected.to_le_bytes()
            }
        );
        for byte in 0..16u64 {
            assert_eq!(
                c.is_memory_tainted(&MemoryAccess::new(0x1000 + byte, 1).unwrap())
                    .unwrap(),
                byte < 8 && ((byte < 4) != big_endian)
            );
        }
        let first = c
            .memory_ast(&mut MemoryAccess::new(0x1000, 8).unwrap())
            .unwrap();
        let second = c
            .memory_ast(&mut MemoryAccess::new(0x1008, 8).unwrap())
            .unwrap();
        c.set_concrete_variable_value(&accdata, 0x55555555deadbeefu64.into())
            .unwrap();
        assert_eq!(
            first.evaluate(),
            if big_endian {
                0x11223344deadbeefu64.swap_bytes()
            } else {
                0x11223344deadbeefu64
            }
            .into()
        );
        assert_eq!(
            second.evaluate(),
            if big_endian {
                0x123456789abcdef0u64.swap_bytes()
            } else {
                0x123456789abcdef0u64
            }
            .into()
        );
        assert_eq!(read(&mut c, "x0"), 0x1234u32.into());
    }
}

#[test]
fn ls64_device_defines_memory_updates_independently_of_numeric_status() {
    for status in [0u64, 1, 0x12345678] {
        let mut c = context();
        c.write_memory_area(0x1000, &[0xa5; 64], false).unwrap();
        write(&mut c, "x2", 0x11223344u32.into());
        c.set_aarch64_ls64_device(move |owner, request| {
            let old = owner.memory_ast(&mut request.memory.clone())?;
            let ast = owner.ast_context();
            let condition = AstContext::equal(
                &ast,
                &AstContext::extract(&ast, 0, 0, &request.data)?,
                &AstContext::bitvector(&ast, 1u32.into(), 1)?,
            )?;
            Ok(Aarch64Ls64Response {
                status: AstContext::bitvector(&ast, status.into(), 64)?,
                status_tainted: false,
                memory: AstContext::ite(&ast, &condition, &request.data, &old)?,
                memory_taint: [false; 64],
            })
        });
        let source = c
            .symbolize_register(&c.register("x2").unwrap(), "device-update".into())
            .unwrap();
        execute(&mut c, 0xf820b022);
        assert_eq!(read(&mut c, "x0"), status.into());
        assert_eq!(c.read_memory_area(0x1000, 64, false).unwrap(), [0xa5; 64]);
        let result = c
            .memory_ast(&mut MemoryAccess::new(0x1000, 8).unwrap())
            .unwrap();
        c.set_concrete_variable_value(&source, 0x11223345u32.into())
            .unwrap();
        assert_eq!(result.evaluate(), 0x11223345u32.into());
    }
}

#[test]
fn ls64_device_callback_follows_the_copied_concrete_callback_owner() {
    use std::cell::Cell;

    let mut donor_context = context();
    for offset in 0..8 {
        write(
            &mut donor_context,
            &format!("x{}", offset + 2),
            (0x100u32 + offset).into(),
        );
    }
    let called = Rc::new(Cell::new(false));
    let captured = called.clone();
    donor_context.set_aarch64_ls64_device(move |owner, request| {
        captured.set(true);
        Ok(Aarch64Ls64Response {
            status: AstContext::bitvector(&owner.ast_context(), 0x55u32.into(), 64)?,
            status_tainted: request.data_taint[0],
            memory: request.data.clone(),
            memory_taint: request.data_taint,
        })
    });
    let donor = Rc::new(RefCell::new(donor_context));
    let mut receiver = context();
    receiver.set_concrete_state(&donor).unwrap();

    execute(&mut receiver, 0xf820b022);
    assert!(called.get());
    assert_eq!(read(&mut receiver, "x0"), 0x55u32.into());
    assert_eq!(
        receiver.read_memory_area(0x1000, 64, false).unwrap(),
        (0..8u32)
            .flat_map(|offset| (0x100u64 + u64::from(offset)).to_le_bytes())
            .collect::<Vec<_>>()
    );
    donor.borrow_mut().clear_aarch64_ls64_device();
    donor
        .borrow_mut()
        .write_memory_area(0x1000, &[0x66; 64], false)
        .unwrap();
    receiver
        .write_memory_area(0x1000, &[0x77; 64], false)
        .unwrap();
    execute(&mut receiver, 0xf820b022);
    assert_eq!(read(&mut receiver, "x0"), u64::MAX.into());
    assert_eq!(
        receiver.read_memory_area(0x1000, 64, false).unwrap(),
        [0x77; 64]
    );
    let unknown = receiver
        .symbolic_variable_by_name("LS64 unsupported memory")
        .unwrap();
    let output = receiver
        .memory_ast(&mut MemoryAccess::new(0x1000, 64).unwrap())
        .unwrap();
    receiver
        .set_concrete_variable_value(&unknown, 0xabu32.into())
        .unwrap();
    assert_eq!(output.evaluate(), 0xabu32.into());
}

#[test]
fn ls64_faults_and_device_errors_do_not_publish_status_or_memory() {
    for word in [0xf820b022u32, 0xf820a022] {
        for fault in [0, 1, 2, 3, 4] {
            let mut c = context();
            write(&mut c, "pc", 0x4000u32.into());
            write(&mut c, "x0", 0x9876u32.into());
            c.write_memory_area(0x1000, &[0xa5; 64], false).unwrap();
            let seen = Rc::new(RefCell::new(false));
            let observed = seen.clone();
            c.set_aarch64_ls64_device(move |owner, request| {
                *observed.borrow_mut() = true;
                if fault == 2 {
                    return Err("device response unavailable".into());
                }
                Ok(Aarch64Ls64Response {
                    status: AstContext::bitvector(
                        &owner.ast_context(),
                        0u32.into(),
                        if fault == 3 { 32 } else { 64 },
                    )?,
                    status_tainted: false,
                    memory: request.data.clone(),
                    memory_taint: request.data_taint,
                })
            });
            if fault == 0 {
                write(&mut c, "x1", 0x1001u32.into());
            }
            if fault == 1 {
                c.add_aarch64_memory_fault(0x1020, 1, Aarch64MemoryFaultAccess::Write)
                    .unwrap();
            }
            if fault == 4 {
                c.on_memory_write(CallbackId(123), |_, _, _| {
                    Err("device write callback".into())
                });
            }
            let instruction = Rc::new(RefCell::new(
                Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
            ));
            let result = c.processing(&instruction);
            match fault {
                0 => assert_eq!(result.unwrap(), ExecutionFault::AlignmentFault),
                1 => assert_eq!(result.unwrap(), ExecutionFault::DataAbort),
                2 => assert_eq!(result.unwrap_err(), "device response unavailable"),
                3 => assert!(result.unwrap_err().contains("64-bit status")),
                _ => assert_eq!(result.unwrap_err(), "device write callback"),
            }
            assert_eq!(*seen.borrow(), fault >= 2);
            assert_eq!(read(&mut c, "x0"), 0x9876u32.into());
            assert_eq!(read(&mut c, "pc"), 0x4000u32.into());
            assert_eq!(c.read_memory_area(0x1000, 64, false).unwrap(), [0xa5; 64]);
        }
    }
}

#[test]
fn ls64_accdata_system_access_masks_reserved_bits_and_preserves_symbols() {
    let mut c = context();
    write(&mut c, "x1", u64::MAX.into());
    let variable = c
        .symbolize_register(&c.register("x1").unwrap(), "accdata-msr".into())
        .unwrap();
    c.set_register_taint(&c.register("x1").unwrap(), true)
        .unwrap();
    execute(&mut c, 0xd518d0a1);
    assert_eq!(read(&mut c, "accdata_el1"), 0xffffffffu32.into());
    execute(&mut c, 0xd538d0a0);
    let value = c.register_ast(&c.register("x0").unwrap()).unwrap();
    c.set_concrete_variable_value(&variable, 0x12345678abcdef01u64.into())
        .unwrap();
    assert_eq!(value.evaluate(), 0xabcdef01u32.into());
    assert!(c.is_register_tainted(&c.register("x0").unwrap()).unwrap());
    assert_eq!(c.register("accdata_el1").unwrap().get_id().0, 1288);
}

#[test]
fn ls64_device_recursion_errors_restore_the_guard_and_models_follow_callback_lifecycle() {
    let mut c = context();
    c.set_aarch64_ls64_device(|owner, _| {
        let nested = Rc::new(RefCell::new(Instruction::at(
            0x5000,
            &0xf820b022u32.to_le_bytes(),
        )?));
        owner.processing(&nested)?;
        Err("nested device unexpectedly returned".into())
    });
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0xf820b022u32.to_le_bytes()).unwrap(),
    ));
    assert!(
        c.processing(&instruction)
            .unwrap_err()
            .contains("Recursive LS64")
    );
    c.set_aarch64_ls64_device(|owner, request| {
        owner.clear_callbacks();
        Ok(Aarch64Ls64Response {
            status: AstContext::bitvector(&owner.ast_context(), 7u32.into(), 64)?,
            status_tainted: false,
            memory: request.data.clone(),
            memory_taint: request.data_taint,
        })
    });
    execute(&mut c, 0xf820b022);
    assert_eq!(read(&mut c, "x0"), 7u32.into());
    execute(&mut c, 0xf820b022);
    assert_eq!(read(&mut c, "x0"), u64::MAX.into());
    c.set_aarch64_ls64_device(|_, _| Err("model survived reset".into()));
    c.reset();
    write(&mut c, "x1", 0x1000u32.into());
    execute(&mut c, 0xf820b022);
    assert_eq!(read(&mut c, "x0"), u64::MAX.into());
}
