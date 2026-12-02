//! Memory execution models select the controls belonging to the analyzed program.

use ferriton_arm_context_core::{
    Aarch64Ls64Response, Aarch64MemoryModel, Architecture, ArmContext, CallbackId, ExecutionFault,
    InstructionHandle,
};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    write(&mut context, "x1", 0x1000u64);
    context
        .write_memory_area(0x1000, &[0x11, 0x22, 0x33, 0x44], false)
        .unwrap();
    context
}

fn write(context: &mut ArmContext, name: &str, value: u64) {
    context
        .write_register(&context.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn execute(context: &mut ArmContext, opcode: u32) -> (ExecutionFault, InstructionHandle) {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &opcode.to_le_bytes()).unwrap(),
    ));
    (context.processing(&instruction).unwrap(), instruction)
}

#[test]
fn default_el0_selects_e0e_instead_of_ee() {
    let mut context = context();
    write(&mut context, "sctlr_el1", 1 << 25);
    assert_eq!(execute(&mut context, 0xb9400020).0, ExecutionFault::NoFault);
    let result = context
        .read_register(&context.register("w0").unwrap(), false)
        .unwrap();
    assert_eq!(result, BigUint::from(0x44332211u32));

    write(&mut context, "sctlr_el1", 1 << 24);
    assert_eq!(execute(&mut context, 0xb9400020).0, ExecutionFault::NoFault);
    let result = context
        .read_register(&context.register("w0").unwrap(), false)
        .unwrap();
    assert_eq!(result, BigUint::from(0x11223344u32));
}

#[test]
fn default_el0_selects_sa0_instead_of_sa() {
    let mut context = context();
    write(&mut context, "sp", 0x1001);
    write(&mut context, "sctlr_el1", 1 << 4);
    assert_eq!(
        execute(&mut context, 0x394003e0).0,
        ExecutionFault::AlignmentFault
    );

    write(&mut context, "sctlr_el1", 1 << 3);
    assert_eq!(execute(&mut context, 0x394003e0).0, ExecutionFault::NoFault);
}

#[test]
fn default_el0_selects_ata0_and_tcf0_for_data_accesses() {
    let mut context = context();
    write(&mut context, "x1", 0x0500_0000_0000_1000);
    write(&mut context, "tcr_el1", 1 << 37);
    write(&mut context, "sctlr_el1", (1 << 42) | (1 << 38));
    assert_eq!(
        execute(&mut context, 0x39400020).0,
        ExecutionFault::DataAbort
    );

    write(&mut context, "sctlr_el1", (1 << 43) | (1 << 40));
    assert_eq!(execute(&mut context, 0x39400020).0, ExecutionFault::NoFault);
}

#[test]
fn flat_transfers_preserve_image_addresses_without_reading_or_replacing_controls() {
    for opcode in [
        0xb9400020, 0xb9000020, 0xa9400820, 0xa9000820, 0x3dc00020, 0x3d800020,
    ] {
        let mut context = context();
        context.set_aarch64_memory_model(Aarch64MemoryModel::Flat);
        let address = 0xab00_0000_0000_1001;
        write(&mut context, "x1", address);
        write(&mut context, "sctlr_el1", u64::MAX);
        write(&mut context, "tcr_el1", u64::MAX);
        context
            .write_memory_area(address, &[0x5a; 32], false)
            .unwrap();
        context.on_register_read(CallbackId(1), |_, register| {
            if matches!(register.get_name().as_str(), "sctlr_el1" | "tcr_el1") {
                Err("unrecorded architectural control read".into())
            } else {
                Ok(())
            }
        });
        let (fault, instruction) = execute(&mut context, opcode);
        assert_eq!(fault, ExecutionFault::NoFault, "{opcode:08x}");
        let instruction = instruction.borrow();
        let loads = instruction.loads().entries_by_address();
        let stores = instruction.stores().entries_by_address();
        let access = loads.first().or_else(|| stores.first()).unwrap();
        assert_eq!(access.value().address(), address);
        for name in ["sctlr_el1", "tcr_el1"] {
            assert_eq!(
                context
                    .read_register(&context.register(name).unwrap(), false)
                    .unwrap(),
                u64::MAX.into()
            );
        }
    }
}

