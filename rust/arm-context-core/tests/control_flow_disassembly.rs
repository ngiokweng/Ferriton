//! Memory-to-control-flow decoding contracts without bindings or native observers.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARM_NOP: &[u8] = &[0, 0xf0, 0x20, 0xe3];
const ARM_RET: &[u8] = &[0x1e, 0xff, 0x2f, 0xe1];
const A64_NOP: &[u8] = &[0x1f, 0x20, 3, 0xd5];
const A64_RET: &[u8] = &[0xc0, 3, 0x5f, 0xd6];
const THUMB_NOP: &[u8] = &[0, 0xbf];
const THUMB_RET: &[u8] = &[0, 0xbd];
const THUMB_MOV: &[u8] = &[0, 0x20];

fn configured(architecture: Architecture) -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(architecture);
    context
}

fn addresses(block: &BasicBlock) -> Vec<u64> {
    block
        .instructions()
        .iter()
        .map(Instruction::address)
        .collect()
}

fn probe(context: &mut ArmContext, code: &[u8]) -> Result<Instruction, String> {
    let mut instruction = Instruction::at(0xc000, code)?;
    context.disassemble(&mut instruction)?;
    Ok(instruction)
}

#[test]
fn architecture_and_undefined_start_guards_precede_callbacks() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.on_memory_read(CallbackId(1), |_, _| Err("unexpected fetch".into()));
    context.on_register_read(CallbackId(2), |_, _| Err("unexpected PC read".into()));
    for start in [0, 0x1000, u64::MAX] {
        assert_eq!(
            context
                .disassemble_until_control_flow(start)
                .err()
                .as_deref(),
            Some("Context::checkArchitecture(): You must define an architecture.")
        );
    }
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        context.set_architecture(architecture);
        for start in [0, 0x1000, u64::MAX] {
            let block = context.disassemble_until_control_flow(start)?;
            assert_eq!(block.size(), 0);
            assert_eq!(block.to_string(), "");
            assert_eq!(
                block.first_address().err().as_deref(),
                Some("BasicBlock::getFirstAddress(): No instruction in the block.")
            );
            assert_eq!(
                block.last_address().err().as_deref(),
                Some("BasicBlock::getLastAddress(): No instruction in the block.")
            );
        }
    }
    Ok(())
}

#[test]
fn returns_calls_and_branches_stop_before_a_defined_invalid_suffix() -> Result<(), String> {
    for (architecture, thumb, code, control_only) in [
        (Architecture::Aarch64, false, A64_RET, true),
        (Architecture::Arm32, true, THUMB_RET, true),
        (Architecture::Arm32, false, ARM_RET, false),
        (Architecture::Aarch64, false, &[0, 0, 0, 0x14], false),
        (Architecture::Arm32, false, &[0, 0, 0, 0xea], false),
        (Architecture::Arm32, true, &[0, 0xe0], false),
        (Architecture::Aarch64, false, &[0, 0, 0, 0x94], false),
        (Architecture::Arm32, false, &[0, 0, 0, 0xeb], false),
        (Architecture::Arm32, true, &[0, 0xf0, 0, 0xf8], false),
        (Architecture::Aarch64, false, &[0, 0, 0, 0x54], false),
        (Architecture::Arm32, false, &[0, 0, 0, 0x1a], false),
        (Architecture::Arm32, true, &[0, 0xd1], false),
    ] {
        let mut context = configured(architecture);
        context.set_thumb(thumb);
        let mut program = code.to_vec();
        program.extend_from_slice(&[0xff; 4]);
        context.write_memory_area(0x1000, &program, false)?;
        let block = context.disassemble_until_control_flow(0x1000)?;
        assert_eq!(block.size(), 1);
        let terminal = &block.instructions()[0];
        assert_eq!(terminal.size() as usize, code.len());
        assert!(terminal.is_control_flow());
        if control_only {
            assert!(!terminal.is_branch());
        }
        assert!(!terminal.is_thumb());
        assert_eq!(context.is_thumb(), thumb);
        assert_eq!(block.first_address()?, 0x1000);
        assert_eq!(block.last_address()?, 0x1000);
    }
    Ok(())
}

