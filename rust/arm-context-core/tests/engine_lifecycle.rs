//! Reusable analysis sessions, independent physical state and retained native graph rules.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{AstContext, BasicBlock, Instruction, MemoryAccess, print_node};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const NO_SYMBOLIC: &str = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.";
const NO_IR: &str =
    "Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first.";

fn context(arch: Architecture, thumb: bool) -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    owner.set_thumb(thumb);
    owner
}

#[test]
fn removed_cpu_keeps_metadata_memory_tags_and_decoder_configuration() {
    for (arch, thumb) in [
        (Architecture::Aarch64, false),
        (Architecture::Arm32, false),
        (Architecture::Arm32, true),
    ] {
        let mut owner = context(arch, thumb);
        let reg = owner
            .register(if arch == Architecture::Aarch64 {
                "x0"
            } else {
                "r0"
            })
            .unwrap();
        let memory = MemoryAccess::new(u64::MAX, 2).unwrap();
        owner.write_register(&reg, &37u32.into(), false).unwrap();
        owner.write_memory_area(u64::MAX, &[5, 6], false).unwrap();
        owner.set_memory_exclusive_tag(&memory, true).unwrap();
        let count = owner.all_registers().unwrap().len();
        owner.remove_engines();
        assert!(owner.is_architecture_valid());
        assert_eq!(owner.architecture(), Some(arch));
        assert_eq!(owner.is_thumb(), thumb);
        assert_eq!(owner.all_registers().unwrap().len(), count);
        assert_eq!(owner.read_register(&reg, false).unwrap(), 37u32.into());
        assert_eq!(owner.read_memory_area(u64::MAX, 2, false).unwrap(), [5, 6]);
        assert!(owner.is_memory_exclusive(&memory).unwrap());
        assert!(owner.is_memory_defined(&memory).unwrap());
        assert!(owner.is_register(&reg));
        assert_eq!(
            owner.parent_register(&reg).unwrap().get_id(),
            reg.get_parent()
        );
        assert_eq!(owner.symbolic_registry().err().unwrap(), NO_SYMBOLIC);
        assert_eq!(
            owner
                .build_semantics_block(&mut BasicBlock::new())
                .unwrap_err(),
            NO_IR
        );
        let mut nop = owner.nop_instruction().unwrap();
        nop.set_address(0x1000);
        owner.disassemble(&mut nop).unwrap();
        assert!(!nop.disassembly().is_empty());
        owner.clear_memory(&memory).unwrap();
        assert!(!owner.is_memory_defined(&memory).unwrap());
    }
}

#[test]
fn writes_commit_before_symbolic_guard_and_empty_area_does_not_need_an_engine() {
    for arch in [Architecture::Aarch64, Architecture::Arm32] {
        let mut owner = context(arch, false);
        let reg = owner
            .register(if arch == Architecture::Aarch64 {
                "x0"
            } else {
                "r0"
            })
            .unwrap();
        owner.remove_engines();
        assert_eq!(
            owner
                .write_register(&reg, &13u32.into(), false)
                .unwrap_err(),
            NO_SYMBOLIC
        );
        assert_eq!(owner.read_register(&reg, false).unwrap(), 13u32.into());
        assert_eq!(
            owner
                .write_memory_area(u64::MAX, &[21, 22, 23], false)
                .unwrap_err(),
            NO_SYMBOLIC
        );
        assert_eq!(
            owner.read_memory_area(u64::MAX, 3, false).unwrap(),
            [21, 22, 23]
        );
        owner.write_memory_area(u64::MAX, &[], false).unwrap();
        let overflow = (num_bigint::BigUint::from(1u32)) << reg.get_bit_size();
        assert_ne!(
            owner.write_register(&reg, &overflow, false).unwrap_err(),
            NO_SYMBOLIC
        );
        assert_eq!(owner.read_register(&reg, false).unwrap(), 13u32.into());
        owner.clear_architecture().unwrap();
        assert_eq!(owner.read_register(&reg, false).unwrap(), 0u32.into());
    }
}

