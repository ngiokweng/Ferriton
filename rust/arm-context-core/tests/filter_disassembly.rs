//! Binding-free contracts for mutable-filter decoding and retained callback/CPU state.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackContext, CallbackId};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARM_NOP: &[u8] = &[0, 0xf0, 0x20, 0xe3];
const ARM_BRANCH: &[u8] = &[0, 0, 0, 0xea];
const ARM_RET: &[u8] = &[0x1e, 0xff, 0x2f, 0xe1];
const A64_NOP: &[u8] = &[0x1f, 0x20, 3, 0xd5];
const A64_BRANCH: &[u8] = &[0, 0, 0, 0x14];
const A64_RET: &[u8] = &[0xc0, 3, 0x5f, 0xd6];
const THUMB_NOP: &[u8] = &[0, 0xbf];
const THUMB_RET: &[u8] = &[0, 0xbd];
const THUMB_MOV: &[u8] = &[0, 0x20];

type FilterFn = fn(&mut CallbackContext<'_>, &mut Vec<Instruction>) -> Result<bool, String>;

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
    let mut value = Instruction::at(0xc000, code)?;
    context.disassemble(&mut value)?;
    Ok(value)
}

#[test]
fn architecture_null_and_undefined_start_have_distinct_precedence() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.on_memory_read(CallbackId(1), |_, _| Err("unexpected fetch".into()));
    context.on_register_read(CallbackId(2), |_, _| Err("unexpected PC read".into()));
    let mut filter: FilterFn = |_, _| Err("unexpected filter".into());
    for start in [0, 0x1000, u64::MAX] {
        assert_eq!(
            context
                .disassemble_with_filter::<FilterFn>(start, None)
                .err()
                .as_deref(),
            Some("Context::checkArchitecture(): You must define an architecture.")
        );
        assert_eq!(
            context
                .disassemble_with_filter(start, Some(&mut filter))
                .err()
                .as_deref(),
            Some("Context::checkArchitecture(): You must define an architecture.")
        );
    }
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        context.set_architecture(architecture);
        for start in [0, 0x1000, u64::MAX] {
            assert_eq!(
                context
                    .disassemble_with_filter::<FilterFn>(start, None)
                    .err()
                    .as_deref(),
                Some("Architecture::disassembly(): Incorrect filterCallback.")
            );
            let empty = context.disassemble_with_filter(start, Some(&mut filter))?;
            assert_eq!(empty.size(), 0);
            assert_eq!(empty.to_string(), "");
            assert_eq!(
                empty.first_address().err().as_deref(),
                Some("BasicBlock::getFirstAddress(): No instruction in the block.")
            );
        }
    }
    Ok(())
}

#[test]
fn true_stops_after_full_fetch_and_both_copy_stages_clear_thumb() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    let mut buffer = [0xa5; 16];
    buffer[..2].copy_from_slice(THUMB_RET);
    context.write_memory_area(0x1000, &buffer, false)?;
    let reads = Rc::new(RefCell::new(Vec::new()));
    let seen = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, memory| {
        seen.borrow_mut().push(memory.address());
        Ok(())
    });
    let mut calls = 0;
    let mut filter = |owner: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        calls += 1;
        assert_eq!(reads.borrow().len(), 16);
        assert!(owner.is_thumb());
        assert_eq!(values.len(), 1);
        assert!(!values[0].is_thumb());
        assert!(values[0].is_control_flow());
        values[0].set_thumb(true);
        assert!(values[0].is_thumb());
        Ok(true)
    };
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(calls, 1);
    assert_eq!(block.size(), 1);
    assert!(!block.instructions()[0].is_thumb());
    assert_eq!(block.instructions()[0].opcode_buffer(), &buffer);
    assert_eq!(*reads.borrow(), (0x1000..0x1010).collect::<Vec<_>>());
    assert!(context.is_thumb());
    Ok(())
}

