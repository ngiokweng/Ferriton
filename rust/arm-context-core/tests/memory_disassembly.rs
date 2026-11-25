//! Count-bounded memory decoder contracts without Python or native observers.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::MemoryAccess;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn configured(architecture: Architecture) -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(architecture);
    context
}

const ARM_NOP: [u8; 4] = [0, 0xf0, 0x20, 0xe3];
const A64_NOP: [u8; 4] = [0x1f, 0x20, 3, 0xd5];
const THUMB_NOP: [u8; 2] = [0, 0xbf];

#[test]
fn architecture_precedes_zero_count_and_impossible_capacity() -> Result<(), String> {
    let mut context = ArmContext::new();
    for count in [0, usize::MAX] {
        assert_eq!(
            context.disassemble_memory(0, count).err().as_deref(),
            Some("Context::checkArchitecture(): You must define an architecture.")
        );
    }
    context.set_architecture(Architecture::Arm32);
    let visits = Rc::new(Cell::new(0));
    let calls = visits.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        calls.set(calls.get() + 1);
        Ok(())
    });
    assert_eq!(
        context.disassemble_memory(0, usize::MAX).err().as_deref(),
        Some("Context::disassemble_memory(): Unable to reserve instruction capacity.")
    );
    assert!(context.disassemble_memory(0, 0)?.is_empty());
    assert_eq!(visits.get(), 0);
    Ok(())
}

#[test]
fn undefined_start_never_dispatches_a_callback_to_fill_it() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    let visits = Rc::new(Cell::new(0));
    let calls = visits.clone();
    context.on_memory_read(CallbackId(1), move |owner, _| {
        calls.set(calls.get() + 1);
        owner.write_memory_area(0x1000, &A64_NOP, false)
    });
    assert!(context.disassemble_memory(0x1000, 5)?.is_empty());
    assert!(!context.is_memory_defined(&MemoryAccess::new(0x1000, 1)?)?);
    assert_eq!(visits.get(), 0);
    Ok(())
}

#[test]
fn defined_zero_and_missing_tail_fetch_sixteen_bytes_without_defining_them() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_byte(0x1000, 0, false)?;
    let visits = Rc::new(RefCell::new(Vec::new()));
    let calls = visits.clone();
    context.on_memory_read(CallbackId(1), move |_, memory| {
        calls.borrow_mut().push((memory.address(), memory.size()));
        Ok(())
    });
    let instructions = context.disassemble_memory(0x1000, 5)?;
    assert_eq!(instructions.len(), 1);
    assert_eq!(instructions[0].size(), 2);
    assert_eq!(instructions[0].opcode_buffer(), &[0; 16]);
    assert_eq!(
        *visits.borrow(),
        (0..16).map(|i| (0x1000 + i, 1)).collect::<Vec<_>>()
    );
    assert!(context.is_memory_defined(&MemoryAccess::new(0x1000, 1)?)?);
    assert!(!context.is_memory_defined(&MemoryAccess::new(0x1001, 1)?)?);
    Ok(())
}

#[test]
fn pc_fallback_labels_do_not_redirect_the_next_fetch_or_advance_pc() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    let pc = context.register("pc")?;
    context.write_register(&pc, &0x4000u32.into(), false)?;
    context.set_thumb(true);
    context.write_memory_area(0, &THUMB_NOP.repeat(3), false)?;
    let visits = Rc::new(Cell::new(0));
    let calls = visits.clone();
    context.on_register_read(CallbackId(1), move |_, _| {
        calls.set(calls.get() + 1);
        Ok(())
    });
    let instructions = context.disassemble_memory(0, 2)?;
    assert_eq!(
        instructions
            .iter()
            .map(|value| value.address())
            .collect::<Vec<_>>(),
        [0x4000, 2]
    );
    assert_eq!(instructions[0].next_address(), 0x4002);
    assert_eq!(context.read_register(&pc, false)?, 0x4000u32.into());
    assert_eq!(visits.get(), 1);
    Ok(())
}

#[test]
fn fetch_and_cursor_wrap_u64_without_truncating_arm32_addresses() -> Result<(), String> {
    for (architecture, opcode) in [
        (Architecture::Arm32, ARM_NOP),
        (Architecture::Aarch64, A64_NOP),
    ] {
        for start in [u64::MAX - 1, 0xffffffff, 0x100000000] {
            let mut context = configured(architecture);
            context.write_memory_area(start, &opcode.repeat(3), false)?;
            let visits = Rc::new(RefCell::new(Vec::new()));
            let calls = visits.clone();
            context.on_memory_read(CallbackId(1), move |_, memory| {
                calls.borrow_mut().push(memory.address());
                Ok(())
            });
            let instructions = context.disassemble_memory(start, 3)?;
            assert_eq!(
                instructions
                    .iter()
                    .map(|value| value.address())
                    .collect::<Vec<_>>(),
                (0u64..3)
                    .map(|i| start.wrapping_add(i * 4))
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                *visits.borrow(),
                (0u64..3)
                    .flat_map(|i| (0..16).map(move |j| start.wrapping_add(i * 4 + j)))
                    .collect::<Vec<_>>()
            );
        }
    }
    Ok(())
}

