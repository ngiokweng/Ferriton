//! MOPS Option A programs, independent copy/set references and symbolic trace paths.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess, OperandWrapper};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    ctx
}
fn write(ctx: &mut ArmContext, name: &str, value: u64) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}
fn read(ctx: &mut ArmContext, name: &str) -> BigUint {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
}
fn instruction(ctx: &mut ArmContext, word: u32) -> (ExecutionFault, String) {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    let fault = ctx
        .processing(&instruction)
        .unwrap_or_else(|e| panic!("{word:08x}: {e}"));
    let name = instruction
        .borrow()
        .disassembly()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    (fault, name)
}
fn process(ctx: &mut ArmContext, word: u32) -> String {
    let (fault, name) = instruction(ctx, word);
    assert_eq!(fault, ExecutionFault::NoFault, "{word:08x} {name}");
    name
}

#[test]
fn all_120_mops_stage_ids_execute_their_copy_or_set_program() {
    use ferriton_arm_context_core::Aarch64MemoryModel::{El0, El1, Flat};

    for model in [El0, El1, Flat] {
        let configured_context = || {
            let mut ctx = context();
            ctx.set_aarch64_memory_model(model);
            if model == Flat {
                ctx.on_register_read(CallbackId(99), |_, register| {
                    if register.get_name().ends_with("_el1") {
                        Err("Flat read a live configuration register".into())
                    } else {
                        Ok(())
                    }
                });
            }
            ctx
        };
        let mut seen = BTreeSet::new();
        for forward_only in [false, true] {
            for options in 0..16 {
                let mut ctx = configured_context();
                write(&mut ctx, "x0", 0x2000);
                write(&mut ctx, "x1", 0x1000);
                write(&mut ctx, "x2", 19);
                write(&mut ctx, "nzcv", 0xf0000000);
                let data: Vec<_> = (0..19).map(|i| i * 7 + 1).collect();
                ctx.write_memory_area(0x1000, &data, false).unwrap();
                let base = if forward_only {
                    0x19010440u32
                } else {
                    0x1d010440
                };
                seen.insert(process(&mut ctx, base | (options << 12)));
                assert_eq!(read(&mut ctx, "x0"), 0x2013u64.into());
                assert_eq!(read(&mut ctx, "x1"), 0x1013u64.into());
                assert_eq!(read(&mut ctx, "x2"), 0u64.wrapping_sub(19).into());
                assert_eq!(read(&mut ctx, "nzcv"), 0u32.into());
                assert!(
                    ctx.read_memory_area(0x2000, 19, false)
                        .unwrap()
                        .iter()
                        .all(|&v| v == 0)
                );
                seen.insert(process(&mut ctx, base | (1 << 22) | (options << 12)));
                assert_eq!(ctx.read_memory_area(0x2000, 19, false).unwrap(), data);
                assert_eq!(read(&mut ctx, "x2"), 0u32.into());
                seen.insert(process(&mut ctx, base | (2 << 22) | (options << 12)));
            }
        }
        for tags in [false, true] {
            for options in 0..4 {
                let mut ctx = configured_context();
                write(&mut ctx, "tcr_el1", 1 << 37);
                write(&mut ctx, "sctlr_el1", (1 << 42) | (1 << 43));
                let pointer = if model == Flat {
                    0x1000
                } else {
                    0x0900000000001000
                };
                write(&mut ctx, "x0", pointer);
                write(&mut ctx, "x1", 0x155);
                write(&mut ctx, "x2", 32);
                let base = if tags { 0x1dc10440 } else { 0x19c10440 };
                for stage in 0..3 {
                    seen.insert(process(&mut ctx, base | (stage << 14) | (options << 12)));
                }
                assert_eq!(ctx.read_memory_area(0x1000, 32, false).unwrap(), [0x55; 32]);
                assert_eq!(read(&mut ctx, "x0"), (pointer + 32).into());
                assert_eq!(read(&mut ctx, "x1"), 0x155u32.into());
                assert_eq!(read(&mut ctx, "x2"), 0u32.into());
                assert_eq!(
                    ctx.allocation_tag(0x1000).unwrap(),
                    if tags && model != Flat { 9 } else { 0 }
                );
                assert_eq!(
                    ctx.allocation_tag(0x1010).unwrap(),
                    if tags && model != Flat { 9 } else { 0 }
                );
            }
        }
        let expected: BTreeSet<_> = ferriton_aarch64_core::aarch64_instructions()
            .iter()
            .map(|i| i.mnemonic)
            .filter(|name| {
                name.strip_prefix("cpyf")
                    .or_else(|| name.strip_prefix("cpy"))
                    .or_else(|| name.strip_prefix("setg"))
                    .or_else(|| name.strip_prefix("set"))
                    .is_some_and(|s| s.starts_with(['p', 'm', 'e']))
            })
            .map(str::to_owned)
            .collect();
        assert_eq!(seen.len(), 120);
        assert_eq!(seen, expected);
    }
}