#[test]
fn false_continues_through_branches_and_returns_until_undefined_memory() -> Result<(), String> {
    for (architecture, thumb, branch, ret, nop) in [
        (Architecture::Arm32, false, ARM_BRANCH, ARM_RET, ARM_NOP),
        (
            Architecture::Arm32,
            true,
            &[0, 0xe0][..],
            THUMB_RET,
            THUMB_NOP,
        ),
        (Architecture::Aarch64, false, A64_BRANCH, A64_RET, A64_NOP),
    ] {
        let mut context = configured(architecture);
        context.set_thumb(thumb);
        let program = [branch, ret, nop].concat();
        context.write_memory_area(0x1000, &program, false)?;
        let mut calls = 0;
        let mut filter = |_: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
            calls += 1;
            assert_eq!(values.len(), calls);
            Ok(false)
        };
        let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
        assert_eq!(calls, 3);
        assert_eq!(block.size(), 3);
        assert!(block.instructions()[0].is_control_flow());
        assert!(block.instructions()[1].is_control_flow());
        assert!(!block.instructions()[2].is_control_flow());
        assert_eq!(
            addresses(&block),
            [
                0x1000,
                0x1000 + branch.len() as u64,
                0x1000 + (branch.len() + ret.len()) as u64
            ]
        );
    }
    Ok(())
}

#[test]
fn clearing_then_continuing_uses_the_advanced_cursor_and_can_return_empty() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, &A64_NOP.repeat(3), false)?;
    let mut seen = Vec::new();
    let mut filter = |_: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        assert_eq!(values.len(), 1);
        seen.push(values[0].address());
        values.clear();
        Ok(seen.len() == 2)
    };
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(seen, [0x1000, 0x1004]);
    assert_eq!(block.size(), 0);
    assert_eq!(block.to_string(), "");
    assert_eq!(
        block.last_address().err().as_deref(),
        Some("BasicBlock::getLastAddress(): No instruction in the block.")
    );
    Ok(())
}

#[test]
fn insert_erase_and_reverse_preserve_live_edits_without_rebasing() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, &A64_NOP.repeat(3), false)?;
    let mut calls = 0;
    let mut filter = |_: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        calls += 1;
        match calls {
            1 => values.insert(0, Instruction::at(0x7777, A64_RET)?),
            2 => {
                assert_eq!(
                    values.iter().map(Instruction::address).collect::<Vec<_>>(),
                    [0x7777, 0x1000, 0x1004]
                );
                values.remove(1);
                values.reverse();
            }
            _ => assert_eq!(
                values.iter().map(Instruction::address).collect::<Vec<_>>(),
                [0x1004, 0x7777, 0x1008]
            ),
        }
        Ok(calls == 3)
    };
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(addresses(&block), [0x1004, 0x7777, 0x1008]);
    assert_eq!(block.first_address()?, 0x1004);
    assert_eq!(block.last_address()?, 0x1008);
    assert_eq!(calls, 3);
    Ok(())
}

#[test]
fn zero_and_max_sizes_and_edited_pc_labels_do_not_change_the_memory_cursor() -> Result<(), String> {
    for size in [0, u32::MAX] {
        let mut context = configured(Architecture::Aarch64);
        let pc = context.register("pc")?;
        context.write_register(&pc, &0x4000u32.into(), false)?;
        context.write_memory_area(0, &A64_NOP.repeat(3), false)?;
        let mut seen = Vec::new();
        let mut filter = |_: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
            let value = values.last_mut().ok_or("Missing decoded instruction")?;
            seen.push(value.address());
            value.set_address(0x9000 + seen.len() as u64);
            value.set_size(size);
            Ok(seen.len() == 3)
        };
        let block = context.disassemble_with_filter(0, Some(&mut filter))?;
        assert_eq!(seen, [0x4000, 4, 8]);
        assert_eq!(addresses(&block), [0x9001, 0x9002, 0x9003]);
        assert!(
            block
                .instructions()
                .iter()
                .all(|value| value.size() == size)
        );
        assert_eq!(context.read_register(&pc, false)?, 0x4000u32.into());
    }
    Ok(())
}

