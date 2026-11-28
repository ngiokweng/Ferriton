//! Binding-free memory programs and native access, writeback and partial-failure contracts.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess, OperandType};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn instruction(word: u32) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_opcode(&word.to_le_bytes()).unwrap();
    value.set_address(0x4000);
    Rc::new(RefCell::new(value))
}

fn block(words: &[u32]) -> BasicBlock {
    BasicBlock::from_instructions(
        &words
            .iter()
            .map(|word| instruction(*word).borrow().clone())
            .collect::<Vec<_>>(),
    )
}

fn write(ctx: &mut ArmContext, name: &str, value: u64) {
    let register = ctx.register(name).unwrap();
    ctx.write_register(&register, &value.into(), false).unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u64 {
    let register = ctx.register(name).unwrap();
    ctx.read_register(&register, false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}

fn tainted(ctx: &ArmContext, name: &str) -> bool {
    ctx.taint_engine()
        .unwrap()
        .is_register_tainted(&ctx.register(name).unwrap())
}

fn word_at(ctx: &mut ArmContext, address: u64) -> u64 {
    let bytes = ctx.read_memory_area(address, 8, false).unwrap();
    u64::from_le_bytes(bytes.try_into().unwrap())
}

#[test]
fn signed_symbolic_packet_fields_are_combined_and_stored_without_bindings() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    ctx.write_memory_area(0x1000, &[0x80, 0x55, 0x00, 0x80], false)
        .unwrap();
    let mut packet = MemoryAccess::new(0x1000, 4).unwrap();
    ctx.symbolize_memory(&mut packet, "packet".into()).unwrap();
    ctx.set_memory_taint(&packet, true).unwrap();
    let mut program = block(&[0x39800160, 0x79800562, 0x8b020002, 0x79003162]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    let expected = (-128i16).wrapping_add(i16::MIN);
    assert_eq!(
        ctx.read_memory_area(0x1018, 2, false).unwrap(),
        expected.to_le_bytes()
    );
    let mut output = MemoryAccess::new(0x1018, 2).unwrap();
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
    assert_eq!(program.instructions()[0].loads().len(), 1);
    assert_eq!(program.instructions()[1].loads().len(), 1);
    assert_eq!(program.instructions()[3].stores().len(), 1);
    assert_eq!(value(&mut ctx, "pc"), 0x4010);
}

#[test]
fn pair_copy_transforms_one_word_and_advances_the_source_and_destination() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    write(&mut ctx, "x1", 7);
    ctx.write_memory(&MemoryAccess::new(0x1000, 8).unwrap(), &19u32.into(), false)
        .unwrap();
    ctx.write_memory(&MemoryAccess::new(0x1008, 8).unwrap(), &31u32.into(), false)
        .unwrap();
    let mut input = MemoryAccess::new(0x1000, 16).unwrap();
    ctx.symbolize_memory(&mut input, "pair".into()).unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x100f, 1).unwrap(), true)
        .unwrap();
    let mut program = block(&[0xa8c10960, 0x8b010042, 0xa8810960]);
    ctx.processing_block(&mut program, 0x4000).unwrap();
    assert_eq!(word_at(&mut ctx, 0x1010), 19);
    assert_eq!(word_at(&mut ctx, 0x1018), 38);
    assert_eq!(value(&mut ctx, "x11"), 0x1020);
    assert_eq!(value(&mut ctx, "pc"), 0x400c);
    let mut output = MemoryAccess::new(0x1010, 16).unwrap();
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    for address in 0x1010..0x1020 {
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_memory_tainted(&MemoryAccess::new(address, 1).unwrap())
        );
    }
    assert_eq!(program.instructions()[0].operands()[2].memory().size(), 16);
    assert_eq!(program.instructions()[2].operands()[2].memory().size(), 16);
}

#[test]
fn pair_preindex_and_postindex_publish_the_access_before_base_writeback() {
    for (load_word, store_word, input, output) in [
        (0xa9c08960, 0xa9808960, 0x1008, 0x1048),
        (0xa8c08960, 0xa8808960, 0x1000, 0x1040),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x11", 0x1000);
        ctx.write_memory(&MemoryAccess::new(input, 8).unwrap(), &13u32.into(), false)
            .unwrap();
        ctx.write_memory(
            &MemoryAccess::new(input + 8, 8).unwrap(),
            &29u32.into(),
            false,
        )
        .unwrap();
        let writes = Rc::new(RefCell::new(Vec::new()));
        let seen = writes.clone();
        ctx.on_register_write(CallbackId(1), move |_, register, _| {
            seen.borrow_mut().push(register.get_name());
            Ok(())
        });
        ctx.processing(&instruction(load_word)).unwrap();
        assert_eq!(value(&mut ctx, "x0"), 13);
        assert_eq!(value(&mut ctx, "x2"), 29);
        assert_eq!(value(&mut ctx, "x11"), 0x1008);
        assert_eq!(*writes.borrow(), ["x0", "x2", "x11", "pc"]);
        write(&mut ctx, "x11", 0x1040);
        writes.borrow_mut().clear();
        ctx.processing(&instruction(store_word)).unwrap();
        assert_eq!(word_at(&mut ctx, output), 13);
        assert_eq!(word_at(&mut ctx, output + 8), 29);
        assert_eq!(value(&mut ctx, "x11"), 0x1048);
        assert_eq!(*writes.borrow(), ["x11", "pc"]);
    }
}

