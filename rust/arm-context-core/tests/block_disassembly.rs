//! In-place block contracts without Python, JSON transport or native observers.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, MemoryAccess, OperandWrapper,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARM_NOP: &[u8] = &[0, 0xf0, 0x20, 0xe3];
const A64_NOP: &[u8] = &[0x1f, 0x20, 3, 0xd5];
const THUMB_NOP: &[u8] = &[0, 0xbf];

fn configured(architecture: Architecture) -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(architecture);
    context
}

fn block(codes: &[&[u8]]) -> Result<BasicBlock, String> {
    let mut block = BasicBlock::new();
    for (index, code) in codes.iter().enumerate() {
        let mut item = Instruction::at(0x9000 + index as u64 * 0x123, code)?;
        item.set_disassembly("seed".into());
        item.set_instruction_type(123);
        item.operands_mut()
            .push(OperandWrapper::from_immediate(&Immediate::new(7, 1)?));
        block.instructions_mut().push(item);
    }
    Ok(block)
}

fn addresses(block: &BasicBlock) -> Vec<u64> {
    block
        .instructions()
        .iter()
        .map(Instruction::address)
        .collect()
}

#[test]
fn architecture_guard_precedes_empty_and_any_slot_mutation() -> Result<(), String> {
    let mut context = ArmContext::new();
    let mut empty = BasicBlock::new();
    assert_eq!(
        context.disassemble_block(&mut empty, 1).err().as_deref(),
        Some("Context::checkArchitecture(): You must define an architecture.")
    );
    let mut values = block(&[&[]])?;
    values.instructions_mut()[0].set_size(u32::MAX);
    assert_eq!(
        context.disassemble_block(&mut values, 0).err().as_deref(),
        Some("Context::checkArchitecture(): You must define an architecture.")
    );
    assert_eq!(addresses(&values), [0x9000]);
    assert_eq!(values.instructions()[0].size(), u32::MAX);
    assert_eq!(values.instructions()[0].operands().len(), 1);
    Ok(())
}

#[test]
fn configured_empty_blocks_do_not_read_pc_or_memory() -> Result<(), String> {
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let mut context = configured(architecture);
        context.on_register_read(CallbackId(1), |_, _| Err("unexpected PC read".into()));
        context.on_memory_read(CallbackId(2), |_, _| Err("unexpected memory read".into()));
        context.disassemble_block(&mut BasicBlock::new(), 0)?;
        context.disassemble_block(&mut BasicBlock::new(), u64::MAX)?;
    }
    Ok(())
}

#[test]
fn zero_fallback_labels_do_not_replace_the_local_decoded_size_cursor() -> Result<(), String> {
    for (architecture, code) in [
        (Architecture::Arm32, ARM_NOP),
        (Architecture::Aarch64, A64_NOP),
    ] {
        let mut context = configured(architecture);
        let pc = context.register("pc")?;
        context.write_register(&pc, &0x4000u32.into(), false)?;
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        context.on_register_read(CallbackId(1), move |_, _| {
            count.set(count.get() + 1);
            Ok(())
        });
        let mut doubled = code.to_vec();
        doubled.extend_from_slice(code);
        let mut values = block(&[&doubled, code])?;
        context.disassemble_block(&mut values, 0)?;
        assert_eq!(addresses(&values), [0x4000, 4]);
        assert_eq!(values.instructions()[0].size(), 4);
        assert_eq!(values.instructions()[0].opcode_buffer()[..8], doubled);
        assert_eq!(context.read_register(&pc, false)?, 0x4000u32.into());
        assert_eq!(calls.get(), 1);
    }
    Ok(())
}

#[test]
fn wrapping_to_zero_repeats_pc_fallback_without_rebasing_later_slots() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    let pc = context.register("pc")?;
    context.write_register(&pc, &0x4000u32.into(), false)?;
    context.set_thumb(true);
    let mut values = block(&[THUMB_NOP, THUMB_NOP, THUMB_NOP])?;
    context.disassemble_block(&mut values, u64::MAX - 1)?;
    assert_eq!(addresses(&values), [u64::MAX - 1, 0x4000, 2]);
    assert!(values.instructions().iter().all(Instruction::is_thumb));
    Ok(())
}