#[test]
fn count_continues_after_branches_and_result_copy_uses_false_thumb() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[0, 0xe0, 0, 0xbf, 0, 0xbd], false)?;
    let instructions = context.disassemble_memory(0x1000, 5)?;
    assert_eq!(instructions.len(), 3);
    assert!(instructions[0].is_control_flow());
    assert_eq!(instructions[1].disassembly(), "nop");
    assert!(instructions[2].is_control_flow());
    assert!(context.is_thumb());
    assert!(instructions.iter().all(|value| !value.is_thumb()));
    Ok(())
}

#[test]
fn memory_callback_mode_changes_precede_decoder_selection() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.write_memory_area(0x1000, &THUMB_NOP, false)?;
    context.on_memory_read(CallbackId(1), |owner, _| {
        owner.set_thumb(true);
        Ok(())
    });
    let instructions = context.disassemble_memory(0x1000, 1)?;
    assert_eq!(instructions[0].size(), 2);
    assert_eq!(instructions[0].disassembly(), "nop");
    assert!(context.is_thumb());
    Ok(())
}

#[test]
fn pc_callback_mode_changes_preserve_the_already_selected_decoder() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0, &THUMB_NOP, false)?;
    let pc = context.register("pc")?;
    context.on_register_read(CallbackId(1), move |owner, _| {
        owner.write_register(&pc, &0x5001u32.into(), false)?;
        owner.set_thumb(false);
        Ok(())
    });
    let instructions = context.disassemble_memory(0, 1)?;
    assert_eq!(instructions[0].address(), 0x5000);
    assert_eq!(instructions[0].size(), 2);
    assert_eq!(instructions[0].disassembly(), "nop");
    assert!(!context.is_thumb());
    Ok(())
}

#[test]
fn temporary_descriptor_address_edits_cannot_redirect_fetches() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, &A64_NOP, false)?;
    context.write_memory_area(0xa000, &[0xff; 16], false)?;
    context.on_memory_read_mut(CallbackId(1), |_, memory| {
        memory.set_address(0xa000);
        Ok(())
    });
    let instructions = context.disassemble_memory(0x1000, 1)?;
    assert_eq!(instructions[0].disassembly(), "nop");
    assert_eq!(&instructions[0].opcode_buffer()[..4], &A64_NOP);
    Ok(())
}

#[test]
fn mid_fetch_mutation_keeps_captured_prefix_and_changes_future_tail() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.write_memory_area(0x1000, &ARM_NOP, false)?;
    let reads = Cell::new(0);
    context.on_memory_read(CallbackId(1), move |owner, _| {
        reads.set(reads.get() + 1);
        if reads.get() == 3 {
            owner.write_byte(0x1000, 255, false)?;
            owner.write_byte(0x1008, 0x55, false)?;
        }
        Ok(())
    });
    let instructions = context.disassemble_memory(0x1000, 1)?;
    assert_eq!(instructions[0].disassembly(), "nop");
    assert_eq!(instructions[0].opcode_buffer()[0], 0);
    assert_eq!(instructions[0].opcode_buffer()[8], 0x55);
    assert_eq!(context.read_byte(0x1000, false)?, 255);
    Ok(())
}

#[test]
fn memory_error_retains_mutations_and_suppresses_memory_callbacks_on_retry() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, &A64_NOP, false)?;
    let pc = context.register("pc")?;
    let held_pc = pc.clone();
    let reads = Rc::new(Cell::new(0));
    let visits = reads.clone();
    context.on_memory_read(CallbackId(1), move |owner, _| {
        visits.set(visits.get() + 1);
        owner.write_register(&held_pc, &0x5001u32.into(), false)?;
        if visits.get() == 3 {
            return Err("fetch-stop".into());
        }
        Ok(())
    });
    assert_eq!(
        context.disassemble_memory(0x1000, 1).err().as_deref(),
        Some("fetch-stop")
    );
    assert_eq!(context.read_register(&pc, false)?, 0x5001u32.into());
    assert_eq!(
        context.disassemble_memory(0x1000, 1)?[0].disassembly(),
        "nop"
    );
    assert_eq!(reads.get(), 3);
    Ok(())
}