#[test]
fn tag_instructions_have_the_same_support_and_default_effects_in_every_model() {
    for opcode in [
        0x9ac21020, 0x91830420, 0xd1820420, // IRG, ADDG, SUBG
        0xd9600020, 0xd9200820, 0xd9600820, 0xd9a00820, 0xd9e00820, 0x69000820, 0xd9e00020,
        0xd9a00020, 0xd9200020, // LDGM, STGM, STZGM
        0xd50b7423, 0xd50b7463, 0xd50b7483, // DC ZVA, GVA, GZVA using X3
    ] {
        let mut expected = None;
        for model in [
            Aarch64MemoryModel::El0,
            Aarch64MemoryModel::El1,
            Aarch64MemoryModel::Flat,
        ] {
            let mut context = if model == Aarch64MemoryModel::Flat {
                flat_context()
            } else {
                context()
            };
            context.set_aarch64_memory_model(model);
            write(&mut context, "x0", 0x0500000000001234);
            write(&mut context, "x2", 9);
            write(&mut context, "x3", 0x1003);
            context
                .write_memory_area(0xff0, &[0xab; 128], false)
                .unwrap();
            context.write_allocation_tag(0x1000, 5).unwrap();
            let (fault, instruction) = execute(&mut context, opcode);
            assert_eq!(fault, ExecutionFault::NoFault, "{model:?} {opcode:08x}");
            let observed = (
                read(&mut context, "x0"),
                read(&mut context, "x1"),
                context.read_memory_area(0xff0, 128, false).unwrap(),
                context.allocation_tag(0x1000).unwrap(),
            );
            if let Some(expected) = &expected {
                assert_eq!(&observed, expected, "{model:?} {opcode:08x}");
            } else {
                expected = Some(observed);
            }
            if model == Aarch64MemoryModel::Flat {
                assert_no_configuration_reads(&instruction);
                assert!(
                    !context
                        .is_register_tainted(&context.register("x0").unwrap())
                        .unwrap()
                );
                assert!(!context.is_memory_range_tainted(0xff0, 128).unwrap());
                assert_eq!(read(&mut context, "dczid_el0"), u64::MAX.into());
                assert_eq!(read(&mut context, "sctlr_el1"), u64::MAX.into());
            }
        }
    }
}

#[test]
fn el0_tag_transfers_use_ata0_and_el1_is_an_explicit_choice() {
    let mut context = context();
    write(&mut context, "x0", 0x0500_0000_0000_1000);
    write(&mut context, "sctlr_el1", 1 << 42);
    assert_eq!(execute(&mut context, 0xd9200820).0, ExecutionFault::NoFault);
    assert_eq!(context.allocation_tag(0x1000).unwrap(), 5);

    context.set_aarch64_memory_model(Aarch64MemoryModel::El1);
    context.write_allocation_tag(0x1000, 0).unwrap();
    assert_eq!(execute(&mut context, 0xd9200820).0, ExecutionFault::NoFault);
    assert_eq!(context.allocation_tag(0x1000).unwrap(), 0);
    write(&mut context, "sctlr_el1", 1 << 43);
    assert_eq!(execute(&mut context, 0xd9200820).0, ExecutionFault::NoFault);
    assert_eq!(context.allocation_tag(0x1000).unwrap(), 5);
}