#[test]
fn wrapping_and_high_arm32_addresses_keep_full_width_fetches() -> Result<(), String> {
    for (architecture, thumb, nop) in [
        (Architecture::Arm32, false, ARM_NOP),
        (Architecture::Arm32, true, THUMB_NOP),
        (Architecture::Aarch64, false, A64_NOP),
    ] {
        for start in [u64::MAX - 1, 0xffffffff, 0x100000000] {
            let mut context = configured(architecture);
            let pc = context.register("pc")?;
            context.write_register(&pc, &0x4000u32.into(), false)?;
            context.set_thumb(thumb);
            context.write_memory_area(start, &nop.repeat(2), false)?;
            let reads = Rc::new(RefCell::new(Vec::new()));
            let seen = reads.clone();
            context.on_memory_read(CallbackId(1), move |_, memory| {
                seen.borrow_mut().push(memory.address());
                Ok(())
            });
            let mut filter: FilterFn = |_, values| Ok(values.len() == 2);
            let block = context.disassemble_with_filter(start, Some(&mut filter))?;
            let next = start.wrapping_add(nop.len() as u64);
            assert_eq!(
                addresses(&block),
                [start, if next == 0 { 0x4000 } else { next }]
            );
            assert_eq!(
                *reads.borrow(),
                [start, next]
                    .into_iter()
                    .flat_map(|base| (0..16).map(move |offset| base.wrapping_add(offset)))
                    .collect::<Vec<_>>()
            );
        }
    }
    Ok(())
}

#[test]
fn filter_memory_writes_and_clears_control_the_next_defined_start() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, A64_NOP, false)?;
    let mut calls = 0;
    let mut filter = |owner: &mut CallbackContext<'_>, _: &mut Vec<Instruction>| {
        calls += 1;
        if calls == 1 {
            owner.write_memory_area(0x1004, A64_RET, false)?;
        } else {
            owner.clear_memory(&MemoryAccess::new(0x1008, 1)?)?;
        }
        Ok(false)
    };
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(addresses(&block), [0x1000, 0x1004]);
    assert!(block.instructions()[1].is_control_flow());
    assert_eq!(calls, 2);

    context.write_memory_area(0x1000, &A64_NOP.repeat(2), false)?;
    let mut filter = |owner: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        owner.clear_memory(&MemoryAccess::new(0x1004, 4)?)?;
        assert_eq!(values.len(), 1);
        Ok(false)
    };
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut filter))?
            .size(),
        1
    );
    Ok(())
}

#[test]
fn filter_live_thumb_changes_select_the_next_decoder_without_resetting_cpu() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[THUMB_NOP, ARM_RET].concat(), false)?;
    let pc = context.register("pc")?;
    let mut calls = 0;
    let mut filter = |owner: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        calls += 1;
        if calls == 1 {
            assert!(owner.is_thumb());
            assert_eq!(values[0].size(), 2);
            owner.write_register(&pc, &0x5001u32.into(), false)?;
            owner.set_thumb(false);
        }
        Ok(calls == 2)
    };
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(addresses(&block), [0x1000, 0x1002]);
    assert_eq!(block.instructions()[1].size(), 4);
    assert!(block.instructions()[1].is_control_flow());
    assert!(!context.is_thumb());
    assert_eq!(context.read_register(&pc, false)?, 0x5000u32.into());
    Ok(())
}

#[test]
fn direct_filter_error_retains_mutations_without_suppressing_memory_callbacks() -> Result<(), String>
{
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, A64_NOP, false)?;
    let reads = Rc::new(Cell::new(0));
    let seen = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        seen.set(seen.get() + 1);
        Ok(())
    });
    let pc = context.register("pc")?;
    let mut calls = 0;
    let mut filter = |owner: &mut CallbackContext<'_>, _: &mut Vec<Instruction>| {
        calls += 1;
        owner.write_byte(0x9000, 0x5a, false)?;
        owner.write_register(&pc, &0x6001u32.into(), false)?;
        Err("filter-stop".into())
    };
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut filter))
            .err()
            .as_deref(),
        Some("filter-stop")
    );
    assert_eq!(calls, 1);
    assert_eq!(context.read_byte(0x9000, false)?, 0x5a);
    assert_eq!(context.read_register(&pc, false)?, 0x6001u32.into());
    let mut stop: FilterFn = |_, _| Ok(true);
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut stop))?
            .size(),
        1
    );
    assert_eq!(reads.get(), 32);
    Ok(())
}

