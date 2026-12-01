//! Base A64 and modified-immediate regressions using real encodings and bit models.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault, InstructionHandle};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess, OperandWrapper};
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}
fn instruction(word: u32) -> InstructionHandle {
    Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ))
}
fn write(ctx: &mut ArmContext, name: &str, value: u128) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}
fn value(ctx: &mut ArmContext, name: &str) -> u128 {
    let mut bytes = ctx
        .read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
        .to_bytes_le();
    bytes.resize(16, 0);
    u128::from_le_bytes(bytes.try_into().unwrap())
}
fn run(ctx: &mut ArmContext, word: u32) -> InstructionHandle {
    let instruction = instruction(word);
    assert_eq!(
        ctx.processing(&instruction).unwrap_or_else(|error| panic!(
            "{word:08x}: {error}; {} kind={} ops={:?}",
            instruction.borrow().disassembly(),
            instruction.borrow().instruction_type(),
            instruction
                .borrow()
                .operands()
                .iter()
                .map(|op| (
                    op.kind() as u32,
                    op.register().get_name().to_string(),
                    op.immediate().get_value()
                ))
                .collect::<Vec<_>>()
        )),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
    instruction
}

#[test]
fn modified_immediates_expand_msl_replicate_and_clear_the_unused_vector_half() {
    for (word, element, bits) in [
        (0x4f00c640, 0x12ffu128, 32),
        (0x6f00d640, 0xffed0000, 32),
        (0x4f003640, 0x1200, 32),
        (0x6f00b640, 0xedff, 16),
    ] {
        for wide in [false, true] {
            let mut ctx = context();
            write(
                &mut ctx,
                "v0",
                if word == 0x6f00b640 { u128::MAX } else { 0 },
            );
            let mut expected = 0;
            for lane in 0..if wide { 128 / bits } else { 64 / bits } {
                expected |= element << (lane * bits);
            }
            run(
                &mut ctx,
                (word & !(1 << 30)) | if wide { 1 << 30 } else { 0 },
            );
            assert_eq!(value(&mut ctx, "v0"), expected, "word={word:08x}");
        }
    }
}

#[test]
fn prefetch_hints_and_yield_do_not_publish_loads_stores_or_modify_values() {
    for word in [
        0xf9800960, 0xf89ff173, 0xd503203f, 0xd503209f, 0xd50320bf, 0xd5032fff,
    ] {
        let mut ctx = context();
        write(&mut ctx, "x11", 0x1000);
        write(&mut ctx, "x0", 123);
        let instruction = run(&mut ctx, word);
        assert!(instruction.borrow().loads().is_empty());
        assert!(instruction.borrow().stores().is_empty());
        assert_eq!(value(&mut ctx, "x0"), 123);
        assert_eq!(value(&mut ctx, "pc"), 0x4004);
    }
}

#[test]
fn acquire_release_exclusive_pairs_and_clrex_observe_the_local_monitor() {
    for wide in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "x11", 0x1000);
        ctx.write_memory_area(0x1000, &(0..16).collect::<Vec<u8>>(), false)
            .unwrap();
        let modifier = if wide { 1 << 30 } else { 0 };
        run(&mut ctx, 0x887f8560 | modifier); // LDAXP W0,W1,[X11]
        let bytes = if wide { 16 } else { 8 };
        let access = MemoryAccess::new(0x1000, bytes).unwrap();
        assert!(ctx.is_memory_exclusive(&access).unwrap());
        run(&mut ctx, 0x88228560 | modifier); // STLXP W2,W0,W1,[X11]
        assert_eq!(value(&mut ctx, "x2"), 0);
        assert!(!ctx.is_memory_exclusive(&access).unwrap());
        run(&mut ctx, 0x887f8560 | modifier);
        let distant = MemoryAccess::new(0x9000, 8).unwrap();
        ctx.set_memory_exclusive_tag(&distant, true).unwrap();
        run(&mut ctx, 0xd5033f5f); // CLREX clears every reservation.
        assert!(!ctx.is_memory_exclusive(&access).unwrap());
        assert!(!ctx.is_memory_exclusive(&distant).unwrap());
        run(&mut ctx, 0x88228560 | modifier);
        assert_eq!(value(&mut ctx, "x2"), 1);
    }
}

#[test]
fn raw_bitfield_encodings_follow_the_independent_per_bit_selection_model() {
    let mut ctx = context();
    let a = 0x8fedcba976543210u128;
    let previous = 0x7251fedc89ab6543u128;
    for bits in [32u32, 64] {
        for kind in [17, 265, 399] {
            for r in 0..bits {
                for s in 0..bits {
                    write(&mut ctx, "x0", previous);
                    write(&mut ctx, "x1", a);
                    let dst = ctx.register(if bits == 64 { "x0" } else { "w0" }).unwrap();
                    let src = ctx.register(if bits == 64 { "x1" } else { "w1" }).unwrap();
                    let ins = instruction(0xd3400020);
                    ctx.disassemble(&mut ins.borrow_mut()).unwrap();
                    {
                        let mut ins = ins.borrow_mut();
                        ins.set_instruction_type(kind);
                        ins.operands_mut().clear();
                        ins.operands_mut().extend([
                            OperandWrapper::from_register(&dst),
                            OperandWrapper::from_register(&src),
                            OperandWrapper::from_immediate(&Immediate::new(r.into(), 8).unwrap()),
                            OperandWrapper::from_immediate(&Immediate::new(s.into(), 8).unwrap()),
                        ]);
                    }
                    assert_eq!(ctx.build_semantics(&ins).unwrap(), ExecutionFault::NoFault);
                    let last = (s + bits - r) % bits;
                    let mut expected = 0;
                    for bit in 0..bits {
                        let index = (bit + r) % bits;
                        let on = if bit <= last && index <= s {
                            (a >> index) & 1
                        } else if kind == 17 {
                            (previous >> bit) & 1
                        } else if kind == 265 && bit > last {
                            (a >> s) & 1
                        } else {
                            0
                        };
                        expected |= on << bit;
                    }
                    assert_eq!(
                        value(&mut ctx, "x0"),
                        expected,
                        "kind={kind} bits={bits} r={r} s={s}"
                    );
                }
            }
        }
    }
}
