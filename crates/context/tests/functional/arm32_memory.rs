//! Binding-free ARM/Thumb packet and exclusive programs with independent byte models.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Arm32);
    write(&mut ctx, "r11", 0x1000);
    ctx
}

fn write(ctx: &mut ArmContext, name: &str, value: u32) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u32 {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
        .iter_u32_digits()
        .next()
        .unwrap_or(0)
}

fn program(name: &str) -> (bool, BasicBlock) {
    let (thumb, codes): (bool, &[&str]) = match name {
        "arm-strh-post-reg" => (false, &["b1208be0"]),
        "arm-strh-post-reg-negative" => (false, &["b1200be0"]),
        "arm-ldrb-plain" => (false, &["0020dbe5"]),
        "arm-ldrh-plain" => (false, &["b020dbe1"]),
        "arm-ldrsb-plain" => (false, &["d020dbe1"]),
        "arm-ldrsh-plain" => (false, &["f020dbe1"]),
        "arm-strb-plain" => (false, &["0020cbe5"]),
        "arm-strb-post" => (false, &["0220cbe4"]),
        "arm-strh-plain" => (false, &["b020cbe1"]),
        "arm-strh-conditional" => (false, &["b120eb01"]),
        "arm-ldrd-post" => (false, &["d820cbe0"]),
        "arm-exclusive-success" => (false, &["9f2f9be1", "012082e2", "920f8be1", "910f8be1"]),
        "arm-packet" => (
            false,
            &["d020dbe1", "b230dbe1", "032082e0", "b820cbe1", "0a20cbe5"],
        ),
        "arm-pair-copy" => (false, &["d820cbe0", "f020cbe1"]),
        "thumb-ldrb-plain" => (true, &["9bf80020"]),
        "thumb-ldrh-plain" => (true, &["bbf80020"]),
        "thumb-ldrsb-plain" => (true, &["9bf90020"]),
        "thumb-ldrsh-plain" => (true, &["bbf90020"]),
        "thumb-strb-plain" => (true, &["8bf80020"]),
        "thumb-strh-plain" => (true, &["abf80020"]),
        "thumb-exclusive-success" => (true, &["5be8002f", "02f10102", "4be80020", "4be80010"]),
        "thumb-packet" => (
            true,
            &["9bf90020", "bbf80230", "1a44", "abf80820", "8bf80a20"],
        ),
        "thumb-pair-copy" => (true, &["fbe80223", "cbe90023"]),
        "arm-false-exclusive-load" => (false, &["9f2f9b01", "910f8be1"]),
        "arm-false-exclusive-store" => (false, &["9f2f9be1", "910f8b01", "910f8be1"]),
        _ => panic!("Unknown test program: {name}"),
    };
    let mut address = 0x4000;
    let instructions = codes
        .iter()
        .map(|code| {
            let bytes = (0..code.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&code[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>();
            let mut instruction = Instruction::default();
            instruction.set_opcode(&bytes).unwrap();
            instruction.set_address(address);
            address += bytes.len() as u64;
            instruction
        })
        .collect::<Vec<_>>();
    (thumb, BasicBlock::from_instructions(&instructions))
}

fn run(ctx: &mut ArmContext, name: &str) -> BasicBlock {
    let (thumb, mut block) = program(name);
    ctx.set_thumb(thumb);
    assert_eq!(
        ctx.processing_block(&mut block, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    block
}

fn single(ctx: &mut ArmContext, name: &str) -> InstructionHandle {
    let (thumb, block) = program(name);
    ctx.set_thumb(thumb);
    let instruction = Rc::new(RefCell::new(block.instructions()[0].clone()));
    ctx.processing(&instruction).unwrap();
    instruction
}

#[test]
fn symbolic_packet_program_loads_signed_fields_and_stores_narrow_results() {
    for arch in ["arm", "thumb"] {
        let mut ctx = context();
        ctx.write_memory_area(0x1000, &[0x80, 0x55, 0x00, 0x80], false)
            .unwrap();
        let mut packet = MemoryAccess::new(0x1000, 4).unwrap();
        ctx.symbolize_memory(&mut packet, "packet".into()).unwrap();
        ctx.set_memory_taint(&packet, true).unwrap();
        let block = run(&mut ctx, &format!("{arch}-packet"));
        let expected = (-128i32 + 0x8000) as u32;
        assert_eq!(value(&mut ctx, "r2"), expected);
        assert_eq!(
            ctx.read_memory_area(0x1008, 3, false).unwrap(),
            vec![expected as u8, (expected >> 8) as u8, expected as u8]
        );
        let mut result = MemoryAccess::new(0x1008, 2).unwrap();
        assert!(ctx.memory_ast(&mut result).unwrap().is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_memory_tainted(&result));
        assert_eq!(block.instructions()[0].loads().len(), 1);
        assert_eq!(block.instructions()[3].stores().len(), 1);
    }
}

#[test]
fn sign_and_zero_extension_match_integer_models_at_every_byte_value() {
    for arch in ["arm", "thumb"] {
        for byte in 0u8..=255 {
            for (op, expected) in [
                ("ldrb", u32::from(byte)),
                ("ldrsb", i32::from(byte as i8) as u32),
                ("ldrh", u32::from(u16::from_le_bytes([byte, byte]))),
                ("ldrsh", i32::from(i16::from_le_bytes([byte, byte])) as u32),
            ] {
                let mut ctx = context();
                ctx.write_memory_area(0x1000, &[byte, byte], false).unwrap();
                single(&mut ctx, &format!("{arch}-{op}-plain"));
                assert_eq!(value(&mut ctx, "r2"), expected);
            }
        }
    }
}

#[test]
fn store_narrowing_preserves_adjacent_memory() {
    for arch in ["arm", "thumb"] {
        for (op, size) in [("strb", 1), ("strh", 2)] {
            let mut ctx = context();
            ctx.write_memory_area(0x0fff, &[0xaa; 5], false).unwrap();
            write(&mut ctx, "r2", 0xdeadbeef);
            single(&mut ctx, &format!("{arch}-{op}-plain"));
            let mut expected = vec![0xaa; 5];
            expected[1..1 + size].copy_from_slice(&0xdeadbeefu32.to_le_bytes()[..size]);
            assert_eq!(ctx.read_memory_area(0x0fff, 5, false).unwrap(), expected);
        }
    }
}

#[test]
fn pair_program_copies_both_symbolic_words_and_advances_its_base() {
    for arch in ["arm", "thumb"] {
        let mut ctx = context();
        let bytes = [0x80, 0xff, 1, 2, 3, 4, 5, 6];
        ctx.write_memory_area(0x1000, &bytes, false).unwrap();
        for address in [0x1000, 0x1004] {
            ctx.symbolize_memory(&mut MemoryAccess::new(address, 4).unwrap(), "pair".into())
                .unwrap();
        }
        ctx.set_memory_taint(&MemoryAccess::new(0x1007, 1).unwrap(), true)
            .unwrap();
        let block = run(&mut ctx, &format!("{arch}-pair-copy"));
        assert_eq!(ctx.read_memory_area(0x1008, 8, false).unwrap(), bytes);
        assert_eq!(value(&mut ctx, "r11"), 0x1008);
        assert_eq!(block.instructions()[0].loads().len(), 2);
        assert!(
            ctx.memory_ast(&mut MemoryAccess::new(0x1008, 8).unwrap())
                .unwrap()
                .is_symbolized()
        );
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_memory_range_tainted(0x100c, 4)
        );
    }
}

#[test]
fn exclusive_program_updates_once_then_publishes_failure_without_overwriting() {
    for arch in ["arm", "thumb"] {
        let mut ctx = context();
        ctx.write_memory(
            &MemoryAccess::new(0x1000, 4).unwrap(),
            &u32::MAX.into(),
            false,
        )
        .unwrap();
        write(&mut ctx, "r1", 0xdeadbeef);
        let block = run(&mut ctx, &format!("{arch}-exclusive-success"));
        assert_eq!(ctx.read_memory_area(0x1000, 4, false).unwrap(), vec![0; 4]);
        assert_eq!(value(&mut ctx, "r0"), 1);
        assert_eq!(block.instructions()[3].stores().len(), 1);
    }
}

#[test]
fn false_predicate_still_sets_then_clears_the_native_exclusive_tag() {
    let mut ctx = context();
    write(&mut ctx, "z", 0);
    write(&mut ctx, "r1", 7);
    run(&mut ctx, "arm-false-exclusive-load");
    assert_eq!(value(&mut ctx, "r0"), 0);
    assert_eq!(
        ctx.read_memory_area(0x1000, 4, false).unwrap(),
        7u32.to_le_bytes()
    );
    run(&mut ctx, "arm-false-exclusive-store");
    assert_eq!(value(&mut ctx, "r0"), 1);
}

#[test]
fn false_narrow_store_reads_and_publishes_the_existing_destination() {
    let mut ctx = context();
    write(&mut ctx, "z", 0);
    ctx.write_memory_area(0x1000, &[0x80, 0x55, 0x11], false)
        .unwrap();
    let block = run(&mut ctx, "arm-strh-conditional");
    assert_eq!(
        ctx.read_memory_area(0x1000, 3, false).unwrap(),
        vec![0x80, 0x55, 0x11]
    );
    assert_eq!(value(&mut ctx, "r11"), 0x1000);
    assert!(!block.instructions()[0].is_condition_taken());
    assert_eq!(block.instructions()[0].stores().len(), 1);
    assert_eq!(block.instructions()[0].loads().len(), 1);
}

#[test]
fn memory_read_failure_stops_before_destination_or_pc_publication() {
    let mut ctx = context();
    write(&mut ctx, "r2", 17);
    let (_, block) = program("arm-ldrb-plain");
    let inst = Rc::new(RefCell::new(block.instructions()[0].clone()));
    ctx.on_memory_read(CallbackId(1), |_, _| Err("read failed".into()));
    assert_eq!(ctx.processing(&inst).err().as_deref(), Some("read failed"));
    assert_eq!(value(&mut ctx, "r2"), 17);
    assert!(inst.borrow().expressions().is_empty());
}

#[test]
fn second_pair_publication_failure_keeps_the_completed_first_register() {
    let mut ctx = context();
    ctx.write_memory_area(0x1000, &[1, 0, 0, 0, 2, 0, 0, 0], false)
        .unwrap();
    write(&mut ctx, "r3", 99);
    ctx.on_register_write(CallbackId(1), |_, r, _| {
        if r.get_name() == "r3" {
            Err("second failed".into())
        } else {
            Ok(())
        }
    });
    let (_, mut block) = program("arm-ldrd-post");
    assert_eq!(
        ctx.processing_block(&mut block, 0x4000).err().as_deref(),
        Some("second failed")
    );
    assert_eq!(value(&mut ctx, "r2"), 1);
    assert_eq!(value(&mut ctx, "r3"), 99);
    assert_eq!(value(&mut ctx, "r11"), 0x1000);
}

#[test]
fn store_callback_updates_the_live_base_before_post_index_writeback() {
    let mut ctx = context();
    ctx.on_memory_write(CallbackId(1), |owner, _, _| {
        owner.write_register(&owner.register("r11")?, &0x2000u32.into(), false)
    });
    run(&mut ctx, "arm-strb-post");
    assert_eq!(value(&mut ctx, "r11"), 0x2002);
}

#[test]
fn scoped_prepared_packet_program_uses_the_same_live_memory_engines() {
    let mut ctx = context();
    ctx.write_memory_area(0x1000, &[0xff, 0, 1, 0], false)
        .unwrap();
    let (_, mut block) = program("arm-packet");
    ctx.disassemble_block(&mut block, 0x4000).unwrap();
    let output = Rc::new(RefCell::new(block));
    let captured = output.clone();
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        assert_eq!(
            owner.build_semantics_block(&mut captured.borrow_mut())?,
            ExecutionFault::NoFault
        );
        Ok(())
    });
    ctx.read_register(&ctx.register("r12").unwrap(), true)
        .unwrap();
    assert_eq!(ctx.read_memory_area(0x1008, 3, false).unwrap(), vec![0; 3]);
}

#[test]
fn register_post_index_store_retains_symbolic_offset_and_its_base_taint() {
    for negative in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "r1", 7);
        let offset = ctx.register("r1").unwrap();
        ctx.symbolize_register(&offset, "offset".into()).unwrap();
        ctx.set_register_taint(&offset, true).unwrap();
        run(
            &mut ctx,
            if negative {
                "arm-strh-post-reg-negative"
            } else {
                "arm-strh-post-reg"
            },
        );
        assert_eq!(
            value(&mut ctx, "r11"),
            if negative { 0x0ff9 } else { 0x1007 }
        );
        let base = ctx.register("r11").unwrap();
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&base));
        assert!(
            ctx.symbolic_register(&base)
                .unwrap()
                .unwrap()
                .root()
                .unwrap()
                .is_symbolized()
        );
    }
}
