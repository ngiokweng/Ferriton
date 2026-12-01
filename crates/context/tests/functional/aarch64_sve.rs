//! Scalable execution tests.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context(vl: u32) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.set_sve_vector_length(vl).unwrap();
    ctx
}
fn write(ctx: &mut ArmContext, name: &str, value: BigUint) {
    ctx.write_register(&ctx.register(name).unwrap(), &value, false)
        .unwrap();
}
fn value(ctx: &mut ArmContext, name: &str) -> BigUint {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
}
fn execute(ctx: &mut ArmContext, word: u32) -> Rc<RefCell<Instruction>> {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap_or_else(|error| panic!(
            "{word:08x} {}: {error}",
            instruction.borrow().disassembly()
        )),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
    instruction
}
fn lanes(vl: u32, bits: u32, mut value: impl FnMut(u32) -> u64) -> BigUint {
    (0..vl / bits).fold(BigUint::from(0u32), |result, lane| {
        result | (BigUint::from(value(lane)) << (lane * bits))
    })
}
fn predicate(vl: u32, bits: u32, mut active: impl FnMut(u32) -> bool) -> BigUint {
    (0..vl / bits).fold(BigUint::from(0u32), |result, lane| {
        result
            | if active(lane) {
                BigUint::from(1u32) << (lane * (bits / 8))
            } else {
                0u32.into()
            }
    })
}

#[test]
fn predicate_construction_while_flags_and_ffr_follow_the_active_vector_length() {
    for vl in [128, 512, 2048] {
        let mut ctx = context(vl);
        execute(&mut ctx, 0x2518e3e0); // PTRUE P0.B
        assert_eq!(
            value(&mut ctx, "p0"),
            (BigUint::from(1u32) << (vl / 8)) - 1u32
        );
        execute(&mut ctx, 0x2599e081); // PTRUES P1.S, VL4
        assert_eq!(value(&mut ctx, "p1"), predicate(vl, 32, |lane| lane < 4));
        write(&mut ctx, "x1", 3u32.into());
        write(&mut ctx, "x2", 6u32.into());
        execute(&mut ctx, 0x25a21420); // WHILELT P0.S, X1, X2
        assert_eq!(value(&mut ctx, "p0"), predicate(vl, 32, |lane| lane < 3));
        assert_eq!(value(&mut ctx, "n"), 1u32.into());
        assert_eq!(value(&mut ctx, "z"), 0u32.into());
        assert_eq!(value(&mut ctx, "c"), 1u32.into());
        assert_eq!(value(&mut ctx, "v"), 0u32.into());
        execute(&mut ctx, 0x252c9000);
        execute(&mut ctx, 0x2519f000);
        assert_eq!(
            value(&mut ctx, "p0"),
            (BigUint::from(1u32) << (vl / 8)) - 1u32
        );
        execute(&mut ctx, 0x2518e402); // PFALSE P2.B
        assert_eq!(value(&mut ctx, "p2"), 0u32.into());
    }
}

#[test]
fn scalable_arithmetic_masks_merge_and_immediates_index_and_counters_scale() {
    for vl in [128, 512, 2048] {
        let mut ctx = context(vl);
        write(
            &mut ctx,
            "z1",
            lanes(vl, 32, |lane| u32::MAX as u64 - u64::from(lane)),
        );
        write(&mut ctx, "z2", lanes(vl, 32, |_| 2));
        execute(&mut ctx, 0x04a20020);
        assert_eq!(
            value(&mut ctx, "z0"),
            lanes(vl, 32, |lane| (u32::MAX - lane).wrapping_add(2) as u64)
        );
        write(&mut ctx, "z0", lanes(vl, 32, |lane| lane as u64));
        write(&mut ctx, "z1", lanes(vl, 32, |_| 11));
        write(&mut ctx, "p0", predicate(vl, 32, |lane| lane % 2 == 0));
        execute(&mut ctx, 0x04800020);
        assert_eq!(
            value(&mut ctx, "z0"),
            lanes(vl, 32, |lane| lane as u64
                + if lane % 2 == 0 { 11 } else { 0 })
        );
        execute(&mut ctx, 0x04a24060);
        assert_eq!(
            value(&mut ctx, "z0"),
            lanes(vl, 32, |lane| 3 + 2 * lane as u64)
        );
        write(&mut ctx, "x1", 0x1234u32.into());
        execute(&mut ctx, 0x05603820);
        assert_eq!(value(&mut ctx, "z0"), lanes(vl, 16, |_| 0x1234));
        write(&mut ctx, "x0", 0u32.into());
        execute(&mut ctx, 0x0430e3e0);
        assert_eq!(value(&mut ctx, "x0"), (vl / 8).into());
        execute(&mut ctx, 0x04a2e000);
        assert_eq!(value(&mut ctx, "x0"), (vl / 32 * 3).into());
        write(&mut ctx, "x1", 0x1000u32.into());
        execute(&mut ctx, 0x042157a0);
        assert_eq!(value(&mut ctx, "x0"), (0x1000 - vl / 8 * 3).into());
    }
}

