//! Public field-parsing programs, independent integer models and live callback ordering.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, MemoryAccess, OperandWrapper,
};
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn inst(word: u32) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_opcode(&word.to_le_bytes()).unwrap();
    value.set_address(0x4000);
    Rc::new(RefCell::new(value))
}

fn block(words: &[u32]) -> BasicBlock {
    BasicBlock::from_instructions(
        &words
            .iter()
            .map(|word| inst(*word).borrow().clone())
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

fn field_word(kind: u32, wide: bool, lsb: u32, field: u32) -> u32 {
    let width = if wide { 64 } else { 32 };
    let base = match kind {
        465 | 467 => 0x13000000,
        466 | 468 => 0x53000000,
        _ => 0x33000000,
    };
    let (rotate, end) = if matches!(kind, 465 | 466 | 469) {
        (width - lsb, field - 1)
    } else {
        (lsb, lsb + field - 1)
    };
    base | if wide { 0x80400000 } else { 0 } | (rotate << 16) | (end << 10) | 0x22
}

#[test]
fn field_operations_match_independent_unsigned_and_signed_models() {
    for wide in [false, true] {
        let width = if wide { 64 } else { 32 };
        let mask = if wide { u64::MAX } else { u32::MAX.into() };
        for source in [0u64, 1, 0x80, 0x7fff, 0xfedcba988765ff81, u64::MAX] {
            for kind in 465..=470 {
                let lsb = 8;
                let field = 8;
                let old = 0x123456789abcdef0u64 & mask;
                let source = source & mask;
                let low = source & 255;
                let extracted = (source >> lsb) & 255;
                let sign = |number: u64| ((number as u8 as i8) as i64) as u64;
                let expected = match kind {
                    465 => sign(low).wrapping_shl(lsb),
                    466 => low << lsb,
                    467 => sign(extracted),
                    468 => extracted,
                    469 => (old & !(255 << lsb)) | (low << lsb),
                    _ => (old & !255) | extracted,
                } & mask;
                let mut ctx = context();
                write(&mut ctx, "x1", source);
                write(&mut ctx, "x2", old);
                let current = inst(field_word(kind, wide, lsb, field));
                assert_eq!(ctx.processing(&current).unwrap(), ExecutionFault::NoFault);
                assert_eq!(current.borrow().instruction_type(), kind);
                assert_eq!(
                    value(&mut ctx, "x2"),
                    expected,
                    "kind={kind}, width={width}"
                );
                assert!(current.borrow().immediates().is_empty());
                assert_eq!(value(&mut ctx, "pc"), 0x4004);
            }
        }
    }
}

#[test]
fn scalar_extensions_match_sign_and_zero_extension_boundaries() {
    for source in [0u64, 0x7f, 0x80, 0x7fff, 0x8000, 0x80000000, u64::MAX] {
        for (kind, word, bits, signed, wide) in [
            (479, 0x13001c22, 8, true, false),
            (479, 0x93401c22, 8, true, true),
            (480, 0x13003c22, 16, true, false),
            (480, 0x93403c22, 16, true, true),
            (481, 0x93407c22, 32, true, true),
            (483, 0x53001c22, 8, false, false),
            (484, 0x53003c22, 16, false, false),
        ] {
            let mask = (1u64 << bits) - 1;
            let expected = if signed {
                (((source << (64 - bits)) as i64) >> (64 - bits)) as u64
            } else {
                source & mask
            } & if wide { u64::MAX } else { u32::MAX.into() };
            let mut ctx = context();
            write(&mut ctx, "x1", source);
            let current = inst(word);
            ctx.processing(&current).unwrap();
            assert_eq!(current.borrow().instruction_type(), kind);
            assert_eq!(value(&mut ctx, "x2"), expected);
        }
    }
}

#[test]
fn symbolic_packet_field_load_extract_extend_store_runs_without_bindings() {
    let mut ctx = context();
    let input = 0x123456789abc80efu64;
    let mut memory = MemoryAccess::new(0x1000, 8).unwrap();
    ctx.write_memory(&memory, &input.into(), false).unwrap();
    ctx.symbolize_memory(&mut memory, "packet".into()).unwrap();
    ctx.set_memory_taint(&memory, true).unwrap();
    write(&mut ctx, "x11", 0x1000);
    write(&mut ctx, "x2", 0x1122334455667788);
    let mut program = block(&[
        0xf9400161,
        field_word(468, true, 8, 8),
        0x93401c42,
        0xf9000562,
    ]);
    ctx.processing_block(&mut program, 0x4000).unwrap();
    let expected = ((0x80u8 as i8) as i64) as u64;
    let mut output = MemoryAccess::new(0x1008, 8).unwrap();
    assert_eq!(ctx.read_memory(&output, false).unwrap(), expected.into());
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
    assert_eq!(value(&mut ctx, "pc"), 0x4010);
}

#[test]
fn packet_reassembly_preserves_unrelated_destination_fields() {
    let mut ctx = context();
    let source = 0xaabbccddeeff1234u64;
    let previous = 0x8877665544332211u64;
    write(&mut ctx, "x1", source);
    write(&mut ctx, "x0", previous);
    write(&mut ctx, "x11", 0x1000);
    let input = ctx.register("x1").unwrap();
    ctx.symbolize_register(&input, "wire field".into()).unwrap();
    ctx.set_register_taint(&input, true).unwrap();
    let insert = (field_word(469, true, 16, 8) & !0x3ff) | (2 << 5);
    let mut program = block(&[field_word(468, true, 8, 8), insert, 0xf9000160]);
    ctx.processing_block(&mut program, 0x4000).unwrap();
    let expected = (previous & !(255 << 16)) | (((source >> 8) & 255) << 16);
    let mut output = MemoryAccess::new(0x1000, 8).unwrap();
    assert_eq!(ctx.read_memory(&output, false).unwrap(), expected.into());
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
}

#[test]
fn insertion_reads_source_before_destination_and_full_overwrite_retains_taint_union() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0xabcdef);
    let dst = ctx.register("x2").unwrap();
    ctx.set_register_taint(&dst, true).unwrap();
    let reads = Rc::new(RefCell::new(Vec::new()));
    let trace = reads.clone();
    ctx.on_register_read(CallbackId(1), move |_, reg| {
        trace.borrow_mut().push(reg.get_name());
        Ok(())
    });
    let current = inst(field_word(470, true, 0, 64));
    ctx.processing(&current).unwrap();
    assert_eq!(*reads.borrow(), ["x1", "x2"]);
    assert_eq!(value(&mut ctx, "x2"), 0xabcdef);
    assert!(tainted(&ctx, "x2"));
    assert!(current.borrow().immediates().is_empty());
}

