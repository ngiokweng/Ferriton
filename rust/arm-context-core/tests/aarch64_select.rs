//! Binding-free conditional-selection workloads and independent native edge contracts.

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

fn tainted(ctx: &ArmContext, name: &str) -> bool {
    ctx.taint_engine()
        .unwrap()
        .is_register_tainted(&ctx.register(name).unwrap())
}

fn condition(code: u32, flags: u64) -> bool {
    let [n, z, c, v] = [1, 2, 4, 8].map(|mask| flags & mask != 0);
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

#[test]
fn all_conditions_match_boolean_truth_tables_for_both_widths() {
    for wide in [false, true] {
        let mask = if wide { u64::MAX } else { u32::MAX.into() };
        for code in 0..16 {
            for flags in 0..16 {
                for (base, otherwise) in [
                    (0x1a800022, 9),
                    (0x1a800422, 10),
                    (0x5a800022, !9u64),
                    (0x5a800422, 9u64.wrapping_neg()),
                ] {
                    let mut ctx = context();
                    write(&mut ctx, "x1", 7);
                    write(&mut ctx, "x0", 9);
                    for (index, name) in ["n", "z", "c", "v"].iter().enumerate() {
                        write(&mut ctx, name, (flags >> index) & 1);
                    }
                    let current = inst(base | (u32::from(wide) << 31) | (code << 12));
                    ctx.processing(&current).unwrap();
                    assert_eq!(
                        value(&mut ctx, "x2"),
                        if condition(code, flags) {
                            7
                        } else {
                            otherwise & mask
                        }
                    );
                    for (index, name) in ["n", "z", "c", "v"].iter().enumerate() {
                        assert_eq!(value(&mut ctx, name), (flags >> index) & 1);
                    }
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

#[test]
fn aliases_match_wrapping_values_and_width_rules() {
    for wide in [false, true] {
        let mask = if wide { u64::MAX } else { u32::MAX.into() };
        for input in [0, 1, 0x80000000, u64::MAX] {
            for z in [0, 1] {
                for (base, yes, no) in [
                    (0x1a810422, input.wrapping_add(1), input),
                    (0x5a810022, !input, input),
                    (0x5a810422, input.wrapping_neg(), input),
                    (0x1a9f07e2, 1, 0),
                    (0x5a9f03e2, mask, 0),
                ] {
                    let mut ctx = context();
                    write(&mut ctx, "x1", input);
                    write(&mut ctx, "z", z);
                    ctx.processing(&inst(base | (u32::from(wide) << 31)))
                        .unwrap();
                    assert_eq!(
                        value(&mut ctx, "x2"),
                        (if z == 0 { yes } else { no }) & mask
                    );
                }
            }
        }
    }
}

#[test]
fn native_taint_policies_distinguish_flags_sources_and_previous_destination() {
    for wide in [false, true] {
        for bits in 0..8 {
            for (base, expected) in [
                (0x1a800022, bits & 1 != 0),
                (0x1a800422, bits & 1 != 0),
                (0x5a800022, bits & 1 != 0),
                (0x5a800422, bits & 1 != 0),
                (0x1a810422, bits & 2 != 0),
                (0x1a9f07e2, bits & 2 != 0),
                (0x5a9f03e2, bits & 2 != 0),
                (0x5a810022, bits & 5 != 0),
                (0x5a810422, bits & 5 != 0),
            ] {
                let mut ctx = context();
                for (name, enabled) in [
                    ("x1", bits & 1 != 0),
                    ("z", bits & 2 != 0),
                    ("x2", bits & 4 != 0),
                ] {
                    let reg = ctx.register(name).unwrap();
                    ctx.set_register_taint(&reg, enabled).unwrap();
                }
                ctx.processing(&inst(base | (u32::from(wide) << 31)))
                    .unwrap();
                assert_eq!(
                    tainted(&ctx, "x2"),
                    expected,
                    "opcode={base:x}, taint={bits}"
                );
            }
        }
    }
}

#[test]
fn symbolic_signed_max_and_unsigned_min_store_without_branch_paths() {
    for (select, a, b, expected) in [
        (0x9a80c022, u64::MAX, 3, 3u64),
        (0x9a80c022, 9, 3, 9),
        (0x9a803022, u64::MAX, 3, 3),
        (0x9a803022, 1, 3, 1),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x1", a);
        write(&mut ctx, "x0", b);
        write(&mut ctx, "x11", 0x1000);
        let source = ctx.register("x1").unwrap();
        ctx.symbolize_register(&source, "input".into()).unwrap();
        ctx.set_register_taint(&source, true).unwrap();
        ctx.processing_block(&mut block(&[0xeb00003f, select, 0xf9000162]), 0x4000)
            .unwrap();
        let mut output = MemoryAccess::new(0x1000, 8).unwrap();
        assert_eq!(ctx.read_memory(&output, false).unwrap(), expected.into());
        assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
        assert!(
            ctx.symbolic_registry()
                .unwrap()
                .path_manager()
                .paths()
                .is_empty()
        );
    }
}

#[test]
fn flag_only_symbolization_changes_the_ast_without_changing_csel_taint() {
    let mut ctx = context();
    let flag = ctx.register("z").unwrap();
    ctx.symbolize_register(&flag, "flag".into()).unwrap();
    ctx.set_register_taint(&flag, true).unwrap();
    write(&mut ctx, "x1", 7);
    write(&mut ctx, "x0", 9);
    ctx.processing(&inst(0x9a800022)).unwrap();
    let expression = ctx
        .symbolic_register(&ctx.register("x2").unwrap())
        .unwrap()
        .unwrap();
    assert!(expression.root().unwrap().is_symbolized());
    assert!(!expression.is_tainted());
    assert!(!tainted(&ctx, "x2"));
}

#[test]
fn cneg_reads_twice_before_flags_and_can_observe_changed_source() {
    let mut ctx = context();
    write(&mut ctx, "z", 1);
    let reads = Rc::new(RefCell::new(Vec::new()));
    let trace = reads.clone();
    let count = Cell::new(0u32);
    ctx.on_register_read(CallbackId(1), move |owner, register| {
        trace.borrow_mut().push(register.get_name());
        if register.get_name() == "x1" {
            count.set(count.get() + 1);
            owner.write_register(
                register,
                &if count.get() == 1 { 3u32 } else { 7u32 }.into(),
                false,
            )?;
        }
        Ok(())
    });
    ctx.processing(&inst(0xda810422)).unwrap();
    assert_eq!(*reads.borrow(), ["x1", "x1", "z"]);
    assert_eq!(value(&mut ctx, "x2"), 7);
}

#[test]
fn publication_callbacks_feed_live_flag_taint_and_replacement_roots() {
    let mut ctx = context();
    let first = Cell::new(false);
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, root| {
        let root = root.ok_or("missing root")?;
        if !first.replace(true) {
            let flag = owner.register("z")?;
            owner.set_register_taint(&flag, true)?;
            return Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                42u32.into(),
                root.bitvector_size(),
            )?));
        }
        Ok(Some(root.clone()))
    });
    ctx.processing(&inst(0x9a810422)).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 42);
    assert!(tainted(&ctx, "x2"));
}

#[test]
fn destination_and_pc_failures_preserve_completed_publication_stages() {
    for stop in ["x2", "pc"] {
        let mut ctx = context();
        write(&mut ctx, "x1", 7);
        write(&mut ctx, "z", 1);
        let source = ctx.register("x1").unwrap();
        ctx.set_register_taint(&source, true).unwrap();
        ctx.on_register_write(CallbackId(1), move |_, register, _| {
            if register.get_name() == stop {
                Err("stop-select".into())
            } else {
                Ok(())
            }
        });
        let current = inst(0x9a800022);
        assert_eq!(ctx.processing(&current).unwrap_err(), "stop-select");
        assert_eq!(
            current.borrow().expressions().len(),
            usize::from(stop == "pc")
        );
        assert_eq!(tainted(&ctx, "x2"), stop == "pc");
        assert_eq!(value(&mut ctx, "pc"), 0);
    }
}

#[test]
fn source_failure_keeps_previous_pc_and_stops_before_publication() {
    let mut ctx = context();
    write(&mut ctx, "pc", 0x1234);
    ctx.on_register_read(CallbackId(1), |_, _| Err("stop-input".into()));
    let current = inst(0x9a800022);
    assert_eq!(ctx.processing(&current).unwrap_err(), "stop-input");
    assert!(current.borrow().expressions().is_empty());
    assert_eq!(value(&mut ctx, "pc"), 0x1234);
}

#[test]
fn scoped_prepared_blocks_share_destination_aliases() {
    let mut ctx = context();
    write(&mut ctx, "x1", 7);
    write(&mut ctx, "z", 0);
    let mut program = block(&[0x9a810421, 0xda810022]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    let program = RefCell::new(program);
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        owner
            .build_semantics_block(&mut program.borrow_mut())
            .map(|_| ())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert_eq!(value(&mut ctx, "x1"), 8);
    assert_eq!(value(&mut ctx, "x2"), !8u64);
}

#[test]
fn malformed_prepared_operands_preserve_old_effects_and_borrows_are_safe() {
    let mut ctx = context();
    let current = inst(0x9a800022);
    ctx.processing(&current).unwrap();
    let count = current.borrow().expressions().len();
    current.borrow_mut().operands_mut().pop();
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
fn zero_register_and_callback_removed_operands_are_safe() {
    let mut ctx = context();
    ctx.processing(&inst(0x9a80003f)).unwrap();
    assert_eq!(value(&mut ctx, "xzr"), 0);
    let current = inst(0x9a800022);
    ctx.disassemble(&mut current.borrow_mut()).unwrap();
    let target = current.clone();
    ctx.on_register_read(CallbackId(1), move |_, _| {
        target.borrow_mut().operands_mut().clear();
        Ok(())
    });
    assert!(ctx.build_semantics(&current).is_err());
}