#[test]
fn terminal_fetch_reads_all_sixteen_bytes_and_never_starts_another_instruction()
-> Result<(), String> {
    for (architecture, thumb, terminal) in [
        (Architecture::Aarch64, false, A64_RET),
        (Architecture::Arm32, true, THUMB_RET),
    ] {
        let mut context = configured(architecture);
        context.set_thumb(thumb);
        let mut buffer = [0xa5; 16];
        buffer[..terminal.len()].copy_from_slice(terminal);
        context.write_memory_area(0x1000, &buffer, false)?;
        let seen = Rc::new(RefCell::new(Vec::new()));
        let visits = seen.clone();
        context.on_memory_read(CallbackId(1), move |_, memory| {
            visits.borrow_mut().push((memory.address(), memory.size()));
            Ok(())
        });
        let block = context.disassemble_until_control_flow(0x1000)?;
        assert_eq!(block.size(), 1);
        assert_eq!(block.instructions()[0].opcode_buffer(), &buffer);
        assert_eq!(
            *seen.borrow(),
            (0..16)
                .map(|offset| (0x1000 + offset, 1))
                .collect::<Vec<_>>()
        );
    }
    Ok(())
}

#[test]
fn zero_pc_labels_do_not_rebase_following_instructions_or_fetches() -> Result<(), String> {
    for (architecture, nop, ret) in [
        (Architecture::Arm32, ARM_NOP, ARM_RET),
        (Architecture::Aarch64, A64_NOP, A64_RET),
    ] {
        let mut context = configured(architecture);
        let pc = context.register("pc")?;
        context.write_register(&pc, &0x4000u32.into(), false)?;
        let mut program = nop.to_vec();
        program.extend_from_slice(ret);
        program.extend_from_slice(&[0xff; 4]);
        context.write_memory_area(0, &program, false)?;
        context.on_memory_read(CallbackId(1), |_, memory| {
            assert!(memory.address() < 20);
            Ok(())
        });
        let reads = Rc::new(Cell::new(0));
        let calls = reads.clone();
        context.on_register_read(CallbackId(2), move |_, _| {
            calls.set(calls.get() + 1);
            Ok(())
        });
        let block = context.disassemble_until_control_flow(0)?;
        assert_eq!(addresses(&block), [0x4000, 4]);
        assert_eq!(block.instructions()[0].next_address(), 0x4004);
        assert_eq!(block.last_address()?, 4);
        assert_eq!(context.read_register(&pc, false)?, 0x4000u32.into());
        assert_eq!(reads.get(), 1);
    }
    Ok(())
}

#[test]
fn wrapping_fetches_and_arm32_high_addresses_preserve_the_original_cursor() -> Result<(), String> {
    for (architecture, thumb, nop, ret) in [
        (Architecture::Arm32, true, THUMB_NOP, THUMB_RET),
        (Architecture::Arm32, false, ARM_NOP, ARM_RET),
        (Architecture::Aarch64, false, A64_NOP, A64_RET),
    ] {
        for start in [u64::MAX - 1, 0xffffffff, 0x100000000] {
            let mut context = configured(architecture);
            let pc = context.register("pc")?;
            context.write_register(&pc, &0x4000u32.into(), false)?;
            context.set_thumb(thumb);
            let mut program = nop.to_vec();
            program.extend_from_slice(ret);
            program.extend_from_slice(&[0xff; 4]);
            context.write_memory_area(start, &program, false)?;
            let seen = Rc::new(RefCell::new(Vec::new()));
            let calls = seen.clone();
            context.on_memory_read(CallbackId(1), move |_, memory| {
                calls.borrow_mut().push(memory.address());
                Ok(())
            });
            let second_cursor = start.wrapping_add(nop.len() as u64);
            let block = context.disassemble_until_control_flow(start)?;
            assert_eq!(
                addresses(&block),
                [
                    start,
                    if second_cursor == 0 {
                        0x4000
                    } else {
                        second_cursor
                    }
                ]
            );
            assert_eq!(
                *seen.borrow(),
                [start, second_cursor]
                    .into_iter()
                    .flat_map(|base| (0..16).map(move |offset| base.wrapping_add(offset)))
                    .collect::<Vec<_>>()
            );
            assert!(block.instructions().iter().all(|value| !value.is_thumb()));
        }
    }
    Ok(())
}

