//! Binding-free arithmetic workloads, independent integer boundaries and partial failures.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, BasicBlock, Instruction, MemoryAccess};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn inst(word: u32) -> InstructionHandle {
    let mut instruction = Instruction::default();
    instruction.set_opcode(&word.to_le_bytes()).unwrap();
    instruction.set_address(0x4000);
    Rc::new(RefCell::new(instruction))
}

fn block(words: &[u32]) -> BasicBlock {
    BasicBlock::from_instructions(
        &words
            .iter()
            .map(|w| inst(*w).borrow().clone())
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

#[test]
fn symbolic_load_accumulate_divide_store_runs_without_bindings() {
    let mut ctx = context();
    let input = ctx.register("x1").unwrap();
    write(&mut ctx, "x1", 17);
    write(&mut ctx, "x3", 5);
    write(&mut ctx, "x11", 0x1000);
    ctx.symbolize_register(&input, "input".into()).unwrap();
    ctx.set_register_taint(&input, true).unwrap();
    let mut program = block(&[
        0xf9000161, 0xf9400160, 0x9b010c02, 0xd2800060, 0x9ac00842, 0xf9000562,
    ]);
    ctx.processing_block(&mut program, 0x4000).unwrap();
    let mut output = MemoryAccess::new(0x1008, 8).unwrap();
    assert_eq!(
        ctx.read_memory(&output, false).unwrap(),
        ((17u32 * 17 + 5) / 3).into()
    );
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
    assert_eq!(value(&mut ctx, "pc"), 0x4018);
}

#[test]
fn carries_borrows_and_flags_match_wider_integer_arithmetic() {
    for wide in [false, true] {
        let width = if wide { 64 } else { 32 };
        let mask = if wide { u64::MAX } else { u32::MAX.into() };
        let sign = 1u64 << (width - 1);
        for (a, b) in [
            (0, 0),
            (1, 1),
            (mask, 0),
            (mask, 1),
            (sign - 1, 0),
            (sign - 1, 1),
            (sign, 1),
            (0, mask),
            (sign, mask),
        ] {
            for carry in [0u64, 1] {
                for (base, subtract, negate) in [
                    (0x3a000022, false, false),
                    (0x7a000022, true, false),
                    (0x7a0103e2, true, true),
                ] {
                    let mut ctx = context();
                    write(&mut ctx, "x1", if negate { b } else { a });
                    write(&mut ctx, "x0", b);
                    write(&mut ctx, "c", carry);
                    ctx.processing(&inst(base | (u32::from(wide) << 31)))
                        .unwrap();
                    let a = if negate { 0 } else { a };
                    let signed = |v: u64| {
                        if v & sign == 0 {
                            v as i128
                        } else {
                            v as i128 - (1i128 << width)
                        }
                    };
                    let full = if subtract {
                        signed(a) - signed(b) - i128::from(1 - carry)
                    } else {
                        signed(a) + signed(b) + i128::from(carry)
                    };
                    let expected = full as u64 & mask;
                    let c = if subtract {
                        u128::from(a) >= u128::from(b) + u128::from(1 - carry)
                    } else {
                        u128::from(a) + u128::from(b) + u128::from(carry) > u128::from(mask)
                    };
                    assert_eq!(value(&mut ctx, "x2"), expected);
                    assert_eq!(value(&mut ctx, "c"), u64::from(c));
                    assert_eq!(value(&mut ctx, "z"), u64::from(expected == 0));
                    assert_eq!(value(&mut ctx, "n"), u64::from(expected & sign != 0));
                    assert_eq!(
                        value(&mut ctx, "v"),
                        u64::from(full < -(sign as i128) || full >= sign as i128)
                    );
                }
            }
        }
    }
}

#[test]
fn carry_only_symbolization_and_taint_reach_the_result_and_flags() {
    let mut ctx = context();
    write(&mut ctx, "x1", u64::MAX);
    write(&mut ctx, "x0", 0);
    write(&mut ctx, "c", 1);
    let carry = ctx.register("c").unwrap();
    ctx.symbolize_register(&carry, "carry".into()).unwrap();
    ctx.set_register_taint(&carry, true).unwrap();
    let current = inst(0xba000022);
    ctx.processing(&current).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 0);
    assert_eq!(value(&mut ctx, "c"), 1);
    for name in ["x2", "c", "n", "v", "z"] {
        let register = ctx.register(name).unwrap();
        assert!(
            ctx.symbolic_register(&register)
                .unwrap()
                .unwrap()
                .root()
                .unwrap()
                .is_symbolized()
        );
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&register));
    }
    assert_eq!(current.borrow().reads().len(), 3);
}