#[test]
fn signed_word_pairs_extend_each_half_and_both_inherit_whole_access_taint() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    ctx.write_memory_area(
        0x1000,
        &[0x00, 0x00, 0x00, 0x80, 0xff, 0xff, 0xff, 0x7f],
        false,
    )
    .unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x1007, 1).unwrap(), true)
        .unwrap();
    let current = instruction(0x69400960);
    ctx.processing(&current).unwrap();
    assert_eq!(value(&mut ctx, "x0"), i32::MIN as i64 as u64);
    assert_eq!(value(&mut ctx, "x2"), i32::MAX as u64);
    assert!(tainted(&ctx, "x0"));
    assert!(tainted(&ctx, "x2"));
    let current = current.borrow();
    assert_eq!(current.operands()[2].memory().size(), 8);
    assert_eq!(current.loads().len(), 1);
    assert_eq!(current.expressions().len(), 3);
}

#[test]
fn q_register_pairs_copy_all_256_bits_and_preserve_symbolic_memory() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    let bytes = (0..32)
        .map(|index| (index * 37 + 11) as u8)
        .collect::<Vec<_>>();
    ctx.write_memory_area(0x1000, &bytes, false).unwrap();
    let mut source = MemoryAccess::new(0x1000, 32).unwrap();
    ctx.symbolize_memory(&mut source, "vector-pair".into())
        .unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x101f, 1).unwrap(), true)
        .unwrap();
    let mut program = block(&[0xad400960, 0x9100816b, 0xad000960]);
    ctx.processing_block(&mut program, 0x4000).unwrap();
    assert_eq!(ctx.read_memory_area(0x1020, 32, false).unwrap(), bytes);
    let mut output = MemoryAccess::new(0x1020, 32).unwrap();
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
    assert_eq!(program.instructions()[0].operands()[2].memory().size(), 32);
    assert_eq!(program.instructions()[2].operands()[2].memory().size(), 32);
    assert_eq!(value(&mut ctx, "x11"), 0x1020);
    assert_eq!(value(&mut ctx, "pc"), 0x400c);
}

#[test]
fn callback_scoped_load_refreshes_its_base_and_forwards_mutated_memory_taint() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    ctx.write_memory(&MemoryAccess::new(0x1040, 8).unwrap(), &41u32.into(), false)
        .unwrap();
    ctx.write_memory(&MemoryAccess::new(0x1048, 8).unwrap(), &59u32.into(), false)
        .unwrap();
    let reads = Rc::new(RefCell::new(Vec::new()));
    let seen = reads.clone();
    ctx.on_memory_read(CallbackId(2), move |owner, memory| {
        seen.borrow_mut().push((memory.address(), memory.size()));
        let base = owner.register("x11")?;
        owner.write_register(&base, &0x1040u32.into(), false)?;
        owner.set_memory_taint(&MemoryAccess::new(0x104f, 1)?, true)?;
        Ok(())
    });
    let executed = Rc::new(Cell::new(false));
    let done = executed.clone();
    ctx.on_register_read(CallbackId(3), move |owner, register| {
        if register.get_name() == "x20" {
            let mut program = block(&[0xa8c08960]);
            owner.processing_block(&mut program, 0x4000)?;
            done.set(true);
        }
        Ok(())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert!(executed.get());
    assert_eq!(*reads.borrow(), [(0x1000, 16)]);
    assert_eq!(value(&mut ctx, "x0"), 41);
    assert_eq!(value(&mut ctx, "x2"), 59);
    assert_eq!(value(&mut ctx, "x11"), 0x1048);
    assert!(tainted(&ctx, "x0"));
    assert!(tainted(&ctx, "x2"));
    assert_eq!(value(&mut ctx, "pc"), 0x4004);
}

#[test]
fn a_pair_second_destination_failure_retains_first_publication_before_taint() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    write(&mut ctx, "x0", 7);
    write(&mut ctx, "x2", 99);
    write(&mut ctx, "pc", 0x7000);
    ctx.write_memory(&MemoryAccess::new(0x1000, 8).unwrap(), &13u32.into(), false)
        .unwrap();
    ctx.write_memory(&MemoryAccess::new(0x1008, 8).unwrap(), &29u32.into(), false)
        .unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x1000, 16).unwrap(), true)
        .unwrap();
    ctx.on_register_write(CallbackId(4), |_, register, _| {
        if register.get_name() == "x2" {
            Err("stop-second-load".into())
        } else {
            Ok(())
        }
    });
    let current = instruction(0xa8c08960);
    assert_eq!(ctx.processing(&current).unwrap_err(), "stop-second-load");
    assert_eq!(value(&mut ctx, "x0"), 13);
    assert_eq!(value(&mut ctx, "x2"), 99);
    assert_eq!(value(&mut ctx, "x11"), 0x1000);
    assert_eq!(value(&mut ctx, "pc"), 0x7000);
    assert!(!tainted(&ctx, "x0"));
    assert!(!tainted(&ctx, "x2"));
    let current = current.borrow();
    assert_eq!(current.loads().len(), 1);
    assert_eq!(current.writes().len(), 1);
    assert_eq!(current.expressions().len(), 1);
}