#[test]
fn architectural_el0_retains_symbolic_e0e_and_requires_control_evidence() {
    let mut context = context();
    let register = context.register("sctlr_el1").unwrap();
    let control = context
        .symbolize_register(&register, "EL0 byte order".into())
        .unwrap();
    assert_eq!(execute(&mut context, 0xb9400020).0, ExecutionFault::NoFault);
    let result = context
        .register_ast(&context.register("w0").unwrap())
        .unwrap();
    context
        .set_concrete_variable_value(&control, BigUint::from(1u64 << 24))
        .unwrap();
    assert_eq!(result.evaluate(), BigUint::from(0x11223344u32));
    context
        .set_concrete_variable_value(&control, BigUint::from(1u64 << 25))
        .unwrap();
    assert_eq!(result.evaluate(), BigUint::from(0x44332211u32));

    context.on_register_read(CallbackId(2), |_, register| {
        if register.get_name() == "sctlr_el1" {
            Err("missing control evidence".into())
        } else {
            Ok(())
        }
    });
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0x39400020u32.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        context.processing(&instruction).unwrap_err(),
        "missing control evidence"
    );
}

#[test]
fn model_is_execution_configuration_and_reset_restores_el0() {
    let mut context = context();
    assert_eq!(context.aarch64_memory_model(), Aarch64MemoryModel::El0);
    context.set_aarch64_memory_model(Aarch64MemoryModel::Flat);
    context.set_architecture(Architecture::Aarch64);
    let donor = Rc::new(RefCell::new(self::context()));
    context.set_concrete_state(&donor).unwrap();
    assert_eq!(context.aarch64_memory_model(), Aarch64MemoryModel::Flat);
    context.reset();
    assert_eq!(context.aarch64_memory_model(), Aarch64MemoryModel::El0);
}

const CONFIGURATION: &[&str] = &[
    "sctlr_el1",
    "tcr_el1",
    "fpcr",
    "gcr_el1",
    "rgsr_el1",
    "dczid_el0",
    "gmid_el1",
    "accdata_el1",
    "apiakeyhi_el1",
    "apiakeylo_el1",
    "apibkeyhi_el1",
    "apibkeylo_el1",
    "apdakeyhi_el1",
    "apdakeylo_el1",
    "apdbkeyhi_el1",
    "apdbkeylo_el1",
    "apgakeyhi_el1",
    "apgakeylo_el1",
];

fn read(context: &mut ArmContext, name: &str) -> BigUint {
    context
        .read_register(&context.register(name).unwrap(), false)
        .unwrap()
}

fn flat_context() -> ArmContext {
    let mut context = context();
    context.set_aarch64_memory_model(Aarch64MemoryModel::Flat);
    for name in CONFIGURATION {
        let register = context.register(name).unwrap();
        write(&mut context, name, u64::MAX);
        context
            .symbolize_register(&register, format!("unused {name}"))
            .unwrap();
        context.set_register_taint(&register, true).unwrap();
    }
    context.on_register_read(CallbackId(99), |_, register| {
        if CONFIGURATION.contains(&register.get_name().as_str()) {
            Err("Flat observed live configuration".into())
        } else {
            Ok(())
        }
    });
    context
}

fn assert_no_configuration_reads(instruction: &InstructionHandle) {
    assert!(
        instruction
            .borrow()
            .reads()
            .entries_by_address()
            .iter()
            .all(|entry| { !CONFIGURATION.contains(&entry.value().get_name().as_str()) })
    );
}

#[test]
fn flat_dc_zva_uses_64_bytes_and_keeps_symbolic_addresses_and_pointer_taint() {
    for tainted in [false, true] {
        let mut context = flat_context();
        let start = 0xab00_0000_0000_1000;
        write(&mut context, "x3", start + 19);
        context
            .write_memory_area(start - 16, &[0xab; 96], false)
            .unwrap();
        context
            .set_memory_taint(&MemoryAccess::new(start, 64).unwrap(), true)
            .unwrap();
        let pointer = context.register("x3").unwrap();
        context
            .symbolize_register(&pointer, "zero block".into())
            .unwrap();
        context.set_register_taint(&pointer, tainted).unwrap();
        let (fault, instruction) = execute(&mut context, 0xd50b7423);
        assert_eq!(fault, ExecutionFault::NoFault);
        assert_no_configuration_reads(&instruction);
        assert_eq!(context.read_memory_area(start, 64, false).unwrap(), [0; 64]);
        assert_eq!(
            context.read_memory_area(start - 16, 16, false).unwrap(),
            [0xab; 16]
        );
        assert_eq!(
            context.read_memory_area(start + 64, 16, false).unwrap(),
            [0xab; 16]
        );
        assert_eq!(context.is_memory_range_tainted(start, 64).unwrap(), tainted);
        let current = instruction.borrow();
        for entry in current.stores().entries_by_address() {
            let memory = entry.value();
            assert!(memory.address() >= start && memory.address() < start + 64);
            assert!(memory.lea().unwrap().is_symbolized());
        }
    }
}