#[test]
fn overlap_direction_matches_memmove_while_forward_only_preserves_forward_overwrite_behavior() {
    for (dst, src) in [(0x1000u64, 0x1003u64), (0x1003, 0x1000), (0x1000, 0x1000)] {
        for forward_only in [false, true] {
            let mut ctx = context();
            let mut expected: Vec<_> = (0u8..64).collect();
            ctx.write_memory_area(0x1000, &expected, false).unwrap();
            write(&mut ctx, "x0", dst);
            write(&mut ctx, "x1", src);
            write(&mut ctx, "x2", 21);
            let reverse = !forward_only && src < dst;
            if forward_only {
                for i in 0..21 {
                    expected[(dst - 0x1000) as usize + i] = expected[(src - 0x1000) as usize + i];
                }
            } else {
                expected.copy_within(
                    (src - 0x1000) as usize..(src - 0x1000) as usize + 21,
                    (dst - 0x1000) as usize,
                );
            }
            let base = if forward_only { 0x19010440 } else { 0x1d010440 };
            process(&mut ctx, base);
            assert_eq!(
                read(&mut ctx, "x0"),
                (dst + if reverse { 0 } else { 21 }).into()
            );
            assert_eq!(
                read(&mut ctx, "x2"),
                if reverse {
                    21u64
                } else {
                    0u64.wrapping_sub(21)
                }
                .into()
            );
            process(&mut ctx, base | (1 << 22));
            process(&mut ctx, base | (2 << 22));
            assert_eq!(ctx.read_memory_area(0x1000, 64, false).unwrap(), expected);
        }
    }
}

#[test]
fn symbolic_copy_bytes_addresses_and_count_keep_their_dependencies_and_trace_constraint() {
    let mut ctx = context();
    ctx.set_mode(Mode::MemoryArray, true);
    ctx.set_mode(Mode::SymbolizeLoad, true);
    ctx.set_mode(Mode::SymbolizeStore, true);
    write(&mut ctx, "x0", 0x2000);
    write(&mut ctx, "x1", 0x1000);
    write(&mut ctx, "x2", 4);
    for (at, bytes) in [(0x1000, &[1, 2, 3, 4][..]), (0x1100, &[5, 6, 7, 8][..])] {
        ctx.write_memory_area(at, bytes, false).unwrap();
        for i in 0..4 {
            ctx.concretize_memory(&MemoryAccess::new(at + i, 1).unwrap())
                .unwrap();
        }
    }
    let mut input = MemoryAccess::new(0x1000, 4).unwrap();
    let content = ctx
        .symbolize_memory(&mut input, "copy-content".into())
        .unwrap();
    let source = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "copy-source".into())
        .unwrap();
    let count = ctx
        .symbolize_register(&ctx.register("x2").unwrap(), "copy-length".into())
        .unwrap();
    ctx.set_memory_taint(&MemoryAccess::new(0x1001, 1).unwrap(), true)
        .unwrap();
    process(&mut ctx, 0x19010440);
    process(&mut ctx, 0x19410440);
    let output = ctx
        .memory_ast(&mut MemoryAccess::new(0x2000, 4).unwrap())
        .unwrap();
    assert_eq!(output.evaluate(), 0x04030201u32.into());
    ctx.set_concrete_variable_value(&content, 0x88776655u32.into())
        .unwrap();
    assert_eq!(output.evaluate(), 0x88776655u32.into());
    ctx.set_concrete_variable_value(&source, 0x1100u64.into())
        .unwrap();
    assert_eq!(output.evaluate(), 0x08070605u32.into());
    let path = ctx.path_predicate().unwrap();
    assert!(path.evaluate() != BigUint::default());
    ctx.set_concrete_variable_value(&count, 5u32.into())
        .unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
    assert!(
        ctx.is_memory_tainted(&MemoryAccess::new(0x2001, 1).unwrap())
            .unwrap()
    );
    assert!(
        !ctx.is_memory_tainted(&MemoryAccess::new(0x2000, 1).unwrap())
            .unwrap()
    );
}