#[test]
fn multiplication_aliases_match_independent_full_width_products() {
    let inputs = [
        (0u64, 3u64),
        (1, u64::MAX),
        (0x80000000, 0xffffffff),
        (0x8000000000000000, u64::MAX),
        (u64::MAX, u64::MAX),
        (0xfedcba9876543210, 0x123456789abcdef0),
    ];
    for (a, b) in inputs {
        let acc = 0xdeadbeef01234567u64;
        for wide in [false, true] {
            let mask = if wide { u64::MAX } else { u32::MAX.into() };
            let product = (a & mask).wrapping_mul(b & mask);
            for (base, expected) in [
                (0x1b007c22, product),
                (0x1b00fc22, product.wrapping_neg()),
                (0x1b000c22, acc.wrapping_add(product)),
                (0x1b008c22, acc.wrapping_sub(product)),
            ] {
                let mut ctx = context();
                write(&mut ctx, "x1", a);
                write(&mut ctx, "x0", b);
                write(&mut ctx, "x3", acc);
                ctx.processing(&inst(base | (u32::from(wide) << 31)))
                    .unwrap();
                assert_eq!(value(&mut ctx, "x2"), expected & mask);
            }
        }
        let signed_long = ((a as i32 as i64) * (b as i32 as i64)) as u64;
        let unsigned_long = u64::from(a as u32) * u64::from(b as u32);
        let signed_high = (((a as i64 as i128) * (b as i64 as i128)) >> 64) as u64;
        let unsigned_high = ((u128::from(a) * u128::from(b)) >> 64) as u64;
        for (base, expected) in [
            (0x9b207c22, signed_long),
            (0x9b20fc22, signed_long.wrapping_neg()),
            (0x9b200c22, acc.wrapping_add(signed_long)),
            (0x9b208c22, acc.wrapping_sub(signed_long)),
            (0x9ba07c22, unsigned_long),
            (0x9ba0fc22, unsigned_long.wrapping_neg()),
            (0x9ba00c22, acc.wrapping_add(unsigned_long)),
            (0x9ba08c22, acc.wrapping_sub(unsigned_long)),
            (0x9b407c22, signed_high),
            (0x9bc07c22, unsigned_high),
        ] {
            let mut ctx = context();
            write(&mut ctx, "x1", a);
            write(&mut ctx, "x0", b);
            write(&mut ctx, "x3", acc);
            ctx.processing(&inst(base)).unwrap();
            assert_eq!(
                value(&mut ctx, "x2"),
                expected,
                "opcode={base:x}, a={a:x}, b={b:x}"
            );
        }
    }
}