#[test]
fn publication_replacement_and_live_source_taint_feed_destination() {
    let mut ctx = context();
    let first = std::cell::Cell::new(false);
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, root| {
        let root = root.ok_or("missing field root")?;
        if !first.replace(true) {
            let source = owner.register("x1")?;
            owner.set_register_taint(&source, true)?;
            return Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                42u32.into(),
                root.bitvector_size(),
            )?));
        }
        Ok(Some(root.clone()))
    });
    ctx.processing(&inst(field_word(468, true, 8, 8))).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 42);
    assert!(tainted(&ctx, "x2"));
}

#[test]
fn pc_failure_preserves_field_publication_and_taint() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0x1280);
    let source = ctx.register("x1").unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    ctx.on_register_write(CallbackId(1), |_, reg, _| {
        if reg.get_name() == "pc" {
            Err("stop-field-pc".into())
        } else {
            Ok(())
        }
    });
    let current = inst(field_word(468, true, 8, 8));
    assert_eq!(ctx.processing(&current).unwrap_err(), "stop-field-pc");
    assert_eq!(value(&mut ctx, "x2"), 0x12);
    assert!(tainted(&ctx, "x2"));
    assert_eq!(current.borrow().expressions().len(), 1);
}

#[test]
fn scoped_prepared_field_blocks_share_source_destination_aliases() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0x80ff);
    let mut program = block(&[field_word(468, true, 8, 8), 0x93401c42]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    let prepared = RefCell::new(program);
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        owner
            .build_semantics_block(&mut prepared.borrow_mut())
            .map(|_| ())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert_eq!(value(&mut ctx, "x2"), (-128i64) as u64);
    assert_eq!(value(&mut ctx, "pc"), 0x4008);
}

#[test]
fn native_invalid_field_sum_fails_before_reads_and_malformed_shape_keeps_effects() {
    let mut ctx = context();
    let current = inst(field_word(468, true, 8, 8));
    ctx.processing(&current).unwrap();
    let previous = current.borrow().expressions().len();
    current.borrow_mut().operands_mut().pop();
    assert!(
        ctx.build_semantics(&current)
            .unwrap_err()
            .contains("malformed integer operands")
    );
    assert_eq!(current.borrow().expressions().len(), previous);

    ctx.disassemble(&mut current.borrow_mut()).unwrap();
    current.borrow_mut().operands_mut()[2] =
        OperandWrapper::from_immediate(&Immediate::new(63, 8).unwrap());
    let reads = Rc::new(RefCell::new(0));
    let counter = reads.clone();
    ctx.on_register_read(CallbackId(1), move |_, _| {
        *counter.borrow_mut() += 1;
        Ok(())
    });
    assert_eq!(
        ctx.build_semantics(&current).unwrap_err(),
        "AArch64Semantics::ubfx_s(): Invalid lsb and width."
    );
    assert_eq!(*reads.borrow(), 0);
    assert!(current.borrow().expressions().is_empty());
}