#[test]
fn setg_alignment_and_option_mismatch_fault_before_transfers_and_keep_the_pc() {
    for (word, dst, count, carry, fault) in [
        (
            0x1dc10440u32,
            0x1001u64,
            16u64,
            0,
            ExecutionFault::AlignmentFault,
        ),
        (0x1dc10440, 0x1000, 17, 0, ExecutionFault::AlignmentFault),
        (
            0x19410440,
            0x1010,
            0u64.wrapping_sub(16),
            1,
            ExecutionFault::MopsException,
        ),
        (
            0x19810440,
            0x1010,
            0u64.wrapping_sub(16),
            0,
            ExecutionFault::MopsException,
        ),
        (0x19c14440, 0x1010, 16, 0, ExecutionFault::MopsException),
        (
            0x19410440,
            0x1010,
            1u64 << 63,
            0,
            ExecutionFault::MopsException,
        ),
        (
            0x1d410440,
            0x1010,
            0x0080_0000_0000_0000,
            0,
            ExecutionFault::MopsException,
        ),
        (
            0x1d410440,
            0x1010,
            0xff80_0000_0000_0000,
            0,
            ExecutionFault::MopsException,
        ),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x0", dst);
        write(&mut ctx, "x1", 0x1100);
        write(&mut ctx, "x2", count);
        write(&mut ctx, "c", carry);
        write(&mut ctx, "pc", 0x4000);
        ctx.write_memory_area(0x1000, &[0xab; 64], false).unwrap();
        assert_eq!(instruction(&mut ctx, word).0, fault);
        assert_eq!(read(&mut ctx, "x0"), dst.into());
        assert_eq!(read(&mut ctx, "x2"), count.into());
        assert_eq!(read(&mut ctx, "pc"), 0x4000u32.into());
        assert_eq!(ctx.read_memory_area(0x1000, 64, false).unwrap(), [0xab; 64]);
    }
}

#[test]
fn zero_length_stages_do_not_access_data_or_tags_even_at_unaligned_addresses() {
    for base in [0x19010440u32, 0x1d010440, 0x19c10440, 0x1dc10440] {
        let mut ctx = context();
        write(&mut ctx, "x0", 0x1001);
        write(&mut ctx, "x1", 0x1101);
        write(&mut ctx, "x2", 0);
        ctx.write_allocation_tag(0x1000, 7).unwrap();
        ctx.on_memory_read(CallbackId(1), |_, _| Err("unexpected read".into()));
        ctx.on_memory_write(CallbackId(2), |_, _, _| Err("unexpected write".into()));
        let phase_shift = if base & 0x00c00000 == 0x00c00000 {
            14
        } else {
            22
        };
        for stage in 0..3 {
            process(&mut ctx, base | (stage << phase_shift));
        }
        assert_eq!(read(&mut ctx, "x0"), 0x1001u32.into());
        assert_eq!(read(&mut ctx, "x1"), 0x1101u32.into());
        assert_eq!(read(&mut ctx, "x2"), 0u32.into());
        assert_eq!(ctx.allocation_tag(0x1000).unwrap(), 7);
    }
}

#[test]
fn prologues_clamp_unsigned_lengths_without_touching_memory_and_keep_symbolic_bounds() {
    for (base, max, copy) in [
        (0x19010440u32, 0x7fff_ffff_ffff_ffffu64, true),
        (0x1d010440, 0x007f_ffff_ffff_ffff, true),
        (0x19c10440, 0x7fff_ffff_ffff_ffff, false),
        (0x1dc10440, 0x7fff_ffff_ffff_fff0, false),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x0", 0x1000);
        write(&mut ctx, "x1", 0x2000);
        write(&mut ctx, "x2", u64::MAX);
        let variable = ctx
            .symbolize_register(&ctx.register("x2").unwrap(), "unbounded-size".into())
            .unwrap();
        ctx.on_memory_write(
            CallbackId(1),
            |_, _, _| Err("prologue accessed data".into()),
        );
        process(&mut ctx, base);
        let count = ctx.register_ast(&ctx.register("x2").unwrap()).unwrap();
        let destination = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
        assert_eq!(count.evaluate(), 0u64.wrapping_sub(max).into());
        assert_eq!(destination.evaluate(), 0x1000u64.wrapping_add(max).into());
        if copy {
            assert_eq!(read(&mut ctx, "x1"), 0x2000u64.wrapping_add(max).into());
        }
        ctx.set_concrete_variable_value(&variable, 32u32.into())
            .unwrap();
        assert_eq!(count.evaluate(), 0u64.wrapping_sub(32).into());
        assert_eq!(destination.evaluate(), 0x1020u32.into());
    }
}