#[test]
fn later_fetch_error_discards_results_but_keeps_it_for_retry() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[0x0c, 0xbf, 0, 0x20, 1, 0x20], false)?;
    let reads = Rc::new(Cell::new(0));
    let visits = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        visits.set(visits.get() + 1);
        if visits.get() == 17 {
            return Err("later-fetch-stop".into());
        }
        Ok(())
    });
    assert_eq!(
        context.disassemble_memory(0x1000, 3).err().as_deref(),
        Some("later-fetch-stop")
    );
    assert_eq!(
        context.disassemble_memory(0x1000, 1).err().as_deref(),
        Some("Arm32Cpu::disassembly(): Nested IT instructions are not allowed.")
    );
    context.write_memory_area(0x1000, &[0, 0x20], false)?;
    for condition in [2, 12, 1] {
        assert_eq!(
            context.disassemble_memory(0x1000, 1)?[0].condition(),
            condition
        );
    }
    assert_eq!(reads.get(), 17);
    Ok(())
}

#[test]
fn scoped_memory_and_register_entries_have_independent_suppression() -> Result<(), String> {
    for route in [1, 2] {
        let mut context = configured(Architecture::Arm32);
        context.set_thumb(true);
        context.write_memory_area(0, &THUMB_NOP, false)?;
        context.write_byte(0xb000, 0x5a, false)?;
        let pc = context.register("pc")?;
        context.write_register(&pc, &0x4000u32.into(), false)?;
        context.set_thumb(true);
        let result = Rc::new(RefCell::new(None));
        let memory_calls = Rc::new(Cell::new(0));
        let register_calls = Rc::new(Cell::new(0));
        let held_result = result.clone();
        let calls = memory_calls.clone();
        context.on_memory_read(CallbackId(1), move |owner, memory| {
            calls.set(calls.get() + 1);
            if route == 1 && memory.address() == 0xb000 {
                *held_result.borrow_mut() = Some(owner.disassemble_memory(0, 1));
            }
            Ok(())
        });
        let held_result = result.clone();
        let calls = register_calls.clone();
        let reg = context.register("r0")?;
        let held_reg = reg.clone();
        context.on_register_read(CallbackId(2), move |owner, value| {
            calls.set(calls.get() + 1);
            if route == 2 && value.get_id() == held_reg.get_id() {
                *held_result.borrow_mut() = Some(owner.disassemble_memory(0, 1));
            }
            Ok(())
        });
        if route == 1 {
            context.read_byte(0xb000, true)?;
        } else {
            context.read_register(&reg, true)?;
        }
        let instructions = result
            .borrow_mut()
            .take()
            .ok_or("Missing scoped result")??;
        assert_eq!(instructions[0].address(), 0x4000);
        assert_eq!(instructions[0].disassembly(), "nop");
        assert_eq!(memory_calls.get(), if route == 1 { 1 } else { 16 });
        assert_eq!(register_calls.get(), 1);
    }
    Ok(())
}

#[test]
fn always_condition_inversion_stays_al_in_native_it_else_slots() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[0xff, 0xbf, 0, 0xbf, 0, 0xbf], false)?;
    let instructions = context.disassemble_memory(0x1000, 3)?;
    assert_eq!(instructions[0].disassembly(), "iteee al");
    assert!(
        instructions
            .iter()
            .all(|instruction| instruction.condition() == 1)
    );
    assert_eq!(
        context.disassemble_memory(0x1000, 1).err().as_deref(),
        Some("Arm32Cpu::disassembly(): Nested IT instructions are not allowed.")
    );
    Ok(())
}

#[test]
fn clearing_the_start_inside_its_callback_does_not_repeat_the_precheck() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.write_memory_area(0x1000, &ARM_NOP, false)?;
    let reads = Rc::new(Cell::new(0));
    let visits = reads.clone();
    context.on_memory_read(CallbackId(1), move |owner, _| {
        visits.set(visits.get() + 1);
        if visits.get() == 1 {
            owner.clear_memory(&MemoryAccess::new(0x1000, 16)?)?;
        }
        Ok(())
    });
    let instructions = context.disassemble_memory(0x1000, 5)?;
    assert_eq!(instructions.len(), 1);
    assert_eq!(instructions[0].opcode_buffer(), &[0; 16]);
    assert!(!context.is_memory_defined(&MemoryAccess::new(0x1000, 1)?)?);
    assert_eq!(reads.get(), 16);
    Ok(())
}