#[test]
fn sparse_partial_buffers_stop_at_the_gap_without_defining_missing_bytes() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_byte(0x1000, 0, false)?;
    context.write_memory_area(0x1004, THUMB_RET, false)?;
    let seen = Rc::new(Cell::new(0));
    let calls = seen.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        calls.set(calls.get() + 1);
        Ok(())
    });
    let block = context.disassemble_until_control_flow(0x1000)?;
    assert_eq!(block.size(), 1);
    assert_eq!(block.instructions()[0].size(), 2);
    assert!(!block.instructions()[0].is_control_flow());
    assert_eq!(block.instructions()[0].opcode_buffer()[5], 0xbd);
    assert_eq!(seen.get(), 16);
    assert!(context.is_memory_defined(&MemoryAccess::new(0x1000, 1)?)?);
    for address in [0x1001, 0x1002, 0x1003, 0x1006, 0x100f] {
        assert!(!context.is_memory_defined(&MemoryAccess::new(address, 1)?)?);
    }
    Ok(())
}

#[test]
fn temporary_descriptor_edits_cannot_redirect_the_terminal_opcode_fetch() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, A64_RET, false)?;
    context.write_memory_area(0xa000, &[0xff; 16], false)?;
    let seen = Rc::new(RefCell::new(Vec::new()));
    let calls = seen.clone();
    context.on_memory_read_mut(CallbackId(1), move |_, memory| {
        calls.borrow_mut().push(memory.address());
        memory.set_address(0xa000);
        Ok(())
    });
    let block = context.disassemble_until_control_flow(0x1000)?;
    assert_eq!(block.size(), 1);
    assert_eq!(block.instructions()[0].disassembly(), "ret");
    assert_eq!(&block.instructions()[0].opcode_buffer()[..4], A64_RET);
    assert_eq!(*seen.borrow(), (0x1000..0x1010).collect::<Vec<_>>());
    Ok(())
}

#[test]
fn mid_fetch_patches_preserve_captured_prefix_and_change_future_terminal_bytes()
-> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    let mut program = A64_NOP.to_vec();
    program.extend_from_slice(A64_RET);
    context.write_memory_area(0x1000, &program, false)?;
    let reads = Cell::new(0);
    context.on_memory_read(CallbackId(1), move |owner, _| {
        reads.set(reads.get() + 1);
        if reads.get() == 3 {
            owner.write_byte(0x1000, 0xff, false)?;
            owner.write_byte(0x100c, 0x55, false)?;
        }
        Ok(())
    });
    let block = context.disassemble_until_control_flow(0x1000)?;
    assert_eq!(block.size(), 2);
    assert_eq!(block.instructions()[0].disassembly(), "nop");
    assert_eq!(block.instructions()[0].opcode_buffer()[0], A64_NOP[0]);
    assert_eq!(block.instructions()[0].opcode_buffer()[12], 0x55);
    assert_eq!(block.instructions()[1].opcode_buffer()[8], 0x55);
    assert_eq!(context.read_byte(0x1000, false)?, 0xff);
    assert!(block.instructions()[1].is_control_flow());
    Ok(())
}

#[test]
fn clearing_the_current_start_does_not_repeat_the_guard_or_return_the_old_terminal()
-> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, THUMB_RET, false)?;
    let reads = Rc::new(Cell::new(0));
    let calls = reads.clone();
    context.on_memory_read(CallbackId(1), move |owner, _| {
        calls.set(calls.get() + 1);
        if calls.get() == 1 {
            owner.clear_memory(&MemoryAccess::new(0x1000, 16)?)?;
        }
        Ok(())
    });
    let block = context.disassemble_until_control_flow(0x1000)?;
    assert_eq!(block.size(), 1);
    assert_eq!(block.instructions()[0].opcode_buffer(), &[0; 16]);
    assert!(!block.instructions()[0].is_control_flow());
    assert_eq!(reads.get(), 16);
    assert!(!context.is_memory_defined(&MemoryAccess::new(0x1000, 1)?)?);
    assert_eq!(context.disassemble_until_control_flow(0x1000)?.size(), 0);
    assert_eq!(reads.get(), 16);
    Ok(())
}