#[test]
fn arm32_block_addresses_retain_the_full_u64_domain() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    let mut values = block(&[ARM_NOP, ARM_NOP])?;
    context.disassemble_block(&mut values, u64::from(u32::MAX) - 1)?;
    assert_eq!(
        addresses(&values),
        [u64::from(u32::MAX) - 1, u64::from(u32::MAX) + 3]
    );
    assert_eq!(values.last_address()?, u64::from(u32::MAX) + 3);
    Ok(())
}

#[test]
fn branch_and_return_do_not_stop_or_fetch_memory() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.on_memory_read(CallbackId(1), |_, _| {
        Err("in-place block must not fetch".into())
    });
    let mut values = block(&[&[0, 0, 0, 0x14], &[0xc0, 3, 0x5f, 0xd6], A64_NOP])?;
    context.disassemble_block(&mut values, 0x1000)?;
    assert_eq!(addresses(&values), [0x1000, 0x1004, 0x1008]);
    assert!(values.instructions()[0].is_control_flow());
    assert!(values.instructions()[1].is_control_flow());
    assert_eq!(values.instructions()[2].disassembly(), "nop");
    assert!(!context.is_memory_defined(&MemoryAccess::new(0x1000, 1)?)?);
    Ok(())
}

#[test]
fn zero_size_failure_retains_prefix_and_untouched_suffix() -> Result<(), String> {
    for (architecture, code, name) in [
        (Architecture::Arm32, ARM_NOP, "Arm32Cpu"),
        (Architecture::Aarch64, A64_NOP, "AArch64Cpu"),
    ] {
        let mut context = configured(architecture);
        let mut values = block(&[code, &[], code])?;
        for _ in 0..2 {
            assert_eq!(
                context.disassemble_block(&mut values, 0x1000).err(),
                Some(format!(
                    "{name}::disassembly(): Opcode and opcodeSize must be definied."
                ))
            );
            assert_eq!(addresses(&values), [0x1000, 0x1004, 0x9246]);
            assert_eq!(values.instructions()[0].disassembly(), "nop");
            assert_eq!(values.instructions()[1].disassembly(), "seed");
            assert_eq!(values.instructions()[1].operands().len(), 1);
            assert_eq!(values.instructions()[2].instruction_type(), 123);
            assert_eq!(values.instructions()[2].operands().len(), 1);
        }
    }
    Ok(())
}

#[test]
fn failed_decode_clears_only_the_visited_operands_after_cursor_assignment() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    let mut values = block(&[A64_NOP, &[0xff; 4], A64_NOP])?;
    assert_eq!(
        context
            .disassemble_block(&mut values, 0x1000)
            .err()
            .as_deref(),
        Some("AArch64Cpu::disassembly(): Failed to disassemble the given code.")
    );
    assert_eq!(addresses(&values), [0x1000, 0x1004, 0x9246]);
    assert!(values.instructions()[1].operands().is_empty());
    assert_eq!(values.instructions()[1].disassembly(), "seed");
    assert_eq!(values.instructions()[1].instruction_type(), 123);
    assert_eq!(values.instructions()[2].operands().len(), 1);
    Ok(())
}

#[test]
fn late_operand_failure_keeps_committed_header_and_original_suffix() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    let mut values = block(&[ARM_NOP, &[0xba, 0x0f, 7, 0xee], ARM_NOP])?;
    values.instructions_mut()[1].set_thumb(true);
    assert_eq!(
        context
            .disassemble_block(&mut values, 0x1000)
            .err()
            .as_deref(),
        Some("Arm32Cpu::disassembly(): Invalid operand.")
    );
    assert_eq!(addresses(&values), [0x1000, 0x1004, 0x9246]);
    assert_eq!(
        values.instructions()[1].disassembly(),
        "mcr p15, #0, r0, c7, c10, #5"
    );
    assert_eq!(values.instructions()[1].architecture(), 2);
    assert!(!values.instructions()[1].is_thumb());
    assert!(values.instructions()[1].operands().is_empty());
    assert_eq!(values.instructions()[2].disassembly(), "seed");
    Ok(())
}

