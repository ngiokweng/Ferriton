//! Tagged pointer arithmetic checked against Arm's 2026-03 exclusion-walk pseudocode.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    ctx
}

fn write(ctx: &mut ArmContext, name: &str, value: u64) {
    let register = ctx.register(name).unwrap();
    ctx.write_register(&register, &value.into(), false).unwrap();
}

fn read(ctx: &mut ArmContext, name: &str) -> u64 {
    let register = ctx.register(name).unwrap();
    ctx.read_register(&register, false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}

fn process(ctx: &mut ArmContext, word: u32) {
    let mut instruction = Instruction::default();
    instruction.set_opcode(&word.to_le_bytes()).unwrap();
    instruction.set_address(0x1000);
    assert_eq!(
        ctx.processing(&Rc::new(RefCell::new(instruction))).unwrap(),
        ExecutionFault::NoFault
    );
}

fn choose(mut start: u8, offset: u8, exclude: u16) -> u8 {
    if exclude == u16::MAX {
        return 0;
    }
    if offset == 0 {
        while exclude & (1u16 << start) != 0 {
            start = (start + 1) & 15;
        }
    }
    for _ in 0..offset {
        start = (start + 1) & 15;
        while exclude & (1u16 << start) != 0 {
            start = (start + 1) & 15;
        }
    }
    start
}

#[test]
fn addg_and_subg_keep_address_arithmetic_distinct_from_tag_selection() {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", 1 << 43);
    write(&mut ctx, "gcr_el1", 0b1110);
    write(&mut ctx, "x1", 0xa000000000001000);
    write(&mut ctx, "nzcv", 0xa0000000);
    process(&mut ctx, 0x91830420);
    assert_eq!(read(&mut ctx, "x0"), 0xa400000000001030);
    process(&mut ctx, 0xd1820420);
    assert_eq!(read(&mut ctx, "x0"), 0xa400000000000fe0);
    assert_eq!(read(&mut ctx, "nzcv"), 0xa0000000);
    for (word, expected) in [
        (0x91bf3fff, 0xa4000000000013f0),
        (0xd1bf3fff, 0xa400000000000c10),
    ] {
        write(&mut ctx, "sp", 0xa500000000001000);
        write(&mut ctx, "gcr_el1", 0);
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "sp"), expected);
    }
}

#[test]
fn symbolic_exclusion_walk_covers_every_tag_and_offset_with_sparse_masks() {
    let mut masks = vec![0u16, u16::MAX, 0xaaaa, 0x5555, 0xff00, 0x00ff, 0x8181];
    for bit in 0..16 {
        masks.extend([1u16 << bit, !(1u16 << bit)]);
    }
    for offset in 0..16 {
        let mut ctx = context();
        write(&mut ctx, "sctlr_el1", 1 << 43);
        let source = ctx.register("x1").unwrap();
        let mask = ctx.register("gcr_el1").unwrap();
        let start_variable = ctx.symbolize_register(&source, "start".into()).unwrap();
        let exclude_variable = ctx.symbolize_register(&mask, "excluded".into()).unwrap();
        process(&mut ctx, 0x91830020 | (u32::from(offset) << 10));
        let result = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
        assert!(result.is_symbolized());
        for start in 0..16 {
            let pointer = 0xa000000000001000u64 | (u64::from(start) << 56);
            ctx.set_concrete_variable_value(&start_variable, pointer.into())
                .unwrap();
            for &exclude in &masks {
                ctx.set_concrete_variable_value(&exclude_variable, exclude.into())
                    .unwrap();
                let expected =
                    0xa000000000001030u64 | (u64::from(choose(start, offset, exclude)) << 56);
                assert_eq!(
                    result.evaluate(),
                    expected.into(),
                    "{start}/{offset}/{exclude:04x}"
                );
            }
        }
    }
}

