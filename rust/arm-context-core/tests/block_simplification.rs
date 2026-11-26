//! Public dead-store elimination, copied state, donor callbacks and native fault rules.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context(architecture: Architecture) -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(architecture);
    owner
}

fn block(words: &[u32]) -> BasicBlock {
    BasicBlock::from_instructions(
        &words
            .iter()
            .map(|word| Instruction::at(0, &word.to_le_bytes()).unwrap())
            .collect::<Vec<_>>(),
    )
}

fn value(owner: &mut ArmContext, name: &str) -> u64 {
    let register = owner.register(name).unwrap();
    owner
        .read_register(&register, false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}

fn write(owner: &mut ArmContext, name: &str, value: u64) {
    let register = owner.register(name).unwrap();
    owner
        .write_register(&register, &value.into(), false)
        .unwrap();
}

#[test]
fn empty_input_still_checks_the_symbolic_engine() {
    let error = ArmContext::new()
        .simplify_block(&BasicBlock::new(), false)
        .err()
        .unwrap();
    assert!(error.starts_with("Context::checkSymbolic()"));
    assert_eq!(
        context(Architecture::Aarch64)
            .simplify_block(&BasicBlock::new(), true)
            .unwrap()
            .size(),
        0
    );
}

#[test]
fn overwritten_writes_and_raw_padding_preserve_caller_and_input() {
    let mut owner = context(Architecture::Aarch64);
    write(&mut owner, "x0", 37);
    let register = owner.register("x0").unwrap();
    let variable = owner.symbolize_register(&register, "input".into()).unwrap();
    owner.set_register_taint(&register, true).unwrap();
    owner.set_mode(Mode::OnlyOnSymbolized, true);
    owner.set_mode(Mode::ConstantFolding, true);
    let input = block(&[0xd2800020, 0xd2800040, 0xd2800060]);
    let out = owner.simplify_block(&input, false).unwrap();
    assert_eq!(out.size(), 1);
    assert_eq!(out.instructions()[0].address(), 8);
    assert_eq!(out.instructions()[0].disassembly(), "mov x0, #3");
    assert_eq!(
        out.instructions()[0].expressions()[0]
            .root()
            .unwrap()
            .evaluate(),
        3u32.into()
    );
    let padded = owner.simplify_block(&input, true).unwrap();
    assert_eq!(padded.size(), 3);
    for (index, instruction) in padded.instructions()[..2].iter().enumerate() {
        assert_eq!(instruction.address(), index as u64 * 4);
        assert_eq!(
            &instruction.opcode_buffer()[..4],
            &0xd503201fu32.to_le_bytes()
        );
        assert_eq!(instruction.instruction_type(), 0);
        assert!(instruction.disassembly().is_empty());
        assert!(instruction.expressions().is_empty());
    }
    assert_eq!(value(&mut owner, "x0"), 37);
    assert_eq!(variable.borrow().get_alias(), "input");
    assert!(owner.is_register_symbolized(&register).unwrap());
    assert!(owner.taint_engine().unwrap().is_register_tainted(&register));
    assert!(owner.is_mode_enabled(Mode::ConstantFolding));
    assert!(
        input
            .instructions()
            .iter()
            .all(|instruction| instruction.instruction_type() == 0
                && instruction.expressions().is_empty())
    );
}

#[test]
fn output_compresses_gaps_but_expression_origins_keep_processed_addresses() {
    let mut owner = context(Architecture::Aarch64);
    let out = owner
        .simplify_block(
            &block(&[0xd2800021, 0xd2800040, 0xd2800060, 0x91000422]),
            false,
        )
        .unwrap();
    assert_eq!(out.size(), 3);
    assert_eq!(
        out.instructions()
            .iter()
            .map(Instruction::address)
            .collect::<Vec<_>>(),
        [0, 4, 8]
    );
    assert_eq!(out.instructions()[1].expressions()[0].address(), 8);
    assert_eq!(out.instructions()[2].expressions()[0].address(), 12);
}

#[test]
fn effective_address_dependencies_survive_overwritten_load_results() {
    let mut owner = context(Architecture::Aarch64);
    write(&mut owner, "x10", 0x1000);
    let out = owner
        .simplify_block(
            &block(&[0x9100054a, 0xf9400140, 0xd2800000, 0xd280000a]),
            false,
        )
        .unwrap();
    assert!(
        out.instructions()
            .iter()
            .any(|instruction| instruction.disassembly() == "add x10, x10, #1")
    );
    assert!(!out.instructions().iter().any(Instruction::is_memory_read));
    assert_eq!(value(&mut owner, "x10"), 0x1000);
}

#[test]
fn callback_mutations_target_donor_but_execution_uses_snapshot_values() {
    let mut owner = context(Architecture::Aarch64);
    write(&mut owner, "x0", 7);
    let count = Rc::new(Cell::new(0));
    let events = count.clone();
    owner.on_register_read(CallbackId(1), move |donor, _| {
        events.set(events.get() + 1);
        let register = donor.register("x0")?;
        donor.write_register(&register, &99u32.into(), false)
    });
    let out = owner.simplify_block(&block(&[0x91000401]), false).unwrap();
    assert!(count.get() > 0);
    assert_eq!(value(&mut owner, "x0"), 99);
    assert_eq!(
        out.instructions()[0].expressions()[0]
            .root()
            .unwrap()
            .evaluate(),
        8u32.into()
    );
}

#[test]
fn donor_memory_mutation_does_not_replace_the_copied_memory() {
    let mut owner = context(Architecture::Aarch64);
    write(&mut owner, "x10", 0x1000);
    owner
        .write_memory_area(0x1000, &7u64.to_le_bytes(), false)
        .unwrap();
    owner.on_memory_read(CallbackId(1), |donor, _| {
        donor.write_memory_area(0x1000, &99u64.to_le_bytes(), false)
    });
    let out = owner.simplify_block(&block(&[0xf9400140]), false).unwrap();
    assert_eq!(
        out.instructions()[0].expressions()[0]
            .root()
            .unwrap()
            .evaluate(),
        7u32.into()
    );
    assert_eq!(
        owner.read_memory_area(0x1000, 8, false).unwrap(),
        99u64.to_le_bytes()
    );
}

#[test]
fn scoped_nested_simplification_preserves_suppression_and_callback_registration() {
    let mut owner = context(Architecture::Aarch64);
    let counts = Rc::new(RefCell::new(Vec::new()));
    let results = counts.clone();
    owner.on_register_read(CallbackId(1), move |donor, _| {
        let out = donor.simplify_block(&block(&[0xd2800020, 0xd2800040]), false)?;
        results.borrow_mut().push(out.size());
        donor.on_register_write(CallbackId(7), |_, _, _| Ok(()));
        Ok(())
    });
    let out = owner.simplify_block(&block(&[0x91000401]), false).unwrap();
    assert_eq!(out.size(), 1);
    assert!(!counts.borrow().is_empty());
    assert!(counts.borrow().iter().all(|count| *count == 1));
    assert_eq!(owner.architecture(), Some(Architecture::Aarch64));
    write(&mut owner, "x0", 11);
    assert_eq!(value(&mut owner, "x0"), 11);
}

#[test]
fn errors_restore_owner_and_keep_native_callback_suppression() {
    let mut owner = context(Architecture::Aarch64);
    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    owner.on_register_read(CallbackId(1), move |_, _| {
        calls.set(calls.get() + 1);
        Err("stop".into())
    });
    let input = block(&[0xd2800020]);
    assert_eq!(owner.simplify_block(&input, false).err().unwrap(), "stop");
    assert_eq!(owner.architecture(), Some(Architecture::Aarch64));
    assert_eq!(owner.simplify_block(&input, false).unwrap().size(), 1);
    assert_eq!(count.get(), 1);
    write(&mut owner, "x0", 17);
    assert_eq!(value(&mut owner, "x0"), 17);
}

#[test]
fn thumb_owner_uses_fresh_arm_decoder_without_changing_owner_mode() {
    let mut owner = context(Architecture::Arm32);
    owner.set_thumb(true);
    assert_eq!(
        owner
            .simplify_block(&block(&[0xe3a00001]), false)
            .unwrap()
            .instructions()[0]
            .disassembly(),
        "mov r0, #1"
    );
    let thumb =
        BasicBlock::from_instructions(&[Instruction::at(0, &0x2001u16.to_le_bytes()).unwrap()]);
    assert_eq!(
        owner.simplify_block(&thumb, false).err().unwrap(),
        "Arm32Cpu::disassembly(): Failed to disassemble the given code."
    );
    assert!(owner.is_thumb());
}

#[test]
fn native_faults_stop_execution_without_rejecting_the_partial_result() {
    for (architecture, words, expected) in [
        (Architecture::Aarch64, vec![0xd4200000, 0xd2800040], 1),
        (Architecture::Arm32, vec![0xe7f000f0, 0xe3a00001], 0),
    ] {
        let mut owner = context(architecture);
        let input = block(&words);
        let out = owner.simplify_block(&input, true).unwrap();
        assert_eq!(out.size(), expected);
        let mut processed = input.clone();
        let fault = owner.processing_block(&mut processed, 0x4000).unwrap();
        assert_eq!(
            fault,
            if architecture == Architecture::Aarch64 {
                ExecutionFault::Breakpoint
            } else {
                ExecutionFault::UndefinedInstruction
            }
        );
    }
}

#[test]
fn snapshot_exclusive_tags_enable_store_without_consuming_donor_monitor() {
    let mut owner = context(Architecture::Aarch64);
    write(&mut owner, "x11", 0x1000);
    write(&mut owner, "x1", 37);
    let load = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0xc85f7d62u32.to_le_bytes()).unwrap(),
    ));
    owner.processing(&load).unwrap();
    let input = block(&[0xc8007d61]);
    for _ in 0..2 {
        let out = owner.simplify_block(&input, false).unwrap();
        assert!(out.instructions()[0].is_memory_write());
    }
    assert_eq!(
        owner
            .read_memory(&MemoryAccess::new(0x1000, 8).unwrap(), false)
            .unwrap(),
        0u32.into()
    );
    let store = Rc::new(RefCell::new(
        Instruction::at(0x5000, &0xc8007d61u32.to_le_bytes()).unwrap(),
    ));
    owner.processing(&store).unwrap();
    assert_eq!(value(&mut owner, "x0"), 0);
    assert_eq!(
        owner
            .read_memory(&MemoryAccess::new(0x1000, 8).unwrap(), false)
            .unwrap(),
        37u32.into()
    );
}

#[test]
fn simplified_register_programs_match_an_independent_model() {
    for seed in 0..64u64 {
        let mut owner = context(Architecture::Aarch64);
        write(&mut owner, "x0", seed);
        let input = block(&[0xd2800021, 0xd2800041, 0x91000402, 0xd2800061]);
        let mut optimized = owner.simplify_block(&input, false).unwrap();
        assert_eq!(optimized.size(), 2);
        owner.processing_block(&mut optimized, 0x4000).unwrap();
        assert_eq!(value(&mut owner, "x1"), 3);
        assert_eq!(value(&mut owner, "x2"), seed + 1);
    }
}