#[test]
fn oversized_metadata_is_checked_only_when_visited_after_the_cursor_write() -> Result<(), String> {
    for (architecture, code) in [
        (Architecture::Arm32, ARM_NOP),
        (Architecture::Aarch64, A64_NOP),
    ] {
        for size in [17, u32::MAX] {
            let mut context = configured(architecture);
            let mut values = block(&[code, code, code])?;
            values.instructions_mut()[1].set_size(size);
            assert_eq!(
                context
                    .disassemble_block(&mut values, 0x1000)
                    .err()
                    .as_deref(),
                Some("Instruction::disassemble(): Opcode size exceeds the 16-byte buffer.")
            );
            assert_eq!(addresses(&values), [0x1000, 0x1004, 0x9246]);
            assert_eq!(values.instructions()[0].disassembly(), "nop");
            assert_eq!(values.instructions()[1].operands().len(), 1);
            assert_eq!(values.instructions()[1].size(), size);
            values.instructions_mut()[0].set_size(0);
            let error = context
                .disassemble_block(&mut values, 0x2000)
                .err()
                .ok_or("Missing size error")?;
            assert!(error.contains("Opcode and opcodeSize must be definied."));
            assert_eq!(values.instructions()[1].address(), 0x1004);
        }
    }
    Ok(())
}

#[test]
fn aarch64_keeps_initialized_slot_thumb_opcode_tail_and_graph_owners() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    let root = AstContext::bitvector(&context.ast_context(), 7u32.into(), 8)?;
    let expression = context.new_expression(Some(&root), "held".into())?;
    let reg = context.register("x0")?;
    let mut values = block(&[A64_NOP, A64_NOP])?;
    for (index, value) in values.instructions_mut().iter_mut().enumerate() {
        value.set_opcode(&[0xa5; 16])?;
        value.set_opcode(A64_NOP)?;
        value.set_thumb(index == 0);
        value.set_thread_id(37);
        value.add_symbolic_expression(Some(&expression))?;
        value
            .loads_mut()
            .insert(&MemoryAccess::new(0x8000, 1)?, Some(&root));
        value.reads_mut().insert(&reg, Some(&root));
    }
    let storage = values.instructions().as_ptr();
    context.disassemble_block(&mut values, 0x1000)?;
    assert_eq!(values.instructions().as_ptr(), storage);
    for (index, value) in values.instructions().iter().enumerate() {
        assert_eq!(value.is_thumb(), index == 0);
        assert_eq!(&value.opcode_buffer()[4..], &[0xa5; 12]);
        assert_eq!(value.thread_id(), 37);
        assert_eq!(value.loads().len(), 1);
        assert_eq!(value.reads().len(), 1);
        assert!(value.expressions()[0].ptr_eq(&expression));
        assert!(value.expressions()[0].root()?.ptr_eq(&root));
    }
    expression.set_comment("changed".into());
    assert!(
        values
            .instructions()
            .iter()
            .all(|value| value.expressions()[0].comment() == "changed")
    );
    Ok(())
}

#[test]
fn first_decoder_uses_saved_thumb_and_later_elements_use_the_new_live_mode() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    let pc = context.register("pc")?;
    context.on_register_read(CallbackId(1), move |owner, _| {
        owner.write_register(&pc, &0x5001u32.into(), false)?;
        owner.set_thumb(false);
        Ok(())
    });
    let mut values = block(&[THUMB_NOP, ARM_NOP])?;
    context.disassemble_block(&mut values, 0)?;
    assert_eq!(addresses(&values), [0x5000, 2]);
    assert_eq!(values.instructions()[0].size(), 2);
    assert_eq!(values.instructions()[1].size(), 4);
    assert!(
        values
            .instructions()
            .iter()
            .all(|value| !value.is_thumb() && value.disassembly() == "nop")
    );
    assert!(!context.is_thumb());
    Ok(())
}