#[test]
fn fetch_mode_changes_precede_selection_but_pc_changes_leave_the_first_decoder_selected()
-> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.write_memory_area(0x1000, THUMB_RET, false)?;
    context.on_memory_read(CallbackId(1), |owner, _| {
        owner.set_thumb(true);
        Ok(())
    });
    let block = context.disassemble_until_control_flow(0x1000)?;
    assert_eq!(block.size(), 1);
    assert_eq!(block.instructions()[0].size(), 2);
    assert!(!block.instructions()[0].is_branch());
    assert!(context.is_thumb());
    assert!(!block.instructions()[0].is_thumb());

    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    let mut program = THUMB_NOP.to_vec();
    program.extend_from_slice(ARM_RET);
    context.write_memory_area(0, &program, false)?;
    let pc = context.register("pc")?;
    context.on_register_read(CallbackId(1), move |owner, _| {
        owner.write_register(&pc, &0x5001u32.into(), false)?;
        owner.set_thumb(false);
        Ok(())
    });
    let block = context.disassemble_until_control_flow(0)?;
    assert_eq!(addresses(&block), [0x5000, 2]);
    assert_eq!(block.instructions()[0].size(), 2);
    assert_eq!(block.instructions()[0].disassembly(), "nop");
    assert_eq!(block.instructions()[1].size(), 4);
    assert!(block.instructions()[1].is_control_flow());
    assert!(!context.is_thumb());
    Ok(())
}

#[test]
fn early_fetch_error_keeps_mutations_and_only_memory_suppression_sticks() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    let mut program = A64_NOP.to_vec();
    program.extend_from_slice(A64_RET);
    context.write_memory_area(0, &program, false)?;
    let pc = context.register("pc")?;
    let held_pc = pc.clone();
    let reads = Rc::new(Cell::new(0));
    let calls = reads.clone();
    context.on_memory_read(CallbackId(1), move |owner, _| {
        calls.set(calls.get() + 1);
        if calls.get() == 3 {
            owner.write_register(&held_pc, &0x5001u32.into(), false)?;
            owner.write_byte(0x9000, 0x5a, false)?;
            return Err("fetch-stop".into());
        }
        Ok(())
    });
    let registers = Rc::new(Cell::new(0));
    let calls = registers.clone();
    context.on_register_read(CallbackId(2), move |_, _| {
        calls.set(calls.get() + 1);
        Ok(())
    });
    assert_eq!(
        context.disassemble_until_control_flow(0).err().as_deref(),
        Some("fetch-stop")
    );
    assert_eq!(context.read_register(&pc, false)?, 0x5001u32.into());
    assert_eq!(context.read_byte(0x9000, false)?, 0x5a);
    let block = context.disassemble_until_control_flow(0)?;
    assert_eq!(addresses(&block), [0x5001, 4]);
    assert!(block.instructions()[1].is_control_flow());
    assert_eq!(reads.get(), 3);
    assert_eq!(registers.get(), 1);
    Ok(())
}

#[test]
fn later_fetch_error_retains_it_and_a_retry_reaches_the_native_nested_it_error()
-> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[0x0c, 0xbf, 0, 0xbd, 0xff, 0xff], false)?;
    let reads = Rc::new(Cell::new(0));
    let calls = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        calls.set(calls.get() + 1);
        if calls.get() == 17 {
            return Err("later-fetch-stop".into());
        }
        Ok(())
    });
    assert_eq!(
        context
            .disassemble_until_control_flow(0x1000)
            .err()
            .as_deref(),
        Some("later-fetch-stop")
    );
    assert_eq!(
        context
            .disassemble_until_control_flow(0x1000)
            .err()
            .as_deref(),
        Some("Arm32Cpu::disassembly(): Nested IT instructions are not allowed.")
    );
    for (condition, flags) in [(2, false), (12, false), (1, true)] {
        let value = probe(&mut context, THUMB_MOV)?;
        assert_eq!(value.condition(), condition);
        assert_eq!(value.is_update_flag(), flags);
    }
    let block = context.disassemble_until_control_flow(0x1002)?;
    assert_eq!(block.size(), 1);
    assert!(block.instructions()[0].is_control_flow());
    assert_eq!(reads.get(), 17);
    Ok(())
}

