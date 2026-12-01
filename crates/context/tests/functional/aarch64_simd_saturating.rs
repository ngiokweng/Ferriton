//! Saturation boundaries and cumulative flags checked independently of the AST builders.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{Instruction, OperandWrapper};
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx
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
fn run(ctx: &mut ArmContext, word: u32) {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap(),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
}

#[test]
fn signed_unsigned_add_sub_and_mixed_accumulators_saturate_and_set_sticky_qc() {
    for (base, sign, sub, mixed) in [
        (0x4e220c20, true, false, false),
        (0x4e222c20, true, true, false),
        (0x6e220c20, false, false, false),
        (0x6e222c20, false, true, false),
        (0x4e203820, true, false, true),
        (0x6e203820, false, false, true),
    ] {
        for size in 0..=2 {
            let bits = 8 << size;
            let mask = (1u128 << bits) - 1;
            let min = if sign { -(1i128 << (bits - 1)) } else { 0 };
            let max = if sign {
                (1i128 << (bits - 1)) - 1
            } else {
                mask as i128
            };
            let sign_value = |x: u128| ((x << (128 - bits)) as i128) >> (128 - bits);
            for (a, b) in [
                (mask, mask),
                (0, mask),
                (1, mask),
                (1u128 << (bits - 1), 1u128 << (bits - 1)),
                ((1u128 << (bits - 1)) - 1, 1),
            ] {
                let (left, right) = if mixed {
                    (
                        if sign { sign_value(a) } else { a as i128 },
                        if sign { b as i128 } else { sign_value(b) },
                    )
                } else {
                    (
                        if sign { sign_value(a) } else { a as i128 },
                        if sign { sign_value(b) } else { b as i128 },
                    )
                };
                let full = if sub { left - right } else { left + right };
                let clipped = full.clamp(min, max);
                let mut ctx = context();
                write(&mut ctx, "fpsr", 0x11);
                write(&mut ctx, "v0", if mixed { a } else { u128::MAX });
                write(&mut ctx, "v1", if mixed { b } else { a });
                write(&mut ctx, "v2", b);
                run(&mut ctx, base | (size << 22));
                assert_eq!(
                    value(&mut ctx, "v0") & mask,
                    (clipped as u128) & mask,
                    "base={base:x} bits={bits} a={a} b={b}"
                );
                assert_eq!(
                    value(&mut ctx, "fpsr") & (1 << 27),
                    if clipped == full { 0 } else { 1 << 27 }
                );
                assert_eq!(value(&mut ctx, "fpsr") & 0x11, 0x11);
                if clipped != full {
                    write(&mut ctx, "v0", 0);
                    write(&mut ctx, "v1", 0);
                    write(&mut ctx, "v2", 0);
                    run(&mut ctx, base | (size << 22));
                    assert_eq!(value(&mut ctx, "fpsr") & (1 << 27), 1 << 27);
                }
            }
        }
    }
}

#[test]
fn saturating_narrowing_preserves_or_clears_the_correct_destination_half() {
    let source = [0x7f, 0x80, 0xffff, 0xff80, 0xff7f, 0x100, 0, 0x7fff];
    let packed = source
        .iter()
        .enumerate()
        .fold(0, |v, (i, x)| v | (*x as u128) << (i * 16));
    for (base, unsigned_input, unsigned_output) in [
        (0x0e214820, false, false),
        (0x2e212820, false, true),
        (0x2e214820, true, true),
    ] {
        for upper in [false, true] {
            let mut ctx = context();
            write(&mut ctx, "v0", u128::MAX);
            write(&mut ctx, "v1", packed);
            run(&mut ctx, base | if upper { 1 << 30 } else { 0 });
            let mut expected = if upper { u64::MAX as u128 } else { 0 };
            for (i, &raw) in source.iter().enumerate() {
                let n = if unsigned_input {
                    raw
                } else {
                    raw as i16 as i32
                };
                let clipped = if unsigned_output {
                    n.clamp(0, 255)
                } else {
                    n.clamp(-128, 127)
                };
                expected |= (clipped as u8 as u128) << (i * 8 + if upper { 64 } else { 0 });
            }
            assert_eq!(value(&mut ctx, "v0"), expected);
            assert_eq!(value(&mut ctx, "fpsr"), 1 << 27);
        }
    }
}