#[test]
fn disabled_allocation_tags_become_zero_and_ignore_exclusion_taint() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0xaf00000000001000);
    let mask = ctx.register("gcr_el1").unwrap();
    ctx.symbolize_register(&mask, "mask".into()).unwrap();
    ctx.set_register_taint(&mask, true).unwrap();
    process(&mut ctx, 0x91833c20);
    assert_eq!(read(&mut ctx, "x0"), 0xa000000000001030);
    let dst = ctx.register("x0").unwrap();
    assert!(!ctx.register_ast(&dst).unwrap().is_symbolized());
    assert!(!ctx.taint_engine().unwrap().is_register_tainted(&dst));
    write(&mut ctx, "sctlr_el1", 1 << 43);
    process(&mut ctx, 0x91833c20);
    assert!(ctx.register_ast(&dst).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
}

#[test]
fn tag_enable_and_carry_across_tag_fields_remain_symbolic() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0xaffffffffffffff0);
    write(&mut ctx, "gcr_el1", 0xfffe);
    let control = ctx.register("sctlr_el1").unwrap();
    let variable = ctx
        .symbolize_register(&control, "tag-enable".into())
        .unwrap();
    ctx.set_register_taint(&control, true).unwrap();
    process(&mut ctx, 0x91830420);
    let dst = ctx.register("x0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    assert_eq!(result.evaluate(), 0xb000000000000020u64.into());
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
    ctx.set_concrete_variable_value(&variable, (1u64 << 43).into())
        .unwrap();
    assert_eq!(result.evaluate(), 0xb000000000000020u64.into());
    write(&mut ctx, "gcr_el1", 0xff7f);
    process(&mut ctx, 0x91830420);
    assert_eq!(read(&mut ctx, "x0"), 0xb700000000000020);
    let result = ctx.register_ast(&dst).unwrap();
    ctx.set_concrete_variable_value(&variable, 0u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0xb000000000000020u64.into());
}

#[test]
fn gcr_system_register_roundtrip_publishes_exclusions_and_reserved_zero_bits() {
    let mut ctx = context();
    write(&mut ctx, "x2", u64::MAX);
    let src = ctx.register("x2").unwrap();
    let variable = ctx
        .symbolize_register(&src, "exclusion-control".into())
        .unwrap();
    ctx.set_register_taint(&src, true).unwrap();
    process(&mut ctx, 0xd51810c2);
    assert_eq!(read(&mut ctx, "gcr_el1"), 0x1ffff);
    process(&mut ctx, 0xd53810c2);
    assert_eq!(read(&mut ctx, "x2"), 0x1ffff);
    let result = ctx.register_ast(&src).unwrap();
    ctx.set_concrete_variable_value(&variable, 0xdeadbeef01015555u64.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0x15555u32.into());
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&src));
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("gcr_el1").unwrap())
    );
}

fn advance_seed(mut seed: u16) -> (u16, u8) {
    let mut offset = 0;
    for bit in 0..4 {
        let feedback = ((seed >> 5) ^ (seed >> 3) ^ (seed >> 2) ^ seed) & 1;
        seed = (seed >> 1) | (feedback << 15);
        offset |= (feedback as u8) << bit;
    }
    (seed, offset)
}

#[test]
fn irg_advances_seed_and_combines_explicit_and_system_exclusions() {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", 1 << 43);
    write(&mut ctx, "gcr_el1", 0xaaaa);
    write(&mut ctx, "x2", 0x0123456789ab0101);
    write(&mut ctx, "x1", 0xabcdef0123456789);
    write(&mut ctx, "nzcv", 0xf0000000);
    let mut seed = 0xdead;
    let mut start = 13;
    write(
        &mut ctx,
        "rgsr_el1",
        (u64::from(seed) << 8) | u64::from(start),
    );
    for _ in 0..40 {
        let (next, offset) = advance_seed(seed);
        let tag = choose(start, offset, 0xabab);
        process(&mut ctx, 0x9ac21020);
        assert_eq!(
            read(&mut ctx, "x0"),
            0xa0cdef0123456789 | (u64::from(tag) << 56)
        );
        assert_eq!(
            read(&mut ctx, "rgsr_el1"),
            (u64::from(next) << 8) | u64::from(tag)
        );
        assert_eq!(read(&mut ctx, "nzcv"), 0xf0000000);
        seed = next;
        start = tag;
    }
    write(&mut ctx, "sp", 0xaf00000000001000);
    write(&mut ctx, "rgsr_el1", 3);
    write(&mut ctx, "gcr_el1", 0xfff7);
    process(&mut ctx, 0x9adf13ff);
    assert_eq!(read(&mut ctx, "sp"), 0xa300000000001000);
    assert_eq!(read(&mut ctx, "rgsr_el1"), 3);
    write(&mut ctx, "gcr_el1", 0xffff);
    write(&mut ctx, "rgsr_el1", 0x12340f);
    let (seed, _) = advance_seed(0x1234);
    process(&mut ctx, 0x9adf13ff);
    assert_eq!(read(&mut ctx, "sp"), 0xa000000000001000);
    assert_eq!(read(&mut ctx, "rgsr_el1"), u64::from(seed) << 8);
}