#[test]
fn pc_error_is_sticky_on_direct_and_memory_scoped_retries() -> Result<(), String> {
    for scoped in [false, true] {
        let mut context = configured(Architecture::Aarch64);
        context.write_memory_area(0, A64_RET, false)?;
        let pc = context.register("pc")?;
        let registers = Rc::new(Cell::new(0));
        let calls = registers.clone();
        context.on_register_read(CallbackId(1), move |owner, _| {
            calls.set(calls.get() + 1);
            owner.write_register(&pc, &0x6000u32.into(), false)?;
            Err("pc-stop".into())
        });
        let results = Rc::new(RefCell::new(Vec::new()));
        let memory_entries = Rc::new(Cell::new(0));
        if scoped {
            let held_results = results.clone();
            let calls = memory_entries.clone();
            context.on_memory_read(CallbackId(2), move |owner, memory| {
                assert_eq!(memory.address(), 0xb000);
                calls.set(calls.get() + 1);
                held_results.borrow_mut().push(
                    owner
                        .disassemble_until_control_flow(0)
                        .map(|block| addresses(&block)),
                );
                Ok(())
            });
        }
        for _ in 0..2 {
            if scoped {
                context.read_byte(0xb000, true)?;
            } else {
                results.borrow_mut().push(
                    context
                        .disassemble_until_control_flow(0)
                        .map(|block| addresses(&block)),
                );
            }
        }
        assert_eq!(
            results.borrow()[0].as_ref().err().map(String::as_str),
            Some("pc-stop")
        );
        assert_eq!(
            results.borrow()[1].as_ref().map_err(Clone::clone)?,
            &[0x6000]
        );
        assert_eq!(registers.get(), 1);
        assert_eq!(memory_entries.get(), if scoped { 2 } else { 0 });
    }
    Ok(())
}

#[test]
fn memory_and_register_scoped_entries_keep_independent_suppression() -> Result<(), String> {
    for route in [1, 2] {
        let mut context = configured(Architecture::Arm32);
        context.set_thumb(true);
        context.write_memory_area(0, THUMB_RET, false)?;
        let pc = context.register("pc")?;
        context.write_register(&pc, &0x4000u32.into(), false)?;
        context.set_thumb(true);
        let result = Rc::new(RefCell::new(None));
        let memories = Rc::new(Cell::new(0));
        let registers = Rc::new(Cell::new(0));
        let held = result.clone();
        let calls = memories.clone();
        context.on_memory_read(CallbackId(1), move |owner, memory| {
            calls.set(calls.get() + 1);
            if route == 1 && memory.address() == 0xb000 {
                *held.borrow_mut() = Some(owner.disassemble_until_control_flow(0));
            }
            Ok(())
        });
        let held = result.clone();
        let calls = registers.clone();
        let reg = context.register("r0")?;
        let held_reg = reg.clone();
        context.on_register_read(CallbackId(2), move |owner, value| {
            calls.set(calls.get() + 1);
            if route == 2 && value.get_id() == held_reg.get_id() {
                *held.borrow_mut() = Some(owner.disassemble_until_control_flow(0));
            }
            Ok(())
        });
        if route == 1 {
            context.read_byte(0xb000, true)?;
        } else {
            context.read_register(&reg, true)?;
        }
        let block = result
            .borrow_mut()
            .take()
            .ok_or("Missing scoped result")??;
        assert_eq!(addresses(&block), [0x4000]);
        assert!(block.instructions()[0].is_control_flow());
        assert!(!block.instructions()[0].is_branch());
        assert!(!block.instructions()[0].is_thumb());
        assert_eq!(memories.get(), if route == 1 { 1 } else { 16 });
        assert_eq!(registers.get(), 1);
    }
    Ok(())
}