#[test]
fn minimum_signed_absolute_and_doubling_multiply_do_not_wrap_before_saturation() {
    for (word, source, b, expected) in [
        (0x4e207820, 0x80, 0, 0x7f),
        (0x6e207820, 0x80, 0, 0x7f),
        (0x0e62d020, 0x8000, 0x8000, 0x7fffffff),
        (0x4e62b420, 0x8000, 0x8000, 0x7fff),
        (0x6e62b420, 0x8000, 0x8000, 0x7fff),
        (0x6e62b420, 0x4000, 1, 1),
    ] {
        let mut ctx = context();
        write(&mut ctx, "v0", u128::MAX);
        write(&mut ctx, "v1", source);
        write(&mut ctx, "v2", b);
        run(&mut ctx, word);
        assert_eq!(value(&mut ctx, "v0"), expected);
        assert_eq!(
            value(&mut ctx, "fpsr"),
            if source == 0x4000 { 0 } else { 1 << 27 }
        );
    }
}

#[test]
fn saturation_and_qc_reevaluate_when_symbolic_inputs_change() {
    let mut ctx = context();
    write(&mut ctx, "v1", 126);
    write(&mut ctx, "v2", 1);
    let source = ctx.register("v1").unwrap();
    let variable = ctx.symbolize_register(&source, "sat".into()).unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    run(&mut ctx, 0x4e220c20);
    let result = ctx.register_ast(&ctx.register("v0").unwrap()).unwrap();
    let qc = ctx.register_ast(&ctx.register("fpsr").unwrap()).unwrap();
    assert_eq!(result.evaluate(), 127u32.into());
    assert_eq!(qc.evaluate(), 0u32.into());
    ctx.set_concrete_register_variable(&variable, 127u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 127u32.into());
    assert_eq!(qc.evaluate(), (1u32 << 27).into());
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("fpsr").unwrap())
    );
}

#[test]
fn scalar_and_upper_indexed_doubling_multiply_accumulates_use_the_selected_element() {
    let mut ctx = context();
    write(&mut ctx, "v0", u128::MAX);
    write(&mut ctx, "v1", 3);
    write(&mut ctx, "v2", 5u128 << 48);
    run(&mut ctx, 0x5f723020); // SQDMLAL S0,H1,V2.H[3], accumulator -1.
    assert_eq!(value(&mut ctx, "v0"), 29);
    assert_eq!(value(&mut ctx, "fpsr"), 0);
    write(&mut ctx, "v0", 0x00000001_00000001_00000001_00000001);
    write(&mut ctx, "v1", 0x00040003_00020001_7fff8000_ffff0000);
    run(&mut ctx, 0x4f723020); // SQDMLAL2 V0.4S,V1.8H,V2.H[3].
    assert_eq!(value(&mut ctx, "v0"), 0x00000029_0000001f_00000015_0000000b);
    assert_eq!(value(&mut ctx, "fpsr"), 0);
}

#[test]
fn malformed_saturating_shapes_preserve_previous_effects() {
    for word in [0x4e220c20u32, 0x0e214820, 0x4f723020, 0x5f723020] {
        let mut ctx = context();
        let instruction = Rc::new(RefCell::new(
            Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
        ));
        assert_eq!(
            ctx.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        let previous = instruction.borrow().expressions().len();
        let mut source = instruction.borrow().operands()[1].register().clone();
        source.properties_mut().set_vas_type(12).unwrap();
        instruction.borrow_mut().operands_mut()[1] = OperandWrapper::from_register(&source);
        assert!(ctx.build_semantics(&instruction).is_err(), "word={word:x}");
        assert_eq!(instruction.borrow().expressions().len(), previous);
    }
}

#[test]
fn a_callback_removing_saturating_sources_returns_a_safe_error() {
    let mut ctx = context();
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &0x4e220c20u32.to_le_bytes()).unwrap(),
    ));
    let observed = instruction.clone();
    ctx.on_register_read(CallbackId(72), move |_, _| {
        observed.borrow_mut().operands_mut().clear();
        Ok(())
    });
    assert!(ctx.processing(&instruction).is_err());
    assert_eq!(value(&mut ctx, "fpsr"), 0);
}
