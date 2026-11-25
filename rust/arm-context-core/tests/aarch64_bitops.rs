//! Binding-free bit manipulation programs, numeric boundaries and publication failures.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{AstContext, BasicBlock, Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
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

#[test]
fn a_symbolic_load_mix_rotate_mask_store_program_runs_without_bindings() {
    let mut ctx = context();
    let input = 0x123456789abcdef0u64;
    let key = 0xfedcba9876543210u64;
    let memory = MemoryAccess::new(0x1000, 8).unwrap();
    ctx.write_memory(&memory, &input.into(), false).unwrap();
    write(&mut ctx, "x11", 0x1000);
    write(&mut ctx, "x1", key);
    let key_register = ctx.register("x1").unwrap();
    ctx.symbolize_register(&key_register, "key".into()).unwrap();
    ctx.set_register_taint(&key_register, true).unwrap();
    let mut program = block(&[0xf9400160, 0xca010002, 0x93c21c42, 0x92401c42, 0xf9000562]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    let mut output = MemoryAccess::new(0x1008, 8).unwrap();
    assert_eq!(
        ctx.read_memory(&output, false).unwrap(),
        (((input ^ key).rotate_right(7)) & 255).into()
    );
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
    assert_eq!(value(&mut ctx, "pc"), 0x4014);
}

#[test]
fn logical_flags_drive_both_paths_of_a_public_program() {
    for (input, expected) in [(0, u64::MAX), (5, 5u64.reverse_bits())] {
        let mut ctx = context();
        ctx.set_mode(Mode::PcTrackingSymbolic, false);
        write(&mut ctx, "pc", 0x4000);
        write(&mut ctx, "x0", input);
        write(&mut ctx, "x1", input);
        write(&mut ctx, "x11", 0x1000);
        let source = ctx.register("x1").unwrap();
        ctx.symbolize_register(&source, "condition".into()).unwrap();
        for _ in 0..4 {
            let address = value(&mut ctx, "pc");
            let words: &[u32] = match address {
                0x4000 => &[0xea000022, 0x540000e0],
                0x4008 => &[0xdac00042, 0x14000009],
                0x4020 => &[0xaa2103e2, 0x14000003],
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
        assert_eq!(value(&mut ctx, "pc"), 0x4034);
        assert!(
            !ctx.symbolic_registry()
                .unwrap()
                .path_manager()
                .paths()
                .is_empty()
        );
    }
}

#[test]
fn logical_results_and_flag_clearing_match_independent_integer_operations() {
    for wide in [false, true] {
        let mask = if wide { u64::MAX } else { u32::MAX.into() };
        let a = 0x80000000deadbeefu64 & mask;
        let b = 0xf0f0f0f012345678u64 & mask;
        for (base, expected, flags) in [
            (0x0a000022, a & b, false),
            (0x6a000022, a & b, true),
            (0x0a200022, a & !b, false),
            (0x6a200022, a & !b, true),
            (0x2a000022, a | b, false),
            (0x2a200022, a | !b, false),
            (0x4a000022, a ^ b, false),
            (0x4a200022, !(a ^ b), false),
        ] {
            let mut ctx = context();
            write(&mut ctx, "x1", a);
            write(&mut ctx, "x0", b);
            write(&mut ctx, "c", 1);
            write(&mut ctx, "v", 1);
            ctx.processing(&inst(base | (u32::from(wide) << 31)))
                .unwrap();
            assert_eq!(value(&mut ctx, "x2"), expected & mask);
            assert_eq!(value(&mut ctx, "c"), u64::from(!flags));
            assert_eq!(value(&mut ctx, "v"), u64::from(!flags));
            if flags {
                assert_eq!(value(&mut ctx, "z"), u64::from(expected & mask == 0));
                assert_eq!(
                    value(&mut ctx, "n"),
                    (expected >> if wide { 63 } else { 31 }) & 1
                );
            }
        }
    }
}

#[test]
fn variable_shifts_and_rotations_mask_boundary_counts_for_both_widths() {
    for wide in [false, true] {
        for count in [0, 1, 31, 32, 33, 63, 64, 65, 255, u64::MAX] {
            let input = 0x8000000080000041u64;
            let amount = (count % if wide { 64 } else { 32 }) as u32;
            let expected = if wide {
                [
                    input.wrapping_shl(amount),
                    input.wrapping_shr(amount),
                    ((input as i64) >> amount) as u64,
                    input.rotate_right(amount),
                ]
            } else {
                let input = input as u32;
                [
                    u64::from(input.wrapping_shl(amount)),
                    u64::from(input.wrapping_shr(amount)),
                    u64::from(((input as i32) >> amount) as u32),
                    u64::from(input.rotate_right(amount)),
                ]
            };
            for (base, expected) in [0x1ac02022, 0x1ac02422, 0x1ac02822, 0x1ac02c22]
                .into_iter()
                .zip(expected)
            {
                let mut ctx = context();
                write(&mut ctx, "x1", input);
                write(&mut ctx, "x0", count);
                ctx.processing(&inst(base | (u32::from(wide) << 31)))
                    .unwrap();
                assert_eq!(
                    value(&mut ctx, "x2"),
                    expected,
                    "wide={wide}, count={count}, opcode={base:x}"
                );
            }
        }
    }
}

#[test]
fn unary_transforms_cover_zero_sign_boundaries_and_byte_order() {
    for wide in [false, true] {
        for input in [
            0,
            1,
            0x80000000,
            0x8000000000000000,
            0x0123456789abcdef,
            u64::MAX,
        ] {
            let (number, width) = if wide {
                (input, 64)
            } else {
                (input & u64::from(u32::MAX), 32)
            };
            let leading = if wide {
                number.leading_zeros()
            } else {
                (number as u32).leading_zeros()
            };
            let signed = if wide {
                (number as i64)
                    .leading_ones()
                    .max((number as i64).leading_zeros())
                    - 1
            } else {
                (number as i32)
                    .leading_ones()
                    .max((number as i32).leading_zeros())
                    - 1
            };
            let reverse = if wide {
                number.reverse_bits()
            } else {
                u64::from((number as u32).reverse_bits())
            };
            let swap = if wide {
                number.swap_bytes()
            } else {
                u64::from((number as u32).swap_bytes())
            };
            let rev16 = ((number & 0x00ff00ff00ff00ff) << 8) | ((number & 0xff00ff00ff00ff00) >> 8);
            for (base, expected) in [
                (0x5ac01022, u64::from(leading)),
                (0x5ac01422, u64::from(signed)),
                (0x5ac00022, reverse),
                (if wide { 0x5ac00c22 } else { 0x5ac00822 }, swap),
                (0x5ac00422, rev16),
            ] {
                let mut ctx = context();
                write(&mut ctx, "x1", number);
                ctx.processing(&inst(base | (u32::from(wide) << 31)))
                    .unwrap();
                assert_eq!(
                    value(&mut ctx, "x2"),
                    expected,
                    "width={width}, input={input:x}, opcode={base:x}"
                );
            }
        }
    }
    let mut ctx = context();
    write(&mut ctx, "x1", 0x0123456789abcdef);
    ctx.processing(&inst(0xdac00822)).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 0x67452301efcdab89);
}

#[test]
fn extr_uses_both_inputs_without_recording_the_offset_as_an_immediate_read() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0x0123456789abcdef);
    write(&mut ctx, "x0", 0xfedcba9876543210);
    let current = inst(0x93c01c22);
    ctx.processing(&current).unwrap();
    assert_eq!(
        value(&mut ctx, "x2"),
        ((0x0123456789abcdefu128 << 64 | 0xfedcba9876543210u128) >> 7) as u64
    );
    assert!(current.borrow().immediates().is_empty());
    assert_eq!(current.borrow().reads().len(), 2);
}