#[test]
fn thrown_pc_callback_stays_suppressed_on_direct_and_scoped_retry() -> Result<(), String> {
    for scoped in [false, true] {
        let mut context = configured(Architecture::Arm32);
        let pc = context.register("pc")?;
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        context.on_register_read(CallbackId(1), move |owner, _| {
            count.set(count.get() + 1);
            owner.write_register(&pc, &0x6001u32.into(), false)?;
            owner.set_thumb(false);
            Err("pc-stop".into())
        });
        let values = Rc::new(RefCell::new(block(&[ARM_NOP, ARM_NOP])?));
        let results = Rc::new(RefCell::new(Vec::new()));
        if scoped {
            let values = values.clone();
            let results = results.clone();
            context.on_memory_read(CallbackId(2), move |owner, _| {
                results
                    .borrow_mut()
                    .push(owner.disassemble_block(&mut values.borrow_mut(), 0));
                Ok(())
            });
        }
        for attempt in 0..2 {
            if scoped {
                context.read_byte(0x8000, true)?;
            } else {
                results
                    .borrow_mut()
                    .push(context.disassemble_block(&mut values.borrow_mut(), 0));
            }
            let values = values.borrow();
            if attempt == 0 {
                assert_eq!(addresses(&values), [0, 0x9123]);
                assert!(values.instructions()[0].operands().is_empty());
                assert_eq!(values.instructions()[0].disassembly(), "seed");
            } else {
                assert_eq!(addresses(&values), [0x6000, 4]);
            }
        }
        assert_eq!(
            results.borrow()[0].as_ref().err().map(String::as_str),
            Some("pc-stop")
        );
        assert!(results.borrow()[1].is_ok());
        assert_eq!(calls.get(), 1);
    }
    Ok(())
}

#[test]
fn register_scoped_entry_reuses_active_suppression_and_the_actual_owner() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    let pc = context.register("pc")?;
    context.write_register(&pc, &0x4000u32.into(), false)?;
    let calls = Rc::new(RefCell::new(Vec::new()));
    let visits = calls.clone();
    context.on_register_read(CallbackId(1), move |owner, reg| {
        visits.borrow_mut().push(reg.get_name().to_owned());
        let mut values = block(&[A64_NOP, A64_NOP])?;
        owner.disassemble_block(&mut values, 0)?;
        assert_eq!(addresses(&values), [0x4000, 4]);
        owner.write_byte(0x9000, 0x5a, false)
    });
    let reg = context.register("x0")?;
    context.read_register(&reg, true)?;
    assert_eq!(*calls.borrow(), ["x0"]);
    assert_eq!(context.read_byte(0x9000, false)?, 0x5a);
    Ok(())
}

#[test]
fn it_conditions_persist_between_blocks_and_through_a_nested_it_error() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    let mut first = block(&[&[0x0c, 0xbf], &[0, 0x20]])?;
    context.disassemble_block(&mut first, 0x1000)?;
    assert_eq!(first.instructions()[1].condition(), 2);
    assert!(!first.instructions()[1].is_update_flag());
    let mut invalid = block(&[&[8, 0xbf], THUMB_NOP])?;
    assert_eq!(
        context
            .disassemble_block(&mut invalid, 0x2000)
            .err()
            .as_deref(),
        Some("Arm32Cpu::disassembly(): Nested IT instructions are not allowed.")
    );
    assert_eq!(invalid.instructions()[0].disassembly(), "it eq");
    assert_eq!(invalid.instructions()[1].address(), 0x9123);
    let mut later = block(&[&[0, 0x20], &[0, 0x20]])?;
    context.disassemble_block(&mut later, 0x3000)?;
    assert_eq!(later.instructions()[0].condition(), 12);
    assert!(!later.instructions()[0].is_update_flag());
    assert!(later.instructions()[1].is_update_flag());
    Ok(())
}

#[test]
fn nested_separate_block_consumes_the_same_hidden_it_state() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.disassemble_block(&mut block(&[&[8, 0xbf]])?, 0x1000)?;
    let seen = Rc::new(Cell::new(false));
    let nested_seen = seen.clone();
    context.on_register_read(CallbackId(1), move |owner, _| {
        let mut nested = block(&[&[0, 0x20]])?;
        owner.disassemble_block(&mut nested, 0x6000)?;
        assert_eq!(nested.instructions()[0].condition(), 2);
        assert!(!nested.instructions()[0].is_update_flag());
        nested_seen.set(true);
        Ok(())
    });
    let mut outer = block(&[&[0, 0x20], THUMB_NOP])?;
    context.disassemble_block(&mut outer, 0)?;
    assert!(seen.get());
    assert!(outer.instructions()[0].is_update_flag());
    assert_eq!(addresses(&outer), [0, 2]);
    Ok(())
}
