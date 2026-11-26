//! Public consumers for runtime ARM inspection and raw NOP patch preparation.

use ferriton_architecture_values_core::{Endianness, REGISTER_ID_COUNT, Register, RegisterId};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context(arch: Architecture, thumb: bool) -> ArmContext {
    let mut result = ArmContext::new();
    result.set_architecture(arch);
    result.set_thumb(thumb);
    result
}

#[test]
fn unconfigured_queries_keep_native_defaults_and_distinct_errors() {
    let owner = ArmContext::new();
    assert!(!owner.is_architecture_valid());
    assert_eq!(owner.gpr_bit_size(), Ok(0));
    assert_eq!(owner.gpr_size(), 0);
    assert_eq!(owner.register_count(), 0);
    assert!(!owner.is_register_valid_id(RegisterId(288)));
    assert!(!owner.is_flag_id(RegisterId(552)));
    assert_eq!(
        owner.endianness().unwrap_err(),
        "Architecture::getEndianness(): You must define an architecture."
    );
    assert_eq!(
        owner.all_registers().unwrap_err(),
        "Context::checkArchitecture(): You must define an architecture."
    );
    assert_eq!(
        owner.parent_registers().unwrap_err(),
        "Context::checkArchitecture(): You must define an architecture."
    );
    assert!(owner.nop_instruction().is_err());
    for name in ["x0", "r0", "", "NO_REGISTER", "X0", "x0\0other"] {
        assert_eq!(
            owner.register(name).unwrap_err(),
            "Architecture::getRegister(): You must define an architecture."
        );
    }
    assert_eq!(
        owner.register_by_id(RegisterId(0)).unwrap_err(),
        "Architecture::getRegister(): You must define an architecture."
    );
    assert_eq!(
        owner.parent_register_by_id(RegisterId(0)).unwrap_err(),
        "Architecture::getParentRegister(): You must define an architecture."
    );
}

#[test]
fn inventories_are_owned_sorted_and_classify_every_global_id() {
    for arch in [Architecture::Aarch64, Architecture::Arm32] {
        let owner = context(arch, false);
        assert!(matches!(owner.endianness(), Ok(Endianness::Little)));
        let registers = owner.all_registers().unwrap();
        assert_eq!(
            registers.len(),
            if arch == Architecture::Aarch64 {
                997
            } else {
                21
            }
        );
        assert_eq!(owner.register_count(), REGISTER_ID_COUNT);
        assert!(
            registers
                .windows(2)
                .all(|pair| pair[0].get_id() < pair[1].get_id())
        );
        let ids: std::collections::BTreeSet<_> = registers.iter().map(Register::get_id).collect();
        let mut flags = 0;
        for id in 0..REGISTER_ID_COUNT as u32 + 2 {
            let id = RegisterId(id);
            let valid = ids.contains(&id);
            assert_eq!(owner.is_register_valid_id(id), valid);
            assert_eq!(owner.is_register_id(id) || owner.is_flag_id(id), valid);
            assert!(!(owner.is_register_id(id) && owner.is_flag_id(id)));
            flags += usize::from(owner.is_flag_id(id));
        }
        assert_eq!(flags, 4);
        let parents = owner.parent_registers().unwrap();
        assert!(parents.iter().all(|reg| reg.get_id() == reg.get_parent()));
        let mut copy = registers[0].clone();
        copy.set_high(7).unwrap();
        assert_ne!(
            copy.get_bit_size(),
            owner.register_by_id(copy.get_id()).unwrap().get_bit_size()
        );
    }
}

#[test]
fn value_parent_resolution_uses_supplied_parent_and_classifies_only_the_id() {
    let owner = context(Architecture::Aarch64, false);
    let x0 = owner.register("x0").unwrap();
    let x1 = owner.register("x1").unwrap();
    let value = Register::new(x0.get_id(), "c".into(), x1.get_id(), 7, 0, false).unwrap();
    assert_eq!(owner.parent_register(&value).unwrap(), x1);
    assert_eq!(owner.parent_register_by_id(value.get_id()).unwrap(), x0);
    assert!(owner.is_register(&value));
    assert!(!owner.is_flag(&value));
    let invalid = Register::new(RegisterId(0), "foreign".into(), x1.get_id(), 7, 0, true).unwrap();
    assert_eq!(owner.parent_register(&invalid).unwrap(), x1);
    assert!(!owner.is_register_valid(&invalid));
}

#[test]
fn aliases_and_foreign_architecture_ids_resolve_against_current_cpu() {
    let mut owner = context(Architecture::Aarch64, false);
    let child = owner.register("w3").unwrap();
    assert_eq!(
        owner.parent_register(&child).unwrap(),
        owner.register("x3").unwrap()
    );
    let snapshot = owner.all_registers().unwrap();
    owner.set_architecture(Architecture::Arm32);
    assert!(!owner.is_register_valid(&child));
    assert!(owner.parent_register_by_id(child.get_id()).is_err());
    assert_eq!(snapshot.len(), 997);
    assert_eq!(owner.gpr_size(), 4);
    assert_eq!(owner.gpr_bit_size(), Ok(32));
}