#[test]
fn nested_stop_decoding_consumes_the_same_actual_cpu_it_state() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    probe(&mut context, &[0x0c, 0xbf])?;
    let mut program = THUMB_MOV.to_vec();
    program.extend_from_slice(THUMB_RET);
    context.write_memory_area(0, &program, false)?;
    context.write_memory_area(0xa000, THUMB_RET, false)?;
    let pc = context.register("pc")?;
    context.write_register(&pc, &0x4000u32.into(), false)?;
    context.set_thumb(true);
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    context.on_register_read(CallbackId(1), move |owner, _| {
        seen.set(seen.get() + 1);
        let nested = owner.disassemble_until_control_flow(0xa000)?;
        assert_eq!(nested.size(), 1);
        assert_eq!(nested.instructions()[0].condition(), 2);
        assert!(nested.instructions()[0].is_control_flow());
        Ok(())
    });
    let outer = context.disassemble_until_control_flow(0)?;
    assert_eq!(addresses(&outer), [0x4000, 2]);
    assert_eq!(outer.instructions()[0].condition(), 12);
    assert!(!outer.instructions()[0].is_update_flag());
    assert_eq!(outer.instructions()[1].condition(), 1);
    assert!(outer.instructions()[1].is_control_flow());
    assert!(probe(&mut context, THUMB_MOV)?.is_update_flag());
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn successful_control_flow_stop_retains_pending_it_for_the_next_call() -> Result<(), String> {
    for terminal in [THUMB_RET, &[0, 0xe0]] {
        let mut context = configured(Architecture::Arm32);
        context.set_thumb(true);
        let mut program = vec![0x0c, 0xbf];
        program.extend_from_slice(terminal);
        program.extend_from_slice(THUMB_MOV);
        context.write_memory_area(0x1000, &program, false)?;
        let first = context.disassemble_until_control_flow(0x1000)?;
        assert_eq!(first.size(), 2);
        assert_eq!(first.instructions()[1].condition(), 2);
        assert!(first.instructions()[1].is_control_flow());
        let next = context.disassemble_until_control_flow(0x1004)?;
        assert_eq!(next.size(), 1);
        assert_eq!(next.instructions()[0].condition(), 12);
        assert!(!next.instructions()[0].is_update_flag());
        let after = probe(&mut context, THUMB_MOV)?;
        assert_eq!(after.condition(), 1);
        assert!(after.is_update_flag());
    }
    Ok(())
}

#[test]
fn nested_it_decode_error_keeps_the_earlier_sequence_for_follow_up_probes() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[0x0c, 0xbf, 8, 0xbf, 0, 0xbd], false)?;
    assert_eq!(
        context
            .disassemble_until_control_flow(0x1000)
            .err()
            .as_deref(),
        Some("Arm32Cpu::disassembly(): Nested IT instructions are not allowed.")
    );
    for (condition, flags) in [(2, false), (12, false), (1, true)] {
        let value = probe(&mut context, THUMB_MOV)?;
        assert_eq!(value.condition(), condition);
        assert_eq!(value.is_update_flag(), flags);
    }
    let terminal = context.disassemble_until_control_flow(0x1004)?;
    assert_eq!(terminal.size(), 1);
    assert!(terminal.instructions()[0].is_control_flow());
    Ok(())
}

#[test]
fn late_operand_error_returns_no_block_and_never_fetches_the_following_return() -> Result<(), String>
{
    let mut context = configured(Architecture::Arm32);
    let mut program = ARM_NOP.to_vec();
    program.extend_from_slice(&[0xba, 0x0f, 7, 0xee]);
    program.extend_from_slice(ARM_RET);
    context.write_memory_area(0x1000, &program, false)?;
    let reads = Rc::new(RefCell::new(Vec::new()));
    let calls = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, memory| {
        calls.borrow_mut().push(memory.address());
        Ok(())
    });
    for attempt in 1..=2 {
        assert_eq!(
            context
                .disassemble_until_control_flow(0x1000)
                .err()
                .as_deref(),
            Some("Arm32Cpu::disassembly(): Invalid operand.")
        );
        assert_eq!(reads.borrow().len(), 32 * attempt);
    }
    assert_eq!(
        reads.borrow()[..32],
        [0x1000u64, 0x1004]
            .into_iter()
            .flat_map(|base| (0..16).map(move |offset| base + offset))
            .collect::<Vec<_>>()
    );
    assert_eq!(probe(&mut context, ARM_NOP)?.disassembly(), "nop");
    let terminal = context.disassemble_until_control_flow(0x1008)?;
    assert_eq!(terminal.size(), 1);
    assert!(terminal.instructions()[0].is_control_flow());
    Ok(())
}