#[test]
fn signed_and_unsigned_division_cover_zero_overflow_and_rounding() {
    for wide in [false, true] {
        let width = if wide { 64 } else { 32 };
        let mask = if wide { u64::MAX } else { u32::MAX.into() };
        let sign = 1u64 << (width - 1);
        for (a, b) in [
            (0, 0),
            (sign, mask),
            (mask - 7, 3),
            (7, mask - 2),
            (mask - 7, mask - 2),
            (sign, 0),
            (mask, sign),
        ] {
            for signed in [false, true] {
                let convert = |v: u64| {
                    if v & sign == 0 {
                        v as i128
                    } else {
                        v as i128 - (1i128 << width)
                    }
                };
                let expected = if b == 0 {
                    0
                } else if signed {
                    (convert(a) / convert(b)) as u64 & mask
                } else {
                    a / b
                };
                let mut ctx = context();
                write(&mut ctx, "x1", a);
                write(&mut ctx, "x0", b);
                write(&mut ctx, "c", 1);
                write(&mut ctx, "v", 1);
                ctx.processing(&inst(
                    (if signed { 0x1ac00c22 } else { 0x1ac00822 }) | (u32::from(wide) << 31),
                ))
                .unwrap();
                assert_eq!(value(&mut ctx, "x2"), expected);
                assert_eq!(value(&mut ctx, "c"), 1);
                assert_eq!(value(&mut ctx, "v"), 1);
            }
        }
    }
}

#[test]
fn two_word_add_and_subtract_propagate_carry_and_borrow() {
    for (words, expected) in [
        ([0xba000022, 0x9a1f0063], 1),
        ([0xfa000022, 0xda1f0063], u64::MAX),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x1", if expected == 1 { u64::MAX } else { 0 });
        write(&mut ctx, "x0", 1);
        write(&mut ctx, "c", u64::from(expected != 1));
        ctx.processing_block(&mut block(&words), 0x4000).unwrap();
        assert_eq!(value(&mut ctx, "x3"), expected);
        assert_eq!(value(&mut ctx, "pc"), 0x4008);
    }
}

#[test]
fn carry_flags_drive_both_branches_of_a_public_program() {
    for (a, b, expected) in [(2u64, 3u64, u64::MAX - 5), (u64::MAX, 2, 1)] {
        let mut ctx = context();
        write(&mut ctx, "x1", a);
        write(&mut ctx, "x0", b);
        write(&mut ctx, "x3", 3);
        write(&mut ctx, "x11", 0x1000);
        write(&mut ctx, "pc", 0x4000);
        for _ in 0..4 {
            let address = value(&mut ctx, "pc");
            let words: &[u32] = match address {
                0x4000 => &[0xba000022, 0x540000e2],
                0x4008 => &[0x9b00fc22, 0x14000009],
                0x4020 => &[0x9b000c22, 0x14000003],
                0x4030 => &[0xf9000162],
                _ => break,
            };
            ctx.processing_block(&mut block(words), address).unwrap();
        }
        assert_eq!(
            ctx.read_memory(&MemoryAccess::new(0x1000, 8).unwrap(), false)
                .unwrap(),
            expected.into()
        );
    }
}

#[test]
fn replacement_expression_and_live_source_taint_feed_all_flags() {
    let mut ctx = context();
    write(&mut ctx, "x1", 1);
    write(&mut ctx, "x0", 1);
    let first = Rc::new(Cell::new(false));
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, root| {
        let root = root.ok_or("missing root")?;
        if !first.replace(true) {
            let input = owner.register("c")?;
            owner.set_register_taint(&input, true)?;
            return Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                0u32.into(),
                root.bitvector_size(),
            )?));
        }
        Ok(Some(root.clone()))
    });
    let writes = Rc::new(RefCell::new(Vec::new()));
    let trace = writes.clone();
    ctx.on_register_write(CallbackId(2), move |_, register, _| {
        trace.borrow_mut().push(register.get_name());
        Ok(())
    });
    ctx.processing(&inst(0xba000022)).unwrap();
    assert_eq!(*writes.borrow(), ["x2", "c", "n", "v", "z", "pc"]);
    assert_eq!(value(&mut ctx, "z"), 1);
    for name in ["x2", "c", "n", "v", "z"] {
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register(name).unwrap())
        );
    }
}