#[test]
fn catching_filter_errors_inside_memory_entry_allows_normal_suppression_cleanup()
-> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, A64_NOP, false)?;
    let entries = Rc::new(Cell::new(0));
    let seen = entries.clone();
    context.on_memory_read(CallbackId(1), move |owner, memory| {
        seen.set(seen.get() + 1);
        if memory.address() == 0xb000 {
            let mut fail: FilterFn = |_, _| Err("caught-filter-stop".into());
            assert_eq!(
                owner
                    .disassemble_with_filter(0x1000, Some(&mut fail))
                    .err()
                    .as_deref(),
                Some("caught-filter-stop")
            );
        }
        Ok(())
    });
    context.read_byte(0xb000, true)?;
    context.read_byte(0xb000, true)?;
    assert_eq!(entries.get(), 2);
    let mut stop: FilterFn = |_, _| Ok(true);
    context.disassemble_with_filter(0x1000, Some(&mut stop))?;
    assert_eq!(entries.get(), 18);
    Ok(())
}

#[test]
fn escaping_memory_entry_filter_error_sticks_only_memory_suppression() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0, A64_NOP, false)?;
    let pc = context.register("pc")?;
    context.write_register(&pc, &0x4000u32.into(), false)?;
    let memories = Rc::new(Cell::new(0));
    let seen = memories.clone();
    context.on_memory_read(CallbackId(1), move |owner, memory| {
        seen.set(seen.get() + 1);
        assert_eq!(memory.address(), 0xb000);
        let mut fail: FilterFn = |_, _| Err("escaping-memory-filter".into());
        owner.disassemble_with_filter(0, Some(&mut fail))?;
        Ok(())
    });
    let registers = Rc::new(Cell::new(0));
    let seen = registers.clone();
    context.on_register_read(CallbackId(2), move |_, _| {
        seen.set(seen.get() + 1);
        Ok(())
    });
    assert_eq!(
        context.read_byte(0xb000, true).err().as_deref(),
        Some("escaping-memory-filter")
    );
    let mut stop: FilterFn = |_, _| Ok(true);
    assert_eq!(
        addresses(&context.disassemble_with_filter(0, Some(&mut stop))?),
        [0x4000]
    );
    assert_eq!(memories.get(), 1);
    assert_eq!(registers.get(), 2);
    Ok(())
}

#[test]
fn escaping_register_entry_filter_error_sticks_only_register_suppression() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0, A64_NOP, false)?;
    let pc = context.register("pc")?;
    context.write_register(&pc, &0x4000u32.into(), false)?;
    let trigger = context.register("x0")?;
    let held_trigger = trigger.clone();
    let registers = Rc::new(Cell::new(0));
    let seen = registers.clone();
    context.on_register_read(CallbackId(1), move |owner, value| {
        seen.set(seen.get() + 1);
        assert_eq!(value.get_id(), held_trigger.get_id());
        let mut fail: FilterFn = |_, _| Err("escaping-register-filter".into());
        owner.disassemble_with_filter(0, Some(&mut fail))?;
        Ok(())
    });
    let memories = Rc::new(Cell::new(0));
    let seen = memories.clone();
    context.on_memory_read(CallbackId(2), move |_, _| {
        seen.set(seen.get() + 1);
        Ok(())
    });
    assert_eq!(
        context.read_register(&trigger, true).err().as_deref(),
        Some("escaping-register-filter")
    );
    let mut stop: FilterFn = |_, _| Ok(true);
    assert_eq!(
        addresses(&context.disassemble_with_filter(0, Some(&mut stop))?),
        [0x4000]
    );
    assert_eq!(registers.get(), 1);
    assert_eq!(memories.get(), 32);
    Ok(())
}