#[test]
fn reinitialization_runs_a_second_symbolic_analysis_on_the_same_physical_cpu() {
    for (arch, thumb, code) in [
        (
            Architecture::Aarch64,
            false,
            0x91001401u32.to_le_bytes().to_vec(),
        ),
        (
            Architecture::Arm32,
            false,
            0xe2801005u32.to_le_bytes().to_vec(),
        ),
        (Architecture::Arm32, true, 0x1d41u16.to_le_bytes().to_vec()),
    ] {
        let mut owner = context(arch, thumb);
        owner.set_mode(Mode::PcTrackingSymbolic, false);
        let source = owner
            .register(if arch == Architecture::Aarch64 {
                "x0"
            } else {
                "r0"
            })
            .unwrap();
        let result = owner
            .register(if arch == Architecture::Aarch64 {
                "x1"
            } else {
                "r1"
            })
            .unwrap();
        owner.write_register(&source, &37u32.into(), false).unwrap();
        for iteration in 0..3 {
            owner.remove_engines();
            owner.init_engines().unwrap();
            let variable = owner
                .symbolize_register(&source, format!("input_{iteration}"))
                .unwrap();
            assert_eq!(variable.borrow().get_id(), 0);
            let instruction = Rc::new(RefCell::new(Instruction::at(0x4000, &code).unwrap()));
            assert_eq!(
                owner.processing(&instruction).unwrap(),
                ExecutionFault::NoFault
            );
            assert_eq!(owner.read_register(&result, false).unwrap(), 42u32.into());
            assert!(
                owner
                    .symbolic_register(&result)
                    .unwrap()
                    .unwrap()
                    .root()
                    .unwrap()
                    .is_symbolized()
            );
            assert_eq!(owner.is_thumb(), thumb);
        }
    }
}

#[test]
fn ast_identity_and_modes_follow_native_remove_init_reset_rules() {
    let mut owner = context(Architecture::Aarch64, false);
    owner.set_ast_representation_mode(2).unwrap();
    owner.set_mode(Mode::AstOptimizations, true);
    let old = owner.ast_context();
    owner.init_engines().unwrap();
    assert!(Rc::ptr_eq(&old, &owner.ast_context()));
    assert_eq!(owner.ast_representation_mode(), 2);
    owner.remove_engines();
    let removed = owner.ast_context();
    assert!(!Rc::ptr_eq(&old, &removed));
    assert_eq!(owner.ast_representation_mode(), 0);
    assert_eq!(old.borrow().representation(), 2);
    owner.set_ast_representation_mode(1).unwrap();
    owner.init_engines().unwrap();
    assert!(Rc::ptr_eq(&removed, &owner.ast_context()));
    assert!(owner.is_mode_enabled(Mode::AstOptimizations));
    owner.reset();
    assert_eq!(owner.ast_representation_mode(), 0);
    assert!(!owner.is_mode_enabled(Mode::AstOptimizations));
    assert_eq!(
        owner.set_ast_representation_mode(3).unwrap_err(),
        "AstRepresentation::setMode(): Invalid representation mode."
    );
    assert_eq!(owner.ast_representation_mode(), 0);
}

#[test]
fn retained_graphs_survive_removal_without_rebinding_to_the_new_context() {
    let mut owner = context(Architecture::Arm32, false);
    let register = owner.register("r0").unwrap();
    owner
        .write_register(&register, &37u32.into(), false)
        .unwrap();
    let var = owner.symbolize_register(&register, "old".into()).unwrap();
    let root = AstContext::variable(&owner.ast_context(), var.clone()).unwrap();
    let expression = owner.symbolic_register(&register).unwrap().unwrap();
    owner.remove_engines();
    owner.init_engines().unwrap();
    let fresh = owner.new_symbolic_variable(32, "fresh".into()).unwrap();
    let new_root = AstContext::variable(&owner.ast_context(), fresh.clone()).unwrap();
    owner
        .set_concrete_variable_value(&fresh, 9u32.into())
        .unwrap();
    assert_eq!(new_root.evaluate(), 9u32.into());
    assert_eq!(root.evaluate(), 37u32.into());
    assert_eq!(expression.root().unwrap().evaluate(), 37u32.into());
    assert_eq!(print_node(&root).unwrap(), "old");
}

#[test]
fn direct_init_keeps_displaced_engine_owned_nodes_alive() {
    let mut owner = context(Architecture::Aarch64, false);
    let register = owner.register("x0").unwrap();
    owner
        .write_register(&register, &37u32.into(), false)
        .unwrap();
    drop(
        owner
            .symbolize_register(&register, "old_owner".into())
            .unwrap(),
    );
    owner.init_engines().unwrap();
    let fresh = owner.new_symbolic_variable(64, "new_owner".into()).unwrap();
    let reused = AstContext::variable(&owner.ast_context(), fresh.clone()).unwrap();
    assert_eq!(print_node(&reused).unwrap(), "old_owner");
    owner
        .set_concrete_variable_value(&fresh, 9u32.into())
        .unwrap();
    assert_eq!(reused.evaluate(), 9u32.into());
    owner.init_engines().unwrap();
    let narrow = owner.new_symbolic_variable(8, "narrow".into()).unwrap();
    assert_eq!(
        AstContext::variable(&owner.ast_context(), narrow)
            .err()
            .unwrap(),
        "AstContext::variable(): Missmatching variable size."
    );
}

