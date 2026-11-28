//! Exclusive monitor boundaries observed through public load/store and callback APIs.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, CallbackKind, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

const LDXR: u32 = 0xc85f7d62;
const LDXRB: u32 = 0x085f7d62;
const STXR: u32 = 0xc8007d61;

fn context() -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    for (name, value) in [("x11", 0x1000u64), ("x1", 0x8877665544332211)] {
        let register = owner.register(name).unwrap();
        owner
            .write_register(&register, &value.into(), false)
            .unwrap();
    }
    owner
        .write_memory_area(0x1000, &(0..16).collect::<Vec<u8>>(), false)
        .unwrap();
    owner
}

fn instruction(word: u32) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_opcode(&word.to_le_bytes()).unwrap();
    value.set_address(0x4000);
    Rc::new(RefCell::new(value))
}

fn process(owner: &mut ArmContext, word: u32) {
    assert_eq!(
        owner.processing(&instruction(word)).unwrap(),
        ExecutionFault::NoFault
    );
}

fn value(owner: &mut ArmContext, name: &str) -> u64 {
    owner
        .read_register(&owner.register(name).unwrap(), false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}

#[test]
fn one_tagged_byte_is_enough_for_a_wider_store_exclusive() {
    let mut owner = context();
    process(&mut owner, LDXRB);
    process(&mut owner, STXR);
    assert_eq!(value(&mut owner, "x0"), 0);
    assert_eq!(
        owner.read_memory_area(0x1000, 8, false).unwrap(),
        0x8877665544332211u64.to_le_bytes()
    );
    process(&mut owner, STXR);
    assert_eq!(value(&mut owner, "x0"), 1);
}

#[test]
fn an_ordinary_store_preserves_existing_exclusive_tags() {
    let mut owner = context();
    process(&mut owner, LDXRB);
    process(&mut owner, 0xb9000161);
    process(&mut owner, STXR);
    assert_eq!(value(&mut owner, "x0"), 0);
}

#[test]
fn status_alias_clears_source_taint_after_its_value_is_read() {
    let mut owner = context();
    let source = owner.register("x1").unwrap();
    owner.set_register_taint(&source, true).unwrap();
    process(&mut owner, LDXR);
    process(&mut owner, STXR | (1 << 16));
    assert_eq!(value(&mut owner, "x1"), 0);
    assert!(!owner.taint_engine().unwrap().is_register_tainted(&source));
    assert_eq!(
        owner.read_memory_area(0x1000, 8, false).unwrap(),
        0x8877665544332211u64.to_le_bytes()
    );
    assert!(
        !owner
            .taint_engine()
            .unwrap()
            .is_memory_tainted(&MemoryAccess::new(0x1000, 8).unwrap())
    );
}

#[test]
fn failed_store_callback_keeps_monitor_tags_for_a_retry() {
    let mut owner = context();
    process(&mut owner, LDXR);
    owner.on_memory_write(CallbackId(1), |_, _, _| Err("exclusive-memory-stop".into()));
    let current = instruction(STXR);
    assert_eq!(
        owner.processing(&current).unwrap_err(),
        "exclusive-memory-stop"
    );
    assert_eq!(value(&mut owner, "x0"), 0);
    assert_eq!(
        owner.read_memory_area(0x1000, 8, false).unwrap(),
        (0..8).collect::<Vec<u8>>()
    );
    owner
        .remove_callback(CallbackKind::MemoryWrite, CallbackId(1))
        .unwrap();
    process(&mut owner, STXR);
    assert_eq!(value(&mut owner, "x0"), 0);
}

#[test]
fn failed_load_destination_does_not_install_monitor_tags() {
    let mut owner = context();
    owner.on_register_write(CallbackId(1), |_, register, _| {
        if register.get_name() == "x2" {
            Err("exclusive-destination-stop".into())
        } else {
            Ok(())
        }
    });
    assert_eq!(
        owner.processing(&instruction(LDXR)).unwrap_err(),
        "exclusive-destination-stop"
    );
    owner
        .remove_callback(CallbackKind::RegisterWrite, CallbackId(1))
        .unwrap();
    process(&mut owner, STXR);
    assert_eq!(value(&mut owner, "x0"), 1);
}

#[test]
fn pc_failure_occurs_after_load_tags_are_set_and_store_tags_are_cleared() {
    for loading in [false, true] {
        let mut owner = context();
        if !loading {
            process(&mut owner, LDXR);
        }
        owner.on_register_write(CallbackId(1), |_, register, _| {
            if register.get_name() == "pc" {
                Err("exclusive-pc-stop".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(
            owner
                .processing(&instruction(if loading { LDXR } else { STXR }))
                .unwrap_err(),
            "exclusive-pc-stop"
        );
        owner
            .remove_callback(CallbackKind::RegisterWrite, CallbackId(1))
            .unwrap();
        process(&mut owner, STXR);
        assert_eq!(value(&mut owner, "x0"), u64::from(!loading));
    }
}
