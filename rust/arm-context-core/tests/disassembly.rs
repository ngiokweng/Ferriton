//! In-place decoder regressions without Python, native observers or recorded JSON.

use ferriton_architecture_values_core::{
    DecodedOperandValue, Immediate, InstructionUpdate, RegisterId, RegisterState,
};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, OperandWrapper};
use std::{cell::Cell, rc::Rc};

fn configured(arch: Architecture) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    ctx
}

fn seeded(code: &[u8]) -> Result<Instruction, String> {
    let mut instruction = Instruction::new(code)?;
    instruction.set_instruction_type(123);
    instruction.set_disassembly("seed".into());
    instruction
        .operands_mut()
        .push(OperandWrapper::from_immediate(&Immediate::new(7, 1)?));
    Ok(instruction)
}

#[test]
fn architecture_and_empty_checks_precede_operand_clear_and_callbacks() -> Result<(), String> {
    let mut ctx = ArmContext::new();
    let mut instruction = seeded(&[])?;
    assert_eq!(
        ctx.disassemble(&mut instruction).err().as_deref(),
        Some("Context::checkArchitecture(): You must define an architecture.")
    );
    assert_eq!(instruction.operands().len(), 1);
    ctx.set_architecture(Architecture::Arm32);
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    ctx.on_register_read(CallbackId(1), move |_, _| {
        count.set(count.get() + 1);
        Ok(())
    });
    assert_eq!(
        ctx.disassemble(&mut instruction).err().as_deref(),
        Some("Arm32Cpu::disassembly(): Opcode and opcodeSize must be definied.")
    );
    assert_eq!(calls.get(), 0);
    assert_eq!(instruction.operands().len(), 1);
    assert_eq!(instruction.instruction_type(), 123);
    Ok(())
}

#[test]
fn oversized_metadata_is_rejected_without_reading_the_fixed_buffer() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        let mut ctx = configured(arch);
        let mut instruction = seeded(&[0; 4])?;
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        ctx.on_register_read(CallbackId(1), move |_, _| {
            count.set(count.get() + 1);
            Ok(())
        });
        for size in [17, u32::MAX] {
            instruction.set_size(size);
            assert_eq!(
                ctx.disassemble(&mut instruction).err().as_deref(),
                Some("Instruction::disassemble(): Opcode size exceeds the 16-byte buffer.")
            );
            assert_eq!(instruction.operands().len(), 1);
            assert_eq!(instruction.size(), size);
        }
        assert_eq!(calls.get(), 0);
    }
    Ok(())
}

#[test]
fn zero_pc_is_resolved_once_and_explicit_maximum_skips_callbacks() -> Result<(), String> {
    for (arch, code) in [
        (Architecture::Arm32, [0, 0xf0, 0x20, 0xe3]),
        (Architecture::Aarch64, [0x1f, 0x20, 3, 0xd5]),
    ] {
        let mut ctx = configured(arch);
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        ctx.on_register_read(CallbackId(1), move |_, _| {
            count.set(count.get() + 1);
            Ok(())
        });
        let mut instruction = Instruction::new(&code)?;
        ctx.disassemble(&mut instruction)?;
        assert_eq!(instruction.address(), 0);
        assert_eq!(calls.get(), 1);
        instruction.set_address(u64::MAX);
        ctx.disassemble(&mut instruction)?;
        assert_eq!(instruction.next_address(), 3);
        assert_eq!(calls.get(), 1);
    }
    Ok(())
}

#[test]
fn saved_thumb_decoder_and_live_instruction_thumb_are_distinct() -> Result<(), String> {
    let mut ctx = configured(Architecture::Arm32);
    ctx.set_thumb(true);
    let pc = ctx.register("pc")?;
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        owner.write_register(&pc, &0x5001u32.into(), false)?;
        owner.set_thumb(false);
        Ok(())
    });
    let mut instruction = Instruction::new(&[0, 0xbf])?;
    ctx.disassemble(&mut instruction)?;
    assert_eq!(instruction.disassembly(), "nop");
    assert_eq!(instruction.address(), 0x5000);
    assert_eq!(instruction.size(), 2);
    assert!(!instruction.is_thumb());
    assert!(!ctx.is_thumb());
    assert!(ctx.disassemble(&mut instruction).is_err());
    Ok(())
}

