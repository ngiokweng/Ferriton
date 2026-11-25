//! Binding-free conditional-comparison programs and independent native edge contracts.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, BasicBlock, Instruction, print_node};
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
}

fn inst(word: u32) -> InstructionHandle {
    let mut i = Instruction::default();
    i.set_opcode(&word.to_le_bytes()).unwrap();
    i.set_address(0x4000);
    Rc::new(RefCell::new(i))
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

fn flags(ctx: &mut ArmContext) -> u64 {
    [("n", 3), ("z", 2), ("c", 1), ("v", 0)]
        .iter()
        .map(|(name, bit)| value(ctx, name) << bit)
        .sum()
}

fn set_flags(ctx: &mut ArmContext, flags: u64) {
    for (name, bit) in [("n", 3), ("z", 2), ("c", 1), ("v", 0)] {
        write(ctx, name, (flags >> bit) & 1);
    }
}

fn condition(code: u32, flags: u64) -> bool {
    let [n, z, c, v] = [8, 4, 2, 1].map(|mask| flags & mask != 0);
    match code {
        0 => z,
        1 => !z,
        2 => c,
        3 => !c,
        4 => n,
        5 => !n,
        6 => v,
        7 => !v,
        8 => c && !z,
        9 => !c || z,
        10 => n == v,
        11 => n != v,
        12 => !z && n == v,
        13 => z || n != v,
        _ => true,
    }
}

fn arithmetic(a: u64, b: u64, wide: bool, sub: bool) -> u64 {
    let width = if wide { 64 } else { 32 };
    let mask = (1u128 << width) - 1;
    let sign = 1u128 << (width - 1);
    let (a, b) = (u128::from(a) & mask, u128::from(b) & mask);
    let r = if sub { a.wrapping_sub(b) } else { a + b } & mask;
    let carry = if sub { a >= b } else { a + b > mask };
    let overflow = (if sub { a ^ b } else { !(a ^ b) }) & (a ^ r) & sign != 0;
    (u64::from(r & sign != 0) << 3)
        | (u64::from(r == 0) << 2)
        | (u64::from(carry) << 1)
        | u64::from(overflow)
}

#[test]
fn every_condition_and_fallback_matches_the_independent_boolean_model() {
    for wide in [false, true] {
        for sub in [false, true] {
            for immediate in [false, true] {
                let base = (if sub { 0x7a400020 } else { 0x3a400020 }) | (u32::from(wide) << 31);
                let operand = if immediate { (1 << 16) | (1 << 11) } else { 0 };
                for code in 0..16 {
                    for incoming in 0..16 {
                        for fallback in 0..16 {
                            let mut ctx = context();
                            write(&mut ctx, "x0", 1);
                            set_flags(&mut ctx, incoming);
                            let current = inst(base | operand | (code << 12) | fallback);
                            ctx.processing(&current).unwrap();
                            assert_eq!(
                                flags(&mut ctx),
                                if condition(code, incoming) {
                                    arithmetic(0, 1, wide, sub)
                                } else {
                                    fallback.into()
                                }
                            );
                            assert!(!current.borrow().is_condition_taken());
                            assert!(
                                ctx.symbolic_registry()
                                    .unwrap()
                                    .path_manager()
                                    .paths()
                                    .is_empty()
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn arithmetic_edges_match_fixed_width_carry_overflow_and_zero() {
    for wide in [false, true] {
        for sub in [false, true] {
            for (a, b) in [
                (0, 0),
                (0, 1),
                (1, 1),
                (u64::MAX, 1),
                (0x7fffffff, 1),
                (0x80000000, 1),
                (0x7fffffffffffffff, 1),
                (0x8000000000000000, u64::MAX),
            ] {
                let mut ctx = context();
                write(&mut ctx, "x1", a);
                write(&mut ctx, "x0", b);
                let current =
                    inst((if sub { 0x7a40e020 } else { 0x3a40e020 }) | (u32::from(wide) << 31));
                ctx.processing(&current).unwrap();
                assert_eq!(flags(&mut ctx), arithmetic(a, b, wide, sub));
                assert_eq!(value(&mut ctx, "x1"), a);
                assert_eq!(value(&mut ctx, "x0"), b);
            }
        }
    }
}

#[test]
fn one_condition_snapshot_survives_a_carry_write_that_changes_hi() {
    let mut ctx = context();
    write(&mut ctx, "x0", 1);
    write(&mut ctx, "c", 1);
    let current = inst(0xfa408020);
    ctx.processing(&current).unwrap();
    assert_eq!(flags(&mut ctx), 8);
    let roots = current
        .borrow()
        .expressions()
        .iter()
        .map(|e| print_node(&e.root().unwrap()).unwrap())
        .collect::<Vec<_>>();
    assert!(roots[1].contains("(ite (= (ite "));
}

#[test]
fn source_reads_precede_condition_and_flags_publish_before_pc() {
    let mut ctx = context();
    let reads = Rc::new(RefCell::new(Vec::new()));
    let writes = Rc::new(RefCell::new(Vec::new()));
    let seen = reads.clone();
    ctx.on_register_read(CallbackId(1), move |_, r| {
        seen.borrow_mut().push(r.get_name());
        Ok(())
    });
    let seen = writes.clone();
    ctx.on_register_write(CallbackId(2), move |_, r, _| {
        seen.borrow_mut().push(r.get_name());
        Ok(())
    });
    ctx.processing(&inst(0xfa408020)).unwrap();
    assert_eq!(*reads.borrow(), ["x1", "x0", "c", "z"]);
    assert_eq!(*writes.borrow(), ["c", "n", "v", "z", "pc"]);
}

#[test]
fn false_fallback_retains_source_taint_but_ignores_condition_taint() {
    for sub in [false, true] {
        for bits in 0..8 {
            let mut ctx = context();
            for (name, enabled) in [
                ("x1", bits & 1 != 0),
                ("x0", bits & 2 != 0),
                ("z", bits & 4 != 0),
            ] {
                let reg = ctx.register(name).unwrap();
                ctx.set_register_taint(&reg, enabled).unwrap();
            }
            let current = inst(if sub { 0xfa40002f } else { 0xba40002f });
            ctx.processing(&current).unwrap();
            assert_eq!(flags(&mut ctx), 15);
            for name in ["c", "n", "v", "z"] {
                assert_eq!(
                    ctx.taint_engine()
                        .unwrap()
                        .is_register_tainted(&ctx.register(name).unwrap()),
                    bits & 3 != 0
                );
            }
            assert_eq!(
                current.borrow().expressions()[0].is_tainted(),
                bits & 3 != 0
            );
        }
    }
}

#[test]
fn flag_only_symbolic_condition_reaches_outputs_without_taint_or_paths() {
    let mut ctx = context();
    let z = ctx.register("z").unwrap();
    ctx.symbolize_register(&z, "incoming-z".into()).unwrap();
    let current = inst(0xfa40002f);
    ctx.processing(&current).unwrap();
    for name in ["c", "n", "v", "z"] {
        let expression = ctx
            .symbolic_register(&ctx.register(name).unwrap())
            .unwrap()
            .unwrap();
        assert!(expression.root().unwrap().is_symbolized());
        assert!(!expression.is_tainted());
    }
    assert!(!current.borrow().is_condition_taken());
}

#[test]
fn temporary_simplification_can_change_incoming_flags_before_the_snapshot() {
    let mut ctx = context();
    write(&mut ctx, "x1", 1);
    let fired = Rc::new(std::cell::Cell::new(false));
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, node| {
        if !fired.replace(true) {
            let z = owner.register("z")?;
            owner.write_register(&z, &1u32.into(), false)?;
        }
        Ok(node.cloned())
    });
    ctx.processing(&inst(0xfa40002f)).unwrap();
    assert_eq!(flags(&mut ctx), 2);
}

#[test]
fn replaced_volatile_root_is_the_source_of_later_flag_references() {
    let mut ctx = context();
    write(&mut ctx, "x0", 1);
    let fired = Rc::new(RefCell::new(false));
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, node| {
        let node = node.ok_or("missing root")?;
        if !*fired.borrow() {
            *fired.borrow_mut() = true;
            Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                1u32.into(),
                node.bitvector_size(),
            )?))
        } else {
            Ok(Some(node.clone()))
        }
    });
    let current = inst(0xfa40e020);
    ctx.processing(&current).unwrap();
    assert_eq!(value(&mut ctx, "n"), 0);
    assert_eq!(value(&mut ctx, "z"), 0);
    assert_eq!(
        current.borrow().expressions()[0].root().unwrap().evaluate(),
        1u32.into()
    );
}

#[test]
fn a_flag_write_error_retains_the_temporary_and_prior_carry() {
    let mut ctx = context();
    ctx.on_register_write(CallbackId(1), |_, r, _| {
        if r.get_name() == "n" {
            Err("negative-stop".into())
        } else {
            Ok(())
        }
    });
    let current = inst(0xfa40e020);
    assert_eq!(ctx.processing(&current).unwrap_err(), "negative-stop");
    assert_eq!(value(&mut ctx, "c"), 1);
    assert_eq!(value(&mut ctx, "pc"), 0);
    assert_eq!(current.borrow().expressions().len(), 2);
    assert!(
        ctx.symbolic_register(&ctx.register("n").unwrap())
            .unwrap()
            .is_some()
    );
}

#[test]
fn compare_chain_selects_and_stores_using_public_block_and_prepared_apis() {
    for prepared in [false, true] {
        for input in [0, 3, 7, u64::MAX] {
            let mut ctx = context();
            write(&mut ctx, "x0", input);
            write(&mut ctx, "x1", input);
            write(&mut ctx, "x11", 0x1000);
            let source = ctx.register("x1").unwrap();
            ctx.symbolize_register(&source, "input".into()).unwrap();
            let mut program = block(&[0xeb00003f, 0xfa430820, 0x9a9f17e2, 0xf9000162]);
            if prepared {
                ctx.disassemble_block(&mut program, 0x4000).unwrap();
                ctx.build_semantics_block(&mut program).unwrap();
            } else {
                ctx.processing_block(&mut program, 0x4000).unwrap();
            }
            assert_eq!(value(&mut ctx, "x2"), u64::from(input == 3));
            assert_eq!(
                ctx.read_memory_area(0x1000, 8, false).unwrap()[0],
                u8::from(input == 3)
            );
            assert!(
                ctx.symbolic_register(&ctx.register("x2").unwrap())
                    .unwrap()
                    .unwrap()
                    .root()
                    .unwrap()
                    .is_symbolized()
            );
        }
    }
}

#[test]
fn scoped_blocks_execute_the_same_conditional_comparison_workload() {
    let mut ctx = context();
    write(&mut ctx, "x1", 3);
    write(&mut ctx, "x0", 3);
    write(&mut ctx, "x11", 0x1000);
    ctx.on_register_read(CallbackId(1), |owner, _| {
        let mut program = block(&[0xeb00003f, 0xfa430820, 0x9a9f17e2, 0xf9000162]);
        owner.processing_block(&mut program, 0x4000)?;
        Ok(())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 1);
}

#[test]
fn malformed_prepared_shapes_and_live_borrows_keep_explicit_errors() {
    let mut ctx = context();
    let current = inst(0xfa400020);
    current.borrow_mut().set_instruction_type(37);
    assert!(
        ctx.build_semantics(&current)
            .unwrap_err()
            .contains("malformed integer operands")
    );
    assert!(current.borrow().expressions().is_empty());
    let borrow = current.borrow_mut();
    assert!(ctx.processing(&current).unwrap_err().contains("borrow"));
    drop(borrow);
}
