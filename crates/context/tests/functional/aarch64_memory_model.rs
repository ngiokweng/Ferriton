//! Memory execution models select the controls belonging to the analyzed program.

use ferriton_arm_context_core::{
    Aarch64MemoryModel, Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::Instruction;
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
fn flat_tag_instructions_are_unsupported_without_architectural_side_effects() {
    let mut context = context();
    context.set_aarch64_memory_model(Aarch64MemoryModel::Flat);
    context.on_register_read(CallbackId(1), |_, register| {
        if register.get_name() == "sctlr_el1" {
            Err("unexpected control read".into())
        } else {
            Ok(())
        }
    });
    assert_eq!(
        execute(&mut context, 0xd9200820).0,
        ExecutionFault::UndefinedInstruction
    );
    assert_eq!(context.allocation_tag(0x1000).unwrap(), 0);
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