#[test]
fn pc_failure_commits_mutation_clears_operands_and_suppresses_retry() -> Result<(), String> {
    let mut ctx = configured(Architecture::Arm32);
    let pc = ctx.register("pc")?;
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        count.set(count.get() + 1);
        owner.write_register(&pc, &0x6001u32.into(), false)?;
        owner.set_thumb(false);
        Err("stop".into())
    });
    let mut instruction = seeded(&[0, 0xf0, 0x20, 0xe3])?;
    assert_eq!(
        ctx.disassemble(&mut instruction).err().as_deref(),
        Some("stop")
    );
    assert!(instruction.operands().is_empty());
    assert_eq!(instruction.address(), 0);
    assert_eq!(instruction.instruction_type(), 123);
    assert_eq!(instruction.disassembly(), "seed");
    ctx.disassemble(&mut instruction)?;
    assert_eq!(instruction.address(), 0x6000);
    assert_eq!(instruction.disassembly(), "nop");
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn unsupported_first_operand_retains_header_and_clears_old_operands() -> Result<(), String> {
    let mut ctx = configured(Architecture::Arm32);
    let mut instruction = Instruction::at(0x1000, &[0xba, 0x0f, 0x07, 0xee])?;
    instruction.set_thumb(true);
    assert_eq!(
        ctx.disassemble(&mut instruction).err().as_deref(),
        Some("Arm32Cpu::disassembly(): Invalid operand.")
    );
    assert_eq!(instruction.disassembly(), "mcr p15, #0, r0, c7, c10, #5");
    assert_eq!(instruction.architecture(), 2);
    assert!(!instruction.is_thumb());
    assert_eq!(instruction.operands().len(), 0);
    Ok(())
}

#[test]
fn unsupported_fp_operand_retains_preceding_register_and_metadata() -> Result<(), String> {
    let mut ctx = configured(Architecture::Arm32);
    let mut instruction = seeded(&[0, 0x0a, 0xb7, 0xee])?;
    instruction.set_address(0x1000);
    assert_eq!(
        ctx.disassemble(&mut instruction).err().as_deref(),
        Some("Arm32Cpu::disassembly(): Invalid operand.")
    );
    assert_eq!(instruction.disassembly(), "vmov.f32 s0, #1.000000e+00");
    assert_eq!(instruction.operands().len(), 1);
    // The pinned ARM32 register table has no VFP S-register metadata.
    assert_eq!(instruction.operands()[0].register().get_name(), "unknown");
    assert_eq!(instruction.operands()[0].bit_size(), 1);
    Ok(())
}

#[test]
fn nested_it_error_preserves_pending_conditions_and_partial_metadata() -> Result<(), String> {
    let mut ctx = configured(Architecture::Arm32);
    ctx.set_thumb(true);
    let mut instruction = Instruction::at(0x1000, &[0x0c, 0xbf])?;
    ctx.disassemble(&mut instruction)?;
    instruction.set_opcode(&[8, 0xbf])?;
    assert_eq!(
        ctx.disassemble(&mut instruction).err().as_deref(),
        Some("Arm32Cpu::disassembly(): Nested IT instructions are not allowed.")
    );
    assert_eq!(instruction.disassembly(), "it eq");
    assert!(instruction.operands().is_empty());
    instruction.set_opcode(&[0, 0x20])?;
    ctx.disassemble(&mut instruction)?;
    assert_eq!(instruction.condition(), 2);
    assert!(!instruction.is_update_flag());
    ctx.disassemble(&mut instruction)?;
    assert_eq!(instruction.condition(), 12);
    assert!(!instruction.is_update_flag());
    ctx.disassemble(&mut instruction)?;
    assert!(instruction.is_update_flag());
    Ok(())
}