#[test]
fn symbolic_rotation_counts_follow_the_selected_ast_policy() {
    for symbolic in [false, true] {
        let mut ctx = context();
        ctx.set_mode(Mode::SymbolizeIndexRotation, symbolic);
        write(&mut ctx, "x1", 0x0123456789abcdef);
        write(&mut ctx, "x0", 65);
        let count = ctx.register("x0").unwrap();
        ctx.symbolize_register(&count, "rotation-count".into())
            .unwrap();
        ctx.set_register_taint(&count, true).unwrap();
        ctx.processing(&inst(0x9ac02c22)).unwrap();
        assert_eq!(value(&mut ctx, "x2"), 0x0123456789abcdefu64.rotate_right(1));
        let result = ctx
            .symbolic_register(&ctx.register("x2").unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(result.root().unwrap().is_symbolized(), symbolic);
        assert!(result.is_tainted());
    }
}

#[test]
fn flag_publication_order_and_taint_use_the_returned_destination_expression() {
    let mut ctx = context();
    write(&mut ctx, "x0", 1);
    write(&mut ctx, "x1", 1);
    let fired = Rc::new(Cell::new(false));
    let first = fired.clone();
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, node| {
        let node = node.ok_or("missing simplification root")?;
        if !first.replace(true) {
            let input = owner.register("x1")?;
            owner.set_register_taint(&input, true)?;
            return Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                0u32.into(),
                node.bitvector_size(),
            )?));
        }
        Ok(Some(node.clone()))
    });
    let writes = Rc::new(RefCell::new(Vec::new()));
    let trace = writes.clone();
    ctx.on_register_write(CallbackId(2), move |_, register, _| {
        trace.borrow_mut().push(register.get_name());
        Ok(())
    });
    ctx.processing(&inst(0xea000022)).unwrap();
    assert_eq!(*writes.borrow(), ["x2", "c", "n", "v", "z", "pc"]);
    assert_eq!(value(&mut ctx, "z"), 1);
    for name in ["x2", "n", "z"] {
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register(name).unwrap())
        );
    }
    for name in ["c", "v", "pc"] {
        assert!(
            !ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register(name).unwrap())
        );
    }
}