#[test]
fn symbolic_merging_predicate_and_vector_sources_reevaluate_without_execution() {
    let vl = 512;
    let mut ctx = context(vl);
    write(&mut ctx, "z0", lanes(vl, 32, |_| 7));
    write(&mut ctx, "z1", lanes(vl, 32, |_| 11));
    write(&mut ctx, "p0", predicate(vl, 32, |lane| lane % 2 == 0));
    let source = ctx
        .symbolize_register(&ctx.register("z1").unwrap(), "source".into())
        .unwrap();
    let mask = ctx
        .symbolize_register(&ctx.register("p0").unwrap(), "mask".into())
        .unwrap();
    ctx.set_register_taint(&ctx.register("p0").unwrap(), true)
        .unwrap();
    execute(&mut ctx, 0x04800020);
    let result = ctx.register_ast(&ctx.register("z0").unwrap()).unwrap();
    assert!(result.is_symbolized());
    assert_eq!(
        result.evaluate(),
        lanes(vl, 32, |lane| if lane % 2 == 0 { 18 } else { 7 })
    );
    ctx.set_concrete_register_variable(&source, lanes(vl, 32, |_| 23))
        .unwrap();
    ctx.set_concrete_register_variable(&mask, predicate(vl, 32, |lane| lane % 2 != 0))
        .unwrap();
    assert_eq!(
        result.evaluate(),
        lanes(vl, 32, |lane| if lane % 2 != 0 { 30 } else { 7 })
    );
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("z0").unwrap())
    );
}

#[test]
fn masked_loads_and_stores_skip_inactive_memory_and_zero_extend_each_element() {
    for vl in [128, 512, 2048] {
        let mut ctx = context(vl);
        write(&mut ctx, "x1", 0x1000u32.into());
        let bytes: Vec<u8> = (0..vl / 32).map(|lane| (lane * 7 + 3) as u8).collect();
        ctx.write_memory_area(0x1000, &bytes, false).unwrap();
        write(&mut ctx, "p1", predicate(vl, 32, |lane| lane % 2 == 0));
        let reads = Rc::new(RefCell::new(Vec::new()));
        let captured = reads.clone();
        ctx.on_memory_read(CallbackId(91), move |_, memory| {
            captured.borrow_mut().push(memory.address());
            Ok(())
        });
        execute(&mut ctx, 0xa440a420); // LD1B {Z0.S}, P1/Z, [X1]
        assert_eq!(
            value(&mut ctx, "z0"),
            lanes(vl, 32, |lane| if lane % 2 == 0 {
                bytes[lane as usize] as u64
            } else {
                0
            })
        );
        assert_eq!(reads.borrow().len(), (vl / 32 / 2) as usize);
        write(&mut ctx, "x1", 0x2000u32.into());
        execute(&mut ctx, 0xe4c0e420); // ST1H {Z0.S}, P1, [X1]
        let actual = ctx
            .read_memory_area(0x2000, (vl / 32 * 2) as usize, false)
            .unwrap();
        for lane in 0..vl / 32 {
            assert_eq!(
                actual[lane as usize * 2],
                if lane % 2 == 0 {
                    bytes[lane as usize]
                } else {
                    0
                }
            );
            assert_eq!(actual[lane as usize * 2 + 1], 0);
        }
    }
}