#[test]
fn opcode_tail_and_aarch64_stored_thumb_survive_refinement() -> Result<(), String> {
    for (arch, code) in [
        (Architecture::Arm32, [0, 0xf0, 0x20, 0xe3]),
        (Architecture::Aarch64, [0x1f, 0x20, 3, 0xd5]),
    ] {
        let mut ctx = configured(arch);
        let mut instruction = Instruction::new(&[0xa5; 16])?;
        let mut doubled = code.to_vec();
        doubled.extend_from_slice(&code);
        instruction.set_opcode(&doubled)?;
        instruction.set_address(0x1000);
        instruction.set_thumb(true);
        let buffer = *instruction.opcode_buffer();
        ctx.disassemble(&mut instruction)?;
        assert_eq!(instruction.size(), 4);
        assert_eq!(instruction.opcode_buffer(), &buffer);
        assert_eq!(instruction.is_thumb(), arch == Architecture::Aarch64);
    }
    Ok(())
}

#[test]
fn effects_symbolic_roots_and_sticky_flags_survive_reuse() -> Result<(), String> {
    let mut ctx = configured(Architecture::Aarch64);
    let reg = ctx.register("x0")?;
    let variable = ctx.symbolize_register(&reg, "held".into())?;
    let root = AstContext::variable(&ctx.ast_context(), variable)?;
    let expression = ctx.new_expression(Some(&root), "retained".into())?;
    let mut instruction = Instruction::at(0x1000, &[0, 0, 0, 0x14])?;
    instruction.add_symbolic_expression(Some(&expression))?;
    instruction
        .loads_mut()
        .insert(&MemoryAccess::new(0x2000, 1)?, Some(&root));
    instruction.reads_mut().insert(&reg, Some(&root));
    instruction.set_thread_id(37);
    instruction.set_taint(true);
    instruction.set_condition_taken(true);
    ctx.disassemble(&mut instruction)?;
    instruction.set_opcode(&[0x1f, 0x20, 3, 0xd5])?;
    ctx.disassemble(&mut instruction)?;
    assert!(instruction.is_branch() && instruction.is_control_flow());
    assert!(
        instruction.is_symbolized() && instruction.is_tainted() && instruction.is_condition_taken()
    );
    assert_eq!(instruction.thread_id(), 37);
    assert_eq!(instruction.loads().len(), 1);
    assert_eq!(instruction.reads().len(), 1);
    assert!(instruction.expressions()[0].ptr_eq(&expression));
    assert!(expression.root()?.ptr_eq(&root));
    assert_eq!(expression.disassembly(), "0x1000: <not disassembled>");
    Ok(())
}

#[test]
fn scoped_decoder_keeps_owner_state_and_reaches_pc_callbacks() -> Result<(), String> {
    let mut ctx = configured(Architecture::Aarch64);
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    ctx.on_register_read(CallbackId(1), move |_, _| {
        count.set(count.get() + 1);
        Ok(())
    });
    ctx.on_memory_read(CallbackId(2), move |owner, _| {
        let mut instruction = Instruction::new(&[0x1f, 0x20, 3, 0xd5])?;
        owner.disassemble(&mut instruction)?;
        assert_eq!(instruction.disassembly(), "nop");
        Ok(())
    });
    ctx.read_byte(0x8000, true)?;
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn cpu_stream_uses_literal_zero_and_publishes_headers_before_late_errors() -> Result<(), String> {
    let mut cpu = ferriton_aarch64_core::Aarch64Cpu::new();
    cpu.write_concrete_register_value(RegisterId(353), &0x9000u32.into())?;
    let mut headers = 0;
    let mut operands = 0;
    cpu.disassemble_updates(&[0, 0, 0, 0x14], 0, |update| {
        match update {
            InstructionUpdate::Header(header) => {
                assert_eq!(header.disassembly, "b #0");
                headers += 1;
            }
            InstructionUpdate::Operand(value) => {
                if let DecodedOperandValue::Immediate(value) = *value {
                    assert_eq!(value.get_value(), 0);
                    operands += 1;
                }
            }
            _ => (),
        }
        Ok(())
    })?;
    assert_eq!(headers, 1);
    assert_eq!(operands, 1);
    let mut cpu = ferriton_arm32_core::Arm32Cpu::new();
    let mut updates = Vec::new();
    assert!(
        cpu.disassemble_updates(&[0xba, 0x0f, 7, 0xee], 0, false, |update| {
            updates.push(update);
            Ok(())
        })
        .is_err()
    );
    assert!(matches!(
        updates.first(),
        Some(InstructionUpdate::Header(_))
    ));
    Ok(())
}