#[test]
fn unconfigured_lifecycle_keeps_reset_noop_and_removal_replaces_ast() {
    let mut owner = ArmContext::new();
    owner.set_ast_representation_mode(2).unwrap();
    let old = owner.ast_context();
    owner.reset();
    assert!(Rc::ptr_eq(&old, &owner.ast_context()));
    assert_eq!(owner.ast_representation_mode(), 2);
    assert_eq!(
        owner.init_engines().unwrap_err(),
        "Context::checkArchitecture(): You must define an architecture."
    );
    owner.remove_engines();
    assert!(!owner.is_architecture_valid());
    assert_eq!(owner.ast_representation_mode(), 0);
    let second = owner.ast_context();
    owner.remove_engines();
    assert!(!Rc::ptr_eq(&second, &owner.ast_context()));
    let register = context(Architecture::Arm32, false).register("r0").unwrap();
    assert_eq!(owner.symbolic_expressions().err().unwrap(), NO_SYMBOLIC);
    assert_eq!(owner.symbolic_variables().err().unwrap(), NO_SYMBOLIC);
    assert_eq!(
        owner.symbolic_register(&register).err().unwrap(),
        NO_SYMBOLIC
    );
    assert_eq!(
        owner.is_register_symbolized(&register).unwrap_err(),
        NO_SYMBOLIC
    );
}

#[test]
fn engine_replacement_preserves_active_thumb_it_decoder_state() {
    let mut owner = context(Architecture::Arm32, true);
    let mut it = Instruction::at(0x1000, &[0x08, 0xbf]).unwrap();
    owner.disassemble(&mut it).unwrap();
    owner.remove_engines();
    owner.init_engines().unwrap();
    let mut next = Instruction::at(0x1002, &[0x01, 0x20]).unwrap();
    owner.disassemble(&mut next).unwrap();
    assert_eq!(next.condition(), 2);
    assert_eq!(next.disassembly(), "movs r0, #1");
}

#[test]
fn scoped_lifecycle_retains_cpu_and_callback_registration() {
    let mut owner = context(Architecture::Aarch64, false);
    let register = owner.register("x0").unwrap();
    owner
        .write_register(&register, &37u32.into(), false)
        .unwrap();
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    owner.on_register_read(CallbackId(901), move |scoped, _| {
        observed.set(observed.get() + 1);
        scoped.remove_engines();
        assert!(scoped.is_architecture_valid());
        assert_eq!(scoped.read_byte(0, false)?, 0);
        scoped.set_ast_representation_mode(2)?;
        scoped.init_engines()?;
        assert_eq!(scoped.ast_representation_mode(), 2);
        Ok(())
    });
    for _ in 0..2 {
        assert_eq!(owner.read_register(&register, true).unwrap(), 37u32.into());
    }
    assert_eq!(calls.get(), 2);
    owner.remove_engines();
    owner.reset();
    owner.read_register(&register, true).unwrap();
    assert_eq!(calls.get(), 2);
}

#[test]
fn detached_transplant_commits_physical_state_and_donor_callbacks_before_error() {
    let donor = Rc::new(RefCell::new(context(Architecture::Arm32, false)));
    let register = donor.borrow().register("r0").unwrap();
    donor
        .borrow_mut()
        .write_register(&register, &37u32.into(), false)
        .unwrap();
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    donor
        .borrow_mut()
        .on_register_read(CallbackId(1), move |_, _| {
            observed.set(observed.get() + 1);
            Ok(())
        });
    donor.borrow_mut().remove_engines();
    let mut owner = context(Architecture::Arm32, true);
    owner.remove_engines();
    assert_eq!(owner.set_concrete_state(&donor).unwrap_err(), NO_SYMBOLIC);
    assert_eq!(owner.read_register(&register, true).unwrap(), 37u32.into());
    assert_eq!(calls.get(), 1);
    owner.init_engines().unwrap();
    assert_eq!(owner.read_register(&register, true).unwrap(), 37u32.into());
    assert_eq!(calls.get(), 2);
    assert!(owner.is_thumb());
}

#[test]
fn missing_symbolic_engine_after_lea_refresh_keeps_memory_callback_suppressed() {
    let mut owner = context(Architecture::Arm32, false);
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    owner.on_memory_read(CallbackId(5), move |scoped, _| {
        observed.set(observed.get() + 1);
        scoped.remove_engines();
        Ok(())
    });
    let mut memory = MemoryAccess::new(0x1000, 1).unwrap();
    owner.init_lea_ast(&mut memory, true).unwrap();
    assert_eq!(
        owner.read_memory_with_lea(&mut memory, true).unwrap_err(),
        NO_SYMBOLIC
    );
    owner.init_engines().unwrap();
    owner.read_byte(0x1000, true).unwrap();
    assert_eq!(calls.get(), 1);
}