#[test]
fn both_scoped_routes_support_null_filters_and_normal_decoding() -> Result<(), String> {
    for route in [1, 2] {
        let mut context = configured(Architecture::Arm32);
        context.set_thumb(true);
        context.write_memory_area(0, THUMB_RET, false)?;
        let pc = context.register("pc")?;
        context.write_register(&pc, &0x4000u32.into(), false)?;
        context.set_thumb(true);
        let result = Rc::new(RefCell::new(None));
        let held = result.clone();
        let invoke = move |owner: &mut CallbackContext<'_>| -> Result<(), String> {
            assert_eq!(
                owner
                    .disassemble_with_filter::<FilterFn>(0, None)
                    .err()
                    .as_deref(),
                Some("Architecture::disassembly(): Incorrect filterCallback.")
            );
            let mut stop: FilterFn = |_, _| Ok(true);
            *held.borrow_mut() = Some(owner.disassemble_with_filter(0, Some(&mut stop))?);
            Ok(())
        };
        if route == 1 {
            context.on_memory_read(CallbackId(1), move |owner, memory| {
                assert_eq!(memory.address(), 0xb000);
                invoke(owner)
            });
            context.read_byte(0xb000, true)?;
        } else {
            let trigger = context.register("r0")?;
            context.on_register_read(CallbackId(1), move |owner, _| invoke(owner));
            context.read_register(&trigger, true)?;
        }
        let block = result.borrow_mut().take().ok_or("Missing scoped block")?;
        assert_eq!(addresses(&block), [0x4000]);
        assert!(block.instructions()[0].is_control_flow());
        assert!(!block.instructions()[0].is_thumb());
    }
    Ok(())
}

#[test]
fn distinct_nested_filter_uses_the_same_context_without_suppressing_callbacks() -> Result<(), String>
{
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, &A64_NOP.repeat(2), false)?;
    context.write_memory_area(0xa000, A64_RET, false)?;
    let reads = Rc::new(Cell::new(0));
    let seen = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        seen.set(seen.get() + 1);
        Ok(())
    });
    let mut outer_calls = 0;
    let mut nested_calls = 0;
    let mut filter = |owner: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        outer_calls += 1;
        if outer_calls == 1 {
            let mut nested = |scoped: &mut CallbackContext<'_>,
                              nested_values: &mut Vec<Instruction>| {
                nested_calls += 1;
                assert_eq!(nested_values.len(), 1);
                assert!(nested_values[0].is_control_flow());
                scoped.write_byte(0x9000, 0x5a, false)?;
                Ok(true)
            };
            let block = owner.disassemble_with_filter(0xa000, Some(&mut nested))?;
            assert_eq!(addresses(&block), [0xa000]);
            values[0].set_address(0x8888);
        } else {
            assert_eq!(values[0].address(), 0x8888);
        }
        Ok(outer_calls == 2)
    };
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(addresses(&block), [0x8888, 0x1004]);
    assert_eq!(nested_calls, 1);
    assert_eq!(reads.get(), 48);
    assert_eq!(context.read_byte(0x9000, false)?, 0x5a);
    Ok(())
}

#[test]
fn caught_nested_fetch_error_retains_nested_sticky_suppression() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, &A64_NOP.repeat(2), false)?;
    context.write_memory_area(0xa000, A64_RET, false)?;
    let reads = Rc::new(Cell::new(0));
    let seen = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        seen.set(seen.get() + 1);
        if seen.get() == 17 {
            return Err("nested-fetch-stop".into());
        }
        Ok(())
    });
    let mut calls = 0;
    let mut filter = |owner: &mut CallbackContext<'_>, _: &mut Vec<Instruction>| {
        calls += 1;
        if calls == 1 {
            let mut stop: FilterFn = |_, _| Ok(true);
            assert_eq!(
                owner
                    .disassemble_with_filter(0xa000, Some(&mut stop))
                    .err()
                    .as_deref(),
                Some("nested-fetch-stop")
            );
        }
        Ok(calls == 2)
    };
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(addresses(&block), [0x1000, 0x1004]);
    assert_eq!(reads.get(), 17);
    let mut stop: FilterFn = |_, _| Ok(true);
    assert_eq!(
        context
            .disassemble_with_filter(0xa000, Some(&mut stop))?
            .size(),
        1
    );
    assert_eq!(reads.get(), 17);
    Ok(())
}