#[test]
fn flat_fpcr_defaults_do_not_discard_live_fpsr_or_input_dependencies() {
    let mut context = flat_context();
    write(&mut context, "s1", 1.0f32.to_bits() as u64);
    write(&mut context, "s2", 0);
    write(&mut context, "fpsr", 1 << 27);
    let source = context.register("s1").unwrap();
    let variable = context
        .symbolize_register(&source, "dividend".into())
        .unwrap();
    let (fault, instruction) = execute(&mut context, 0x1e221820); // FDIV S0,S1,S2
    assert_eq!(fault, ExecutionFault::NoFault);
    assert_no_configuration_reads(&instruction);
    assert_eq!(read(&mut context, "s0"), f32::INFINITY.to_bits().into());
    assert_eq!(read(&mut context, "fpsr"), ((1u64 << 27) | 2).into());
    assert!(
        !context
            .is_register_tainted(&context.register("s0").unwrap())
            .unwrap()
    );
    let result = context
        .register_ast(&context.register("s0").unwrap())
        .unwrap();
    context
        .set_concrete_variable_value(&variable, (-1.0f32).to_bits().into())
        .unwrap();
    assert_eq!(result.evaluate(), f32::NEG_INFINITY.to_bits().into());
    write(&mut context, "s1", 0);
    execute(&mut context, 0x1e221820);
    assert_eq!(read(&mut context, "fpsr"), ((1u64 << 27) | 3).into());

    write(&mut context, "s1", (1.0f32 + f32::EPSILON).to_bits() as u64);
    write(&mut context, "s2", (f32::EPSILON / 2.0).to_bits() as u64);
    execute(&mut context, 0x1e222820); // Round ties to even under the default FPCR.
    assert_eq!(
        read(&mut context, "s0"),
        (1.0f32 + 2.0 * f32::EPSILON).to_bits().into()
    );
}

#[test]
fn flat_explicit_system_transfers_read_live_configuration_and_condition_flags() {
    let mut context = context();
    context.set_aarch64_memory_model(Aarch64MemoryModel::Flat);
    write(&mut context, "x0", 1 << 22);
    execute(&mut context, 0xd51b4400); // MSR FPCR,X0
    execute(&mut context, 0xd53b4401); // MRS X1,FPCR
    assert_eq!(read(&mut context, "x1"), (1u64 << 22).into());
    write(&mut context, "dczid_el0", 7);
    execute(&mut context, 0xd53b00e5); // MRS X5,DCZID_EL0
    assert_eq!(read(&mut context, "x5"), 7u32.into());
    write(&mut context, "x0", 0xa1234567);
    let source = context.register("x0").unwrap();
    context.set_register_taint(&source, true).unwrap();
    execute(&mut context, 0xd51b4200); // MSR NZCV,X0
    execute(&mut context, 0xd53b4201); // MRS X1,NZCV
    assert_eq!(read(&mut context, "x1"), 0xa0000000u32.into());
    assert!(
        context
            .is_register_tainted(&context.register("x1").unwrap())
            .unwrap()
    );
    assert_eq!(read(&mut context, "n"), 1u32.into());
    assert_eq!(read(&mut context, "z"), 0u32.into());
}