#[test]
fn pc_write_failure_preserves_published_result_and_its_taint() {
    let mut ctx = context();
    write(&mut ctx, "x1", 7);
    write(&mut ctx, "x0", 3);
    let input = ctx.register("x1").unwrap();
    ctx.set_register_taint(&input, true).unwrap();
    ctx.on_register_write(CallbackId(1), |_, register, _| {
        if register.get_name() == "pc" {
            Err("stop-bitops-pc".into())
        } else {
            Ok(())
        }
    });
    let current = inst(0xca000022);
    assert_eq!(ctx.processing(&current).unwrap_err(), "stop-bitops-pc");
    assert_eq!(value(&mut ctx, "x2"), 4);
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x2").unwrap())
    );
    assert_eq!(current.borrow().expressions().len(), 1);
}

#[test]
fn callback_scoped_prepared_block_execution_uses_the_same_owner() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0x0123456789abcdef);
    let mut program = block(&[0xdac00c22, 0xaa2203e2]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    let program = RefCell::new(program);
    ctx.on_register_read(CallbackId(1), move |owner, _| {
        owner
            .build_semantics_block(&mut program.borrow_mut())
            .map(|_| ())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert_eq!(value(&mut ctx, "x2"), !0x0123456789abcdefu64.swap_bytes());
    assert_eq!(value(&mut ctx, "pc"), 0x4008);
}

#[test]
fn callbacks_that_remove_source_operands_return_a_safe_error() {
    let mut ctx = context();
    let current = inst(0xca000022);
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

#[test]
fn malformed_prepared_extr_is_rejected_before_clearing_previous_effects() {
    let mut ctx = context();
    let current = inst(0xca000022);
    ctx.processing(&current).unwrap();
    let count = current.borrow().expressions().len();
    current.borrow_mut().set_instruction_type(73);
    assert!(ctx.build_semantics(&current).is_err());
    assert_eq!(current.borrow().expressions().len(), count);
}

#[test]
fn zero_register_destination_stays_zero_and_does_not_taint_pc() {
    let mut ctx = context();
    write(&mut ctx, "x1", u64::MAX);
    let input = ctx.register("x1").unwrap();
    ctx.set_register_taint(&input, true).unwrap();
    ctx.processing(&inst(0xca00003f)).unwrap();
    assert_eq!(value(&mut ctx, "xzr"), 0);
    assert_eq!(value(&mut ctx, "pc"), 0x4004);
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("pc").unwrap())
    );
}