#[test]
fn irg_symbolic_seed_mask_and_tag_recompute_without_reexecution() {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", 1 << 43);
    write(&mut ctx, "x1", 0xabcdef0123456789);
    write(&mut ctx, "x2", 0x101);
    let seed = ctx
        .symbolize_register(&ctx.register("rgsr_el1").unwrap(), "seed".into())
        .unwrap();
    let mask = ctx
        .symbolize_register(&ctx.register("gcr_el1").unwrap(), "exclude".into())
        .unwrap();
    process(&mut ctx, 0x9ac21020);
    let result = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
    let state = ctx
        .register_ast(&ctx.register("rgsr_el1").unwrap())
        .unwrap();
    for initial in (0..=u16::MAX).step_by(257) {
        let start = (initial & 15) as u8;
        ctx.set_concrete_variable_value(
            &seed,
            ((u64::from(initial) << 8) | u64::from(start)).into(),
        )
        .unwrap();
        for exclude in [0u16, 0xaaaa, 0x5555, 0xff7f, 0xffff] {
            ctx.set_concrete_variable_value(&mask, u64::from(exclude).into())
                .unwrap();
            let (next, offset) = advance_seed(initial);
            let tag = choose(start, offset, exclude | 0x101);
            assert_eq!(
                result.evaluate(),
                (0xa0cdef0123456789u64 | (u64::from(tag) << 56)).into()
            );
            assert_eq!(
                state.evaluate(),
                ((u64::from(next) << 8) | u64::from(tag)).into()
            );
        }
    }
}

#[test]
fn irg_disabled_mode_ignores_random_state_and_exclusion_dependencies() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0xabcdef0123456789);
    write(&mut ctx, "gcr_el1", 1 << 16);
    for name in ["x2", "gcr_el1", "rgsr_el1"] {
        let register = ctx.register(name).unwrap();
        ctx.symbolize_register(&register, name.into()).unwrap();
        ctx.set_register_taint(&register, true).unwrap();
    }
    let old_state = ctx
        .symbolic_register(&ctx.register("rgsr_el1").unwrap())
        .unwrap()
        .map(|expression| expression.id());
    process(&mut ctx, 0x9ac21020);
    let dst = ctx.register("x0").unwrap();
    assert_eq!(read(&mut ctx, "x0"), 0xa0cdef0123456789);
    assert!(!ctx.register_ast(&dst).unwrap().is_symbolized());
    assert!(!ctx.taint_engine().unwrap().is_register_tainted(&dst));
    assert_eq!(
        ctx.symbolic_register(&ctx.register("rgsr_el1").unwrap())
            .unwrap()
            .map(|expression| expression.id()),
        old_state
    );
    assert!(ctx.symbolic_variable_by_name("MTE IRG entropy").is_err());
}