#[test]
fn flat_fp_families_match_default_configuration_without_configuration_taint() {
    for (opcode, destination, streaming) in [
        (0x1e222820, "s0", false),     // Scalar arithmetic
        (0x1e220020, "s0", false),     // Integer conversion
        (0x1e634020, "h0", false),     // Extended conversion
        (0x6e42fc20, "q0", false),     // BF16 dot product
        (0x6e82e420, "q0", false),     // Complex arithmetic
        (0x4e22ec20, "q0", false),     // Widening FP16 FMA
        (0x65808020, "z0", false),     // SVE arithmetic
        (0x80822020, "za_row0", true), // SME outer product
    ] {
        let mut expected = None;
        for flat in [false, true] {
            let mut context = if flat { flat_context() } else { context() };
            if streaming {
                assert_eq!(execute(&mut context, 0xd503477f).0, ExecutionFault::NoFault);
                assert_eq!(read(&mut context, "svcr"), 3u32.into());
            }
            write(&mut context, "q1", 1.0f32.to_bits() as u64);
            write(&mut context, "q2", 2.0f32.to_bits() as u64);
            write(&mut context, "p0", 0x1111);
            write(&mut context, "p1", 0x1111);
            let (fault, instruction) = execute(&mut context, opcode);
            assert_eq!(fault, ExecutionFault::NoFault, "{opcode:08x}");
            let observed = (read(&mut context, destination), read(&mut context, "fpsr"));
            if let Some(expected) = &expected {
                assert_eq!(&observed, expected, "{opcode:08x}");
                assert_no_configuration_reads(&instruction);
                assert!(
                    !context
                        .is_register_tainted(&context.register(destination).unwrap())
                        .unwrap()
                );
                assert!(
                    !context
                        .is_register_tainted(&context.register("fpsr").unwrap())
                        .unwrap()
                );
                let result = context
                    .register_ast(&context.register(destination).unwrap())
                    .unwrap();
                assert!(!result.is_symbolized());
            } else {
                expected = Some(observed);
            }
            if streaming {
                execute(&mut context, 0xd503467f);
                assert_eq!(read(&mut context, "svcr"), 0u32.into());
            }
        }
    }
}

#[test]
fn flat_pauth_matches_default_enable_controls_and_keys_without_live_reads() {
    for opcode in [0xdac10020, 0xdac11020, 0x9ac23020, 0xf8200420] {
        let mut expected = None;
        for flat in [false, true] {
            let mut context = if flat { flat_context() } else { context() };
            write(&mut context, "x0", 0x12345678);
            write(&mut context, "x2", 0x42);
            let (fault, instruction) = execute(&mut context, opcode);
            assert_eq!(fault, ExecutionFault::NoFault, "{opcode:08x}");
            let observed = read(&mut context, "x0");
            if let Some(expected) = &expected {
                assert_eq!(&observed, expected, "{opcode:08x}");
                assert_no_configuration_reads(&instruction);
                assert!(
                    !context
                        .is_register_tainted(&context.register("x0").unwrap())
                        .unwrap()
                );
            } else {
                expected = Some(observed);
            }
        }
    }
}

#[test]
fn flat_ls64_device_uses_default_accdata_without_live_configuration_taint() {
    let mut context = flat_context();
    write(&mut context, "x2", 0x1122334455667788);
    write(&mut context, "x3", 0x123456789abcdef0);
    context.set_aarch64_ls64_device(|owner, request| {
        assert!(request.accdata);
        assert!(request.data_taint.iter().all(|tainted| !tainted));
        Ok(Aarch64Ls64Response {
            status: AstContext::bitvector(&owner.ast_context(), 0u32.into(), 64)?,
            status_tainted: false,
            memory: request.data.clone(),
            memory_taint: request.data_taint,
        })
    });
    let (fault, instruction) = execute(&mut context, 0xf820a022);
    assert_eq!(fault, ExecutionFault::NoFault);
    assert_no_configuration_reads(&instruction);
    assert_eq!(
        context.read_memory_area(0x1000, 8, false).unwrap(),
        0x1122334400000000u64.to_le_bytes()
    );
    assert!(!context.is_memory_range_tainted(0x1000, 64).unwrap());
    assert_eq!(read(&mut context, "accdata_el1"), u64::MAX.into());
}