#[test]
fn raw_nops_execute_with_independent_program_counter_and_preserve_inputs() {
    for (arch, thumb, size) in [
        (Architecture::Aarch64, false, 4),
        (Architecture::Arm32, false, 4),
        (Architecture::Arm32, true, 2),
    ] {
        for value in [0u64, 1, 37, u32::MAX as u64] {
            let mut owner = context(arch, thumb);
            let input = owner
                .register(if arch == Architecture::Aarch64 {
                    "x0"
                } else {
                    "r0"
                })
                .unwrap();
            owner.write_register(&input, &value.into(), false).unwrap();
            let mut patch = owner.nop_instruction().unwrap();
            assert_eq!(patch.size(), size);
            assert_eq!(patch.instruction_type(), 0);
            assert_eq!(patch.architecture(), 0);
            assert_eq!(patch.address(), 0);
            assert_eq!(patch.disassembly(), "");
            assert!(patch.expressions().is_empty());
            patch.set_address(0x1000);
            let patch = Rc::new(RefCell::new(patch));
            assert_eq!(owner.processing(&patch), Ok(ExecutionFault::NoFault));
            assert_eq!(owner.read_register(&input, false), Ok(value.into()));
            let pc = owner.register("pc").unwrap();
            assert_eq!(
                owner.read_register(&pc, false),
                Ok((0x1000u32 + size).into())
            );
            assert_eq!(patch.borrow().disassembly(), "nop");
        }
    }
}

#[test]
fn thumb_factory_tracks_mode_without_advancing_it_decoder_state() {
    let mut owner = context(Architecture::Arm32, true);
    let mut it = Instruction::at(0x1000, &[0x08, 0xbf]).unwrap();
    owner.disassemble(&mut it).unwrap();
    for _ in 0..3 {
        assert_eq!(owner.nop_instruction().unwrap().size(), 2);
    }
    let mut instruction = Instruction::at(0x1002, &[0x00, 0xbf]).unwrap();
    owner.disassemble(&mut instruction).unwrap();
    assert_eq!(instruction.condition(), it.condition());
    owner.set_thumb(false);
    assert_eq!(
        &owner.nop_instruction().unwrap().opcode_buffer()[..4],
        &[0x00, 0xf0, 0x20, 0xe3]
    );
    owner.set_thumb(true);
    assert_eq!(
        &owner.nop_instruction().unwrap().opcode_buffer()[..2],
        &[0x00, 0xbf]
    );
}

#[test]
fn scoped_inspection_and_nop_execution_share_the_live_owner() {
    for (arch, thumb) in [
        (Architecture::Aarch64, false),
        (Architecture::Arm32, false),
        (Architecture::Arm32, true),
    ] {
        let mut owner = context(arch, thumb);
        let visits = Rc::new(Cell::new(0));
        let observed = visits.clone();
        owner.on_memory_read(CallbackId(1), move |scope, _| {
            assert!(scope.is_architecture_valid());
            assert_eq!(scope.architecture(), Some(arch));
            assert_eq!(scope.register_count(), REGISTER_ID_COUNT);
            assert_eq!(
                scope.all_registers()?.len(),
                if arch == Architecture::Aarch64 {
                    997
                } else {
                    21
                }
            );
            assert!(!scope.parent_registers()?.is_empty());
            let mut patch = scope.nop_instruction()?;
            patch.set_address(0x2000);
            assert_eq!(
                scope.processing(&Rc::new(RefCell::new(patch)))?,
                ExecutionFault::NoFault
            );
            observed.set(observed.get() + 1);
            Ok(())
        });
        assert_eq!(owner.read_byte(7, true), Ok(0));
        assert_eq!(visits.get(), 1);
        let pc = owner.register("pc").unwrap();
        assert_eq!(
            owner.read_register(&pc, false),
            Ok((0x2000u32 + if thumb { 2 } else { 4 }).into())
        );
    }
}

#[test]
fn pure_metadata_queries_do_not_run_concrete_callbacks() {
    let mut owner = context(Architecture::Aarch64, false);
    let count = Rc::new(Cell::new(0));
    let observed = count.clone();
    owner.on_register_read(CallbackId(1), move |_, _| {
        observed.set(observed.get() + 1);
        Ok(())
    });
    let reg = owner.register("x0").unwrap();
    owner.all_registers().unwrap();
    owner.parent_registers().unwrap();
    owner.parent_register(&reg).unwrap();
    owner.nop_instruction().unwrap();
    assert_eq!(count.get(), 0);
    owner.read_register(&reg, true).unwrap();
    assert_eq!(count.get(), 1);
}