#[test]
fn constrained_unpredictable_register_owners_select_undefined_before_any_transfer() {
    for base in [0x19010440u32, 0x1d010440, 0x19c10440, 0x1dc10440] {
        let is_copy = base & 0x00c00000 != 0x00c00000;
        let fields = [(0, 0, 2), (0, 1, 0), (0, 1, 1), (31, 1, 2), (0, 1, 31)];
        for (d, s, n) in fields.into_iter().chain(is_copy.then_some((0, 31, 2))) {
            let word = (base & !(31 | (31 << 16) | (31 << 5))) | d | (s << 16) | (n << 5);
            let mut ctx = context();
            write(&mut ctx, "x0", 0x1000);
            write(&mut ctx, "x1", 0x1100);
            write(&mut ctx, "x2", 16);
            write(&mut ctx, "nzcv", 0xf0000000);
            let mut decoded = Instruction::at(0x4000, &word.to_le_bytes()).unwrap();
            if ctx.disassemble(&mut decoded).is_ok() {
                assert_eq!(
                    ctx.build_semantics(&Rc::new(RefCell::new(decoded)))
                        .unwrap(),
                    ExecutionFault::UndefinedInstruction
                );
            }
            // Capstone rejects some unpredictable encodings before execution;
            // the prepared interface must enforce the same owner constraints.
            let mut prepared = Instruction::at(0x4000, &base.to_le_bytes()).unwrap();
            ctx.disassemble(&mut prepared).unwrap();
            for (index, owner) in if is_copy {
                [(0, d), (1, s), (2, n)]
            } else {
                [(0, d), (1, n), (2, s)]
            } {
                let name = if owner == 31 {
                    "xzr".to_owned()
                } else {
                    format!("x{owner}")
                };
                prepared.operands_mut()[index] =
                    OperandWrapper::from_register(&ctx.register(&name).unwrap());
            }
            assert_eq!(
                ctx.build_semantics(&Rc::new(RefCell::new(prepared)))
                    .unwrap(),
                ExecutionFault::UndefinedInstruction
            );
            assert_eq!(read(&mut ctx, "x0"), 0x1000u32.into());
            assert_eq!(read(&mut ctx, "x2"), 16u32.into());
            assert_eq!(read(&mut ctx, "nzcv"), 0xf0000000u32.into());
        }
    }
}

#[test]
fn set_zero_source_and_setg_symbolic_fill_pointer_tag_and_ata_keep_separate_dependencies() {
    let mut ctx = context();
    write(&mut ctx, "x0", 0x2000);
    write(&mut ctx, "x2", 7);
    ctx.write_memory_area(0x2000, &[0xab; 9], false).unwrap();
    for base in [0x19c10440u32, 0x19c14440, 0x19c18440] {
        process(&mut ctx, (base & !(31 << 16)) | (31 << 16));
    }
    assert_eq!(
        ctx.read_memory_area(0x2000, 9, false).unwrap(),
        [0, 0, 0, 0, 0, 0, 0, 0xab, 0xab]
    );
    for ata in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "tcr_el1", 1 << 37);
        write(&mut ctx, "sctlr_el1", if ata { 1 << 43 } else { 0 });
        write(&mut ctx, "x0", 0x0900_0000_0000_1000);
        write(&mut ctx, "x1", 0x155);
        write(&mut ctx, "x2", 16);
        ctx.write_allocation_tag(0x1000, 3).unwrap();
        let pointer = ctx
            .symbolize_register(&ctx.register("x0").unwrap(), "setg-pointer".into())
            .unwrap();
        let fill = ctx
            .symbolize_register(&ctx.register("x1").unwrap(), "setg-fill".into())
            .unwrap();
        let control = ctx
            .symbolize_register(&ctx.register("sctlr_el1").unwrap(), "setg-ata".into())
            .unwrap();
        ctx.set_register_taint(&ctx.register("x1").unwrap(), true)
            .unwrap();
        process(&mut ctx, 0x1dc10440);
        process(&mut ctx, 0x1dc14440);
        let byte = ctx
            .memory_ast(&mut MemoryAccess::new(0x1000, 1).unwrap())
            .unwrap();
        let tag = ctx.allocation_tag_ast(0x1000).unwrap();
        assert_eq!(byte.evaluate(), 0x55u32.into());
        assert_eq!(tag.evaluate(), (if ata { 9u32 } else { 3 }).into());
        ctx.set_concrete_variable_value(&fill, 0x2aau32.into())
            .unwrap();
        assert_eq!(byte.evaluate(), 0xaau32.into());
        ctx.set_concrete_variable_value(&pointer, 0x0b00_0000_0000_1000u64.into())
            .unwrap();
        ctx.set_concrete_variable_value(&control, (1u64 << 43).into())
            .unwrap();
        assert_eq!(tag.evaluate(), 11u32.into());
        ctx.set_concrete_variable_value(&control, 0u32.into())
            .unwrap();
        assert_eq!(tag.evaluate(), 3u32.into());
        assert!(
            ctx.is_memory_tainted(&MemoryAccess::new(0x1000, 1).unwrap())
                .unwrap()
        );
        assert!(!ctx.is_allocation_tag_tainted(0x1000).unwrap());
    }
}