#[test]
fn pair_store_failure_retains_symbolic_bytes_without_physical_write_or_writeback() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    write(&mut ctx, "x0", 13);
    write(&mut ctx, "x2", 29);
    write(&mut ctx, "pc", 0x7000);
    let source = ctx.register("x0").unwrap();
    ctx.symbolize_register(&source, "store-source".into())
        .unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    ctx.on_memory_write(CallbackId(5), |_, memory, _| {
        assert_eq!((memory.address(), memory.size()), (0x1000, 16));
        Err("stop-pair-store".into())
    });
    let current = instruction(0xa8808960);
    assert_eq!(ctx.processing(&current).unwrap_err(), "stop-pair-store");
    assert_eq!(
        ctx.read_memory_area(0x1000, 16, false).unwrap(),
        vec![0; 16]
    );
    let mut output = MemoryAccess::new(0x1000, 16).unwrap();
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(!ctx.taint_engine().unwrap().is_memory_tainted(&output));
    assert_eq!(value(&mut ctx, "x11"), 0x1000);
    assert_eq!(value(&mut ctx, "pc"), 0x7000);
    assert_eq!(current.borrow().stores().len(), 1);
    assert!(current.borrow().writes().is_empty());
}

#[test]
fn signed_literal_word_load_reads_eight_bytes_and_inherits_discarded_byte_taint() {
    let mut ctx = context();
    ctx.write_memory_area(0x5000, &[0x81, 0, 0, 0x80, 1, 2, 3, 4], false)
        .unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x5007, 1).unwrap(), true)
        .unwrap();
    let reads = Rc::new(RefCell::new(Vec::new()));
    let seen = reads.clone();
    ctx.on_memory_read(CallbackId(6), move |_, memory| {
        seen.borrow_mut().push((memory.address(), memory.size()));
        Ok(())
    });
    let current = instruction(0x98008002);
    ctx.processing(&current).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 0xffffffff80000081);
    assert!(tainted(&ctx, "x2"));
    assert_eq!(*reads.borrow(), [(0x5000, 8)]);
    let current = current.borrow();
    assert_eq!(current.operands()[1].kind(), OperandType::Memory);
    assert_eq!(current.operands()[1].memory().size(), 8);
    assert_eq!(current.loads().len(), 1);
}

#[test]
fn unscaled_unprivileged_and_acquire_loads_match_independent_width_models() {
    for (word, bits, signed) in [
        (0x38400162, 8, false),
        (0x78400162, 16, false),
        (0x38800162, 8, true),
        (0x78800162, 16, true),
        (0xb8800162, 32, true),
        (0x38400962, 8, false),
        (0x78400962, 16, false),
        (0x38800962, 8, true),
        (0x78800962, 16, true),
        (0xb8800962, 32, true),
        (0x08dffd62, 8, false),
        (0x48dffd62, 16, false),
        (0x38bfc162, 8, false),
        (0x78bfc162, 16, false),
        (0x19400162, 8, false),
        (0x59400162, 16, false),
        (0x19800162, 8, true),
        (0x59800162, 16, true),
        (0x99800162, 32, true),
    ] {
        for raw in [0u64, 1, 0x80, 0x8000, 0x80000000, u64::MAX] {
            let mut ctx = context();
            write(&mut ctx, "x11", 0x1000);
            write(&mut ctx, "x2", u64::MAX);
            ctx.write_memory_area(0x1000, &raw.to_le_bytes(), false)
                .unwrap();
            let expected = if signed {
                (((raw << (64 - bits)) as i64) >> (64 - bits)) as u64
            } else {
                raw & ((1u64 << bits) - 1)
            };
            ctx.processing(&instruction(word)).unwrap();
            assert_eq!(
                value(&mut ctx, "x2"),
                expected,
                "word={word:x}, raw={raw:x}"
            );
            assert_eq!(value(&mut ctx, "x11"), 0x1000);
            assert_eq!(value(&mut ctx, "pc"), 0x4004);
        }
    }
}