#[test]
fn flag_write_failure_keeps_completed_destination_and_earlier_flag() {
    let mut ctx = context();
    write(&mut ctx, "x1", u64::MAX);
    write(&mut ctx, "x0", 1);
    write(&mut ctx, "pc", 0x1234);
    let source = ctx.register("x1").unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    let writes = Rc::new(RefCell::new(Vec::new()));
    let trace = writes.clone();
    ctx.on_register_write(CallbackId(1), move |_, register, _| {
        trace.borrow_mut().push(register.get_name());
        if register.get_name() == "n" {
            Err("stop-negative".into())
        } else {
            Ok(())
        }
    });
    let current = inst(0xba000022);
    assert_eq!(ctx.processing(&current).unwrap_err(), "stop-negative");
    assert_eq!(*writes.borrow(), ["x2", "c", "n"]);
    assert_eq!(value(&mut ctx, "x2"), 0);
    assert_eq!(value(&mut ctx, "c"), 1);
    assert_eq!(value(&mut ctx, "pc"), 0x1234);
    assert_eq!(current.borrow().expressions().len(), 2);
}

#[test]
fn destination_and_pc_failures_retain_their_distinct_partial_states() {
    for destination in [true, false] {
        let mut ctx = context();
        write(&mut ctx, "x1", 7);
        write(&mut ctx, "x0", 3);
        let input = ctx.register("x1").unwrap();
        ctx.set_register_taint(&input, true).unwrap();
        ctx.on_register_write(CallbackId(1), move |_, register, _| {
            if register.get_name() == if destination { "x2" } else { "pc" } {
                Err("stop-arithmetic".into())
            } else {
                Ok(())
            }
        });
        let current = inst(0x9b007c22);
        assert_eq!(ctx.processing(&current).unwrap_err(), "stop-arithmetic");
        assert_eq!(
            current.borrow().expressions().len(),
            usize::from(!destination)
        );
        assert_eq!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register("x2").unwrap()),
            !destination
        );
        if !destination {
            assert_eq!(value(&mut ctx, "x2"), 21);
        }
    }
}

#[test]
fn scoped_prepared_execution_shares_the_owner_and_source_aliases() {
    let mut ctx = context();
    write(&mut ctx, "x1", 7);
    write(&mut ctx, "x0", 3);
    let mut program = block(&[0x9b007c21, 0x9ac00c22]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    let program = RefCell::new(program);
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        owner
            .build_semantics_block(&mut program.borrow_mut())
            .map(|_| ())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert_eq!(value(&mut ctx, "x1"), 21);
    assert_eq!(value(&mut ctx, "x2"), 7);
}

#[test]
fn malformed_long_operands_preserve_previous_effects_and_borrow_errors_are_safe() {
    let mut ctx = context();
    let current = inst(0x9b007c22);
    ctx.processing(&current).unwrap();
    let count = current.borrow().expressions().len();
    current.borrow_mut().set_instruction_type(302);
    assert!(
        ctx.build_semantics(&current)
            .unwrap_err()
            .contains("Unsupported or malformed integer operands")
    );
    assert_eq!(current.borrow().expressions().len(), count);
    let held = current.borrow_mut();
    assert!(ctx.build_semantics(&current).is_err());
    drop(held);
}

#[test]
fn zero_destination_and_callback_removed_operands_remain_safe() {
    let mut ctx = context();
    write(&mut ctx, "x1", u64::MAX);
    write(&mut ctx, "x0", 3);
    ctx.processing(&inst(0x9b007c3f)).unwrap();
    assert_eq!(value(&mut ctx, "xzr"), 0);
    let current = inst(0x9b007c22);
    ctx.disassemble(&mut current.borrow_mut()).unwrap();
    let target = current.clone();
    ctx.on_register_read(CallbackId(1), move |_, _| {
        target.borrow_mut().operands_mut().clear();
        Ok(())
    });
    assert!(
        ctx.build_semantics(&current)
            .unwrap_err()
            .contains("Unsupported or malformed integer operands")
    );
}