#[test]
fn irg_random_mode_retains_all_allowed_outcomes_and_fresh_entropy() {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", 1 << 43);
    write(&mut ctx, "gcr_el1", 0x1aaaa);
    write(&mut ctx, "rgsr_el1", 0xabcdef);
    write(&mut ctx, "x1", 0xabcdef0123456789);
    write(&mut ctx, "x2", 0x0101);
    let state = ctx
        .symbolic_register(&ctx.register("rgsr_el1").unwrap())
        .unwrap()
        .map(|expression| expression.id());
    process(&mut ctx, 0x9ac21020);
    let first = ctx.symbolic_variable(0).unwrap();
    let result = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
    let mut seen = 0u16;
    for entropy in 0..16 {
        ctx.set_concrete_variable_value(&first, entropy.into())
            .unwrap();
        let expected = choose(entropy, 0, 0xabab);
        seen |= 1 << expected;
        assert_eq!(
            result.evaluate(),
            (0xa0cdef0123456789u64 | (u64::from(expected) << 56)).into()
        );
    }
    assert_eq!(seen, !0xababu16);
    assert_eq!(
        ctx.symbolic_register(&ctx.register("rgsr_el1").unwrap())
            .unwrap()
            .map(|expression| expression.id()),
        state
    );
    process(&mut ctx, 0x9ac21020);
    let second = ctx.symbolic_variable(1).unwrap();
    assert!(!Rc::ptr_eq(&first, &second));
    ctx.set_concrete_variable_value(&first, 4u8.into()).unwrap();
    ctx.set_concrete_variable_value(&second, 14u8.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0xa4cdef0123456789u64.into());
    assert_eq!(
        ctx.register_ast(&ctx.register("x0").unwrap())
            .unwrap()
            .evaluate(),
        0xaecdef0123456789u64.into()
    );
    write(&mut ctx, "gcr_el1", 0x1ffff);
    process(&mut ctx, 0x9ac21020);
    assert_eq!(read(&mut ctx, "x0"), 0xa0cdef0123456789);
    assert!(ctx.symbolic_variable(2).is_err());
}

#[test]
fn irg_symbolic_controls_select_state_updates_and_keep_address_taint_out_of_rgsr() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0xaf00000000001000);
    write(&mut ctx, "rgsr_el1", 0x12340a);
    let control = ctx
        .symbolize_register(&ctx.register("sctlr_el1").unwrap(), "ata".into())
        .unwrap();
    let mode = ctx
        .symbolize_register(&ctx.register("gcr_el1").unwrap(), "rrnd".into())
        .unwrap();
    ctx.set_register_taint(&ctx.register("x1").unwrap(), true)
        .unwrap();
    process(&mut ctx, 0x9ac21020);
    let result = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
    let state = ctx
        .register_ast(&ctx.register("rgsr_el1").unwrap())
        .unwrap();
    let entropy = ctx.symbolic_variable(2).unwrap();
    assert_eq!(state.evaluate(), 0x12340au64.into());
    ctx.set_concrete_variable_value(&control, (1u64 << 43).into())
        .unwrap();
    let (seed, offset) = advance_seed(0x1234);
    let tag = choose(10, offset, 0);
    assert_eq!(
        state.evaluate(),
        ((u64::from(seed) << 8) | u64::from(tag)).into()
    );
    assert_eq!(
        result.evaluate(),
        (0xa000000000001000u64 | (u64::from(tag) << 56)).into()
    );
    ctx.set_concrete_variable_value(&mode, 0x10000u64.into())
        .unwrap();
    ctx.set_concrete_variable_value(&entropy, 7u8.into())
        .unwrap();
    assert_eq!(state.evaluate(), 0x12340au64.into());
    assert_eq!(result.evaluate(), 0xa700000000001000u64.into());
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("rgsr_el1").unwrap())
    );
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x0").unwrap())
    );
}

#[test]
fn rgsr_mrs_msr_keep_only_seed_and_tag_fields() {
    let mut ctx = context();
    write(&mut ctx, "x3", u64::MAX);
    let variable = ctx
        .symbolize_register(&ctx.register("x3").unwrap(), "seed-write".into())
        .unwrap();
    ctx.set_register_taint(&ctx.register("x3").unwrap(), true)
        .unwrap();
    process(&mut ctx, 0xd51810a3);
    assert_eq!(read(&mut ctx, "rgsr_el1"), 0xffff0f);
    process(&mut ctx, 0xd53810a3);
    assert_eq!(read(&mut ctx, "x3"), 0xffff0f);
    let result = ctx.register_ast(&ctx.register("x3").unwrap()).unwrap();
    ctx.set_concrete_variable_value(&variable, 0xdeadbeef12345678u64.into())
        .unwrap();
    assert_eq!(result.evaluate(), 0x345608u64.into());
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("rgsr_el1").unwrap())
    );
}