#[test]
fn forward_only_parameters_do_not_inherit_taint_from_the_other_pointer() {
    for taint in ["x0", "x1", "x2"] {
        let mut ctx = context();
        write(&mut ctx, "x0", 0x2000);
        write(&mut ctx, "x1", 0x1000);
        write(&mut ctx, "x2", 4);
        ctx.set_register_taint(&ctx.register(taint).unwrap(), true)
            .unwrap();
        process(&mut ctx, 0x19010440);
        for name in ["x0", "x1", "x2"] {
            assert_eq!(
                ctx.taint_engine()
                    .unwrap()
                    .is_register_tainted(&ctx.register(name).unwrap()),
                name == taint || taint == "x2",
                "{taint} -> {name}"
            );
        }
    }
}

#[test]
fn backward_copy_symbolic_overlap_selects_a_constrained_direction_and_count() {
    let mut ctx = context();
    write(&mut ctx, "x0", 0x1002);
    write(&mut ctx, "x1", 0x1000);
    write(&mut ctx, "x2", 5);
    ctx.write_memory_area(0x1000, &[1, 2, 3, 4, 5, 6, 7, 8], false)
        .unwrap();
    let source = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "backward-source".into())
        .unwrap();
    let count = ctx
        .symbolize_register(&ctx.register("x2").unwrap(), "backward-count".into())
        .unwrap();
    process(&mut ctx, 0x1d010440);
    assert_eq!(read(&mut ctx, "x0"), 0x1002u32.into());
    assert_eq!(read(&mut ctx, "x2"), 5u32.into());
    process(&mut ctx, 0x1d410440);
    assert_eq!(
        ctx.read_memory_area(0x1000, 8, false).unwrap(),
        [1, 2, 1, 2, 3, 4, 5, 8]
    );
    let path = ctx.path_predicate().unwrap();
    assert!(path.evaluate() != BigUint::default());
    ctx.set_concrete_variable_value(&source, 0x1100u32.into())
        .unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
    ctx.set_concrete_variable_value(&source, 0x1000u32.into())
        .unwrap();
    ctx.set_concrete_variable_value(&count, 4u32.into())
        .unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
}

#[test]
fn setg_completes_each_data_granule_before_publishing_its_tag() {
    let mut ctx = context();
    write(&mut ctx, "tcr_el1", 1 << 37);
    write(&mut ctx, "sctlr_el1", 1 << 43);
    write(&mut ctx, "x0", 0x0900_0000_0000_1000);
    write(&mut ctx, "x1", 0x55);
    write(&mut ctx, "x2", 32);
    ctx.on_memory_write(CallbackId(1), |owner, memory, _| {
        let at = memory.address();
        assert_eq!(owner.allocation_tag(at)?, 0);
        if at >= 0x1010 {
            assert_eq!(owner.allocation_tag(0x1000)?, 9);
        }
        Ok(())
    });
    process(&mut ctx, 0x1dc10440);
    process(&mut ctx, 0x1dc14440);
    assert_eq!(ctx.allocation_tag(0x1010).unwrap(), 9);
}