#[test]
fn gather_loads_use_lane_indices_and_replicated_loads_read_once() {
    let vl = 512;
    let mut ctx = context(vl);
    write(&mut ctx, "x1", 0x1000u32.into());
    let input: Vec<u8> = (0..256).map(|i| i as u8).collect();
    ctx.write_memory_area(0x1000, &input, false).unwrap();
    write(&mut ctx, "z2", lanes(vl, 32, |lane| (15 - lane) as u64));
    write(&mut ctx, "p1", predicate(vl, 32, |_| true));
    execute(&mut ctx, 0x85224420);
    assert_eq!(
        value(&mut ctx, "z0"),
        lanes(vl, 32, |lane| u32::from_le_bytes(
            input[(15 - lane) as usize * 4..(16 - lane) as usize * 4]
                .try_into()
                .unwrap()
        ) as u64)
    );
    let reads = Rc::new(RefCell::new(0));
    let captured = reads.clone();
    ctx.on_memory_read(CallbackId(92), move |_, _| {
        *captured.borrow_mut() += 1;
        Ok(())
    });
    execute(&mut ctx, 0x8543c420); // LD1RW {Z0.S}, P1/Z, [X1,#12]
    assert_eq!(
        value(&mut ctx, "z0"),
        lanes(vl, 32, |_| u32::from_le_bytes([12, 13, 14, 15]) as u64)
    );
    assert_eq!(*reads.borrow(), 1);
}

#[test]
fn floating_point_masks_suppress_inactive_exceptions_and_preserve_symbolic_lanes() {
    for vl in [128, 384, 512, 2048] {
        let mut ctx = context(vl);
        write(&mut ctx, "z0", lanes(vl, 32, |_| 1.0f32.to_bits() as u64));
        write(
            &mut ctx,
            "z1",
            lanes(vl, 32, |lane| {
                if lane % 2 == 0 {
                    2.0f32.to_bits() as u64
                } else {
                    0x7f800001
                }
            }),
        );
        write(&mut ctx, "p0", predicate(vl, 32, |lane| lane % 2 == 0));
        let source = ctx.register("z1").unwrap();
        let variable = ctx.symbolize_register(&source, "floats".into()).unwrap();
        ctx.set_register_taint(&source, true).unwrap();
        execute(&mut ctx, 0x65808020);
        assert_eq!(
            value(&mut ctx, "z0"),
            lanes(vl, 32, |lane| if lane % 2 == 0 {
                3.0f32.to_bits() as u64
            } else {
                1.0f32.to_bits() as u64
            })
        );
        assert_eq!(value(&mut ctx, "fpsr"), 0u32.into());
        let dst = ctx.register("z0").unwrap();
        let result = ctx.register_ast(&dst).unwrap();
        ctx.set_concrete_variable_value(&variable, lanes(vl, 32, |_| 4.0f32.to_bits() as u64))
            .unwrap();
        assert_eq!(
            result.evaluate(),
            lanes(vl, 32, |lane| if lane % 2 == 0 {
                5.0f32.to_bits() as u64
            } else {
                1.0f32.to_bits() as u64
            })
        );
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
    }
}

#[test]
fn floating_compare_and_reductions_use_every_active_scalable_lane() {
    for vl in [128, 384, 512, 2048] {
        let mut ctx = context(vl);
        write(&mut ctx, "p0", predicate(vl, 32, |_| true));
        write(&mut ctx, "z1", lanes(vl, 32, |_| 2.0f32.to_bits() as u64));
        write(
            &mut ctx,
            "z2",
            lanes(vl, 32, |lane| {
                if lane % 2 == 0 {
                    2.0f32.to_bits() as u64
                } else {
                    3.0f32.to_bits() as u64
                }
            }),
        );
        execute(&mut ctx, 0x65826021);
        assert_eq!(
            value(&mut ctx, "p1"),
            predicate(vl, 32, |lane| lane % 2 == 0)
        );
        execute(&mut ctx, 0x65802020);
        assert_eq!(value(&mut ctx, "s0"), ((vl / 16) as f32).to_bits().into());
        write(&mut ctx, "s0", 1.0f32.to_bits().into());
        execute(&mut ctx, 0x65982020);
        assert_eq!(
            value(&mut ctx, "s0"),
            ((vl / 16) as f32 + 1.0).to_bits().into()
        );
    }
}