#[test]
fn discarding_it_from_output_does_not_clear_pending_cpu_conditions() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[0x0c, 0xbf, 0, 0x20, 0, 0x20], false)?;
    let mut filter: FilterFn = |_, values| {
        values.clear();
        Ok(true)
    };
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut filter))?
            .size(),
        0
    );
    for (condition, flags) in [(2, false), (12, false), (1, true)] {
        let value = probe(&mut context, THUMB_MOV)?;
        assert_eq!(value.condition(), condition);
        assert_eq!(value.is_update_flag(), flags);
    }
    Ok(())
}

#[test]
fn filter_error_keeps_it_state_and_retry_reaches_nested_it_error() -> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.set_thumb(true);
    context.write_memory_area(0x1000, &[0x0c, 0xbf, 0, 0x20], false)?;
    let mut calls = 0;
    let mut filter = |_: &mut CallbackContext<'_>, _: &mut Vec<Instruction>| {
        calls += 1;
        Err("it-filter-stop".into())
    };
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut filter))
            .err()
            .as_deref(),
        Some("it-filter-stop")
    );
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut filter))
            .err()
            .as_deref(),
        Some("Arm32Cpu::disassembly(): Nested IT instructions are not allowed.")
    );
    assert_eq!(calls, 1);
    for condition in [2, 12, 1] {
        assert_eq!(probe(&mut context, THUMB_MOV)?.condition(), condition);
    }
    Ok(())
}

#[test]
fn late_decoder_error_prevents_its_filter_and_keeps_external_prefix_observations()
-> Result<(), String> {
    let mut context = configured(Architecture::Arm32);
    context.write_memory_area(
        0x1000,
        &[ARM_NOP, &[0xba, 0x0f, 7, 0xee], ARM_RET].concat(),
        false,
    )?;
    let mut seen = Vec::new();
    let mut filter = |_: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        seen.push(values.last().ok_or("Missing prefix")?.address());
        Ok(false)
    };
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut filter))
            .err()
            .as_deref(),
        Some("Arm32Cpu::disassembly(): Invalid operand.")
    );
    assert_eq!(seen, [0x1000]);
    assert_eq!(probe(&mut context, ARM_NOP)?.disassembly(), "nop");
    Ok(())
}

#[test]
fn late_fetch_failure_prevents_filter_and_retry_keeps_memory_suppressed() -> Result<(), String> {
    let mut context = configured(Architecture::Aarch64);
    context.write_memory_area(0x1000, &A64_NOP.repeat(2), false)?;
    let reads = Rc::new(Cell::new(0));
    let seen = reads.clone();
    context.on_memory_read(CallbackId(1), move |_, _| {
        seen.set(seen.get() + 1);
        if seen.get() == 17 {
            return Err("later-fetch-stop".into());
        }
        Ok(())
    });
    let mut calls = 0;
    let mut filter = |_: &mut CallbackContext<'_>, values: &mut Vec<Instruction>| {
        calls += 1;
        Ok(values.len() == 2)
    };
    assert_eq!(
        context
            .disassemble_with_filter(0x1000, Some(&mut filter))
            .err()
            .as_deref(),
        Some("later-fetch-stop")
    );
    let block = context.disassemble_with_filter(0x1000, Some(&mut filter))?;
    assert_eq!(addresses(&block), [0x1000, 0x1004]);
    assert_eq!(calls, 3);
    assert_eq!(reads.get(), 17);
    Ok(())
}
