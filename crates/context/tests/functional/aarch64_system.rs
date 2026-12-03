//! Public system programs and native callback/fault contracts without language bindings.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, MemoryAccess, OperandWrapper,
};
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

fn inst(word: u32, address: u64) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_opcode(&word.to_le_bytes()).unwrap();
    value.set_address(address);
    Rc::new(RefCell::new(value))
}

fn block(words: &[u32]) -> BasicBlock {
    BasicBlock::from_instructions(
        &words
            .iter()
            .map(|word| inst(*word, 0).borrow().clone())
            .collect::<Vec<_>>(),
    )
}

fn write(ctx: &mut ArmContext, name: &str, value: u64) {
    let reg = ctx.register(name).unwrap();
    ctx.write_register(&reg, &value.into(), false).unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u64 {
    let reg = ctx.register(name).unwrap();
    ctx.read_register(&reg, false)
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

fn adr(register: u32, displacement: i32, page: bool) -> u32 {
    let immediate = displacement as u32 & 0x1fffff;
    (if page { 0x90000000 } else { 0x10000000 })
        | ((immediate & 3) << 29)
        | ((immediate >> 2) << 5)
        | register
}

#[test]
fn counter_set_clear_views_share_concrete_symbolic_and_taint_state() {
    for (set, clear, set_name, clear_name) in [
        (0xdce1, 0xdce2, "pmcntenset_el0", "pmcntenclr_el0"),
        (0xc4f1, 0xc4f2, "pmintenset_el1", "pmintenclr_el1"),
        (0xdcf3, 0xdce3, "pmovsset_el0", "pmovsclr_el0"),
        (0xde95, 0xde94, "amcntenset0_el0", "amcntenclr0_el0"),
        (0xde99, 0xde98, "amcntenset1_el0", "amcntenclr1_el0"),
    ] {
        let mut ctx = context();
        let owner = ctx
            .parent_register(&ctx.register(clear_name).unwrap())
            .unwrap();
        assert_eq!(owner, ctx.register(set_name).unwrap());
        // Concrete snapshots through either spelling initialize the same bank.
        write(&mut ctx, clear_name, 0x80000000);
        assert_eq!(value(&mut ctx, set_name), 0x80000000);
        write(&mut ctx, set_name, 0);
        write(&mut ctx, "x0", 0x80000000);
        let x0 = ctx.register("x0").unwrap();
        let input = ctx.symbolize_register(&x0, "enable".into()).unwrap();
        ctx.set_register_taint(&x0, true).unwrap();
        let mut program = block(&[
            0xd5000000 | (set << 5), // Set bit 31.
            0xd5000001 | (set << 5), // A zero set write preserves it.
            0xd5200002 | (clear << 5),
            0xd5000001 | (clear << 5), // A zero clear write also preserves it.
            0xd5200003 | (set << 5),
        ]);
        assert_eq!(
            ctx.processing_block(&mut program, 0x4000).unwrap(),
            ExecutionFault::NoFault
        );
        assert_eq!(value(&mut ctx, "x2"), 0x80000000);
        assert_eq!(value(&mut ctx, "x3"), 0x80000000);
        assert!(tainted(&ctx, "x3"));
        let result = ctx.register_ast(&ctx.register("x3").unwrap()).unwrap();
        ctx.set_concrete_variable_value(&input, 0u32.into())
            .unwrap();
        assert_eq!(result.evaluate(), 0u32.into());
        ctx.set_concrete_variable_value(&input, 0x80000000u32.into())
            .unwrap();
        let mut clear_program = block(&[0xd5000000 | (clear << 5), 0xd5200004 | (set << 5)]);
        assert_eq!(
            ctx.processing_block(&mut clear_program, 0x5000).unwrap(),
            ExecutionFault::NoFault
        );
        assert_eq!(value(&mut ctx, "x4"), 0);
    }
}

#[test]
fn position_independent_data_roundtrip_runs_system_registers_barriers_and_svc() {
    let mut ctx = context();
    let mut input = MemoryAccess::new(0x1000, 8).unwrap();
    ctx.write_memory(&input, &15u32.into(), false).unwrap();
    ctx.symbolize_memory(&mut input, "global".into()).unwrap();
    ctx.set_memory_taint(&input, true).unwrap();
    write(&mut ctx, "x1", 27);
    let mut program = block(&[
        adr(11, -3, true),
        0xf9400162,
        0x8b010042,
        0xf9000162,
        0xd51bd042,
        0xd5033bbf,
        0xd53bd040,
        0xd5033b9f,
        0xd5033fdf,
        0xd40000e1,
    ]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    assert_eq!(value(&mut ctx, "x0"), 42);
    assert_eq!(value(&mut ctx, "tpidr_el0"), 42);
    assert_eq!(ctx.read_memory(&input, false).unwrap(), 42u32.into());
    assert!(tainted(&ctx, "x0"));
    assert!(
        ctx.register_ast(&ctx.register("x0").unwrap())
            .unwrap()
            .is_symbolized()
    );
    assert_eq!(value(&mut ctx, "pc"), 0x4028);
}

#[test]
fn adr_and_adrp_use_resolved_addresses_and_live_pc_taint_without_reading_pc() {
    for page in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "pc", 0x4000);
        let pc = ctx.register("pc").unwrap();
        ctx.symbolize_register(&pc, "pc".into()).unwrap();
        ctx.set_register_taint(&pc, true).unwrap();
        let reads = Rc::new(RefCell::new(Vec::new()));
        let trace = reads.clone();
        ctx.on_register_read(CallbackId(1), move |_, reg| {
            trace.borrow_mut().push(reg.get_name());
            Ok(())
        });
        let instruction = inst(adr(2, if page { 1 } else { 0x1000 }, page), 0x4000);
        ctx.processing(&instruction).unwrap();
        assert_eq!(value(&mut ctx, "x2"), 0x5000);
        assert!(reads.borrow().is_empty());
        assert!(tainted(&ctx, "x2"));
        assert!(!tainted(&ctx, "pc"));
        assert!(
            !ctx.register_ast(&ctx.register("x2").unwrap())
                .unwrap()
                .is_symbolized()
        );
        assert_eq!(instruction.borrow().immediates().len(), 1);
        assert!(instruction.borrow().reads().is_empty());
    }
}

#[test]
fn barriers_only_publish_pc_and_leave_flags_paths_and_immediates_alone() {
    for base in [0xd503309f, 0xd50330bf, 0xd50330df] {
        for option in if base == 0xd50330df {
            vec![15]
        } else {
            vec![3, 7, 9, 10, 11, 13, 14, 15]
        } {
            let mut ctx = context();
            write(&mut ctx, "n", 1);
            let instruction = inst(base | (option << 8), 0x4000);
            ctx.processing(&instruction).unwrap();
            assert_eq!(value(&mut ctx, "pc"), 0x4004);
            assert_eq!(value(&mut ctx, "n"), 1);
            assert_eq!(instruction.borrow().expressions().len(), 1);
            assert!(instruction.borrow().reads().is_empty());
            assert!(instruction.borrow().immediates().is_empty());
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

#[test]
fn brk_returns_breakpoint_after_pc_while_svc_reads_its_immediate_and_succeeds() {
    for (word, fault, immediates) in [
        (0xd42000e0, ExecutionFault::Breakpoint, 0),
        (0xd40000e1, ExecutionFault::NoFault, 1),
    ] {
        let mut ctx = context();
        let instruction = inst(word, 0x4000);
        assert_eq!(ctx.processing(&instruction).unwrap(), fault);
        assert_eq!(value(&mut ctx, "pc"), 0x4004);
        assert_eq!(instruction.borrow().immediates().len(), immediates);
        assert!(!instruction.borrow().is_condition_taken());
    }
}

#[test]
fn breakpoint_stops_a_decoded_block_before_the_next_instruction() {
    let mut ctx = context();
    write(&mut ctx, "x1", 7);
    let mut program = block(&[0x91000422, 0xd42000e0, 0x91000842]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap(),
        ExecutionFault::Breakpoint
    );
    assert_eq!(value(&mut ctx, "x2"), 8);
    assert_eq!(value(&mut ctx, "pc"), 0x4008);
    assert!(program.instructions()[2].expressions().is_empty());
}

#[test]
fn system_register_roundtrips_share_nzcv_with_condition_flags() {
    for (msr, mrs, name) in [
        (0xd51bd041, 0xd53bd042, "tpidr_el0"),
        (0xd51b4201, 0xd53b4202, "nzcv"),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x1", 0xa0000000);
        write(&mut ctx, "n", 0);
        write(&mut ctx, "z", 1);
        let source = ctx.register("x1").unwrap();
        ctx.symbolize_register(&source, "tls-or-flags".into())
            .unwrap();
        ctx.set_register_taint(&source, true).unwrap();
        ctx.processing_block(&mut block(&[msr, mrs]), 0x4000)
            .unwrap();
        assert_eq!(value(&mut ctx, name), 0xa0000000);
        assert_eq!(value(&mut ctx, "x2"), 0xa0000000);
        assert!(tainted(&ctx, name) && tainted(&ctx, "x2"));
        assert!(
            ctx.register_ast(&ctx.register("x2").unwrap())
                .unwrap()
                .is_symbolized()
        );
        assert_eq!(
            (value(&mut ctx, "n"), value(&mut ctx, "z")),
            if name == "nzcv" { (1, 0) } else { (0, 1) }
        );
    }
}

#[test]
fn disabled_pac_preserves_pointer_symbols_and_reads_its_enable_control() {
    for (word, expected_reads) in [
        (0xdac10022, vec!["x2", "x1", "sctlr_el1"]),
        (0xdac10422, vec!["x2", "x1", "sctlr_el1"]),
        (0xdac123e2, vec!["x2", "sctlr_el1"]),
        (0xdac127e2, vec!["x2", "sctlr_el1"]),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x2", 0xdeadbeef);
        let pointer = ctx.register("x2").unwrap();
        let variable = ctx.symbolize_register(&pointer, "pointer".into()).unwrap();
        ctx.set_register_taint(&pointer, true).unwrap();
        let reads = Rc::new(RefCell::new(Vec::new()));
        let trace = reads.clone();
        ctx.on_register_read(CallbackId(1), move |_, reg| {
            trace.borrow_mut().push(reg.get_name());
            Ok(())
        });
        let instruction = inst(word, 0x4000);
        ctx.processing(&instruction).unwrap();
        assert_eq!(*reads.borrow(), expected_reads);
        assert_eq!(value(&mut ctx, "x2"), 0xdeadbeef);
        assert!(tainted(&ctx, "x2"));
        let result = ctx.register_ast(&pointer).unwrap();
        ctx.set_concrete_variable_value(&variable, 0x12345678u32.into())
            .unwrap();
        assert_eq!(result.evaluate(), 0x12345678u32.into());
        assert_eq!(instruction.borrow().expressions().len(), 2);
    }
}

#[test]
fn disabled_authenticated_calls_and_branches_track_actual_target_paths() {
    for (word, call) in [
        (0xd71f0822, false),
        (0xd71f0c22, false),
        (0xd61f083f, false),
        (0xd61f0c3f, false),
        (0xd73f0822, true),
        (0xd73f0c22, true),
        (0xd63f083f, true),
        (0xd63f0c3f, true),
    ] {
        let mut ctx = context();
        ctx.set_mode(Mode::PcTrackingSymbolic, false);
        write(&mut ctx, "x1", 0x4040);
        let source = ctx.register("x1").unwrap();
        ctx.set_register_taint(&source, true).unwrap();
        let reads = Rc::new(RefCell::new(Vec::new()));
        let trace = reads.clone();
        ctx.on_register_read(CallbackId(1), move |_, reg| {
            trace.borrow_mut().push(reg.get_name());
            Ok(())
        });
        let instruction = inst(word, 0x4000);
        ctx.processing(&instruction).unwrap();
        let expected = if word & 0x01000000 != 0 {
            vec!["x1", "x2", "sctlr_el1"]
        } else {
            vec!["x1", "sctlr_el1"]
        };
        assert_eq!(*reads.borrow(), expected);
        assert_eq!(value(&mut ctx, "pc"), 0x4040);
        assert_eq!(value(&mut ctx, "x30"), if call { 0x4004 } else { 0 });
        assert!(tainted(&ctx, "pc"));
        assert!(!tainted(&ctx, "x30"));
        assert!(instruction.borrow().is_condition_taken());
        assert_eq!(
            ctx.symbolic_registry()
                .unwrap()
                .path_manager()
                .paths()
                .len(),
            1
        );
    }
}

#[test]
fn a_public_position_independent_authenticated_call_returns_and_reaches_svc() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    ctx.processing_block(&mut block(&[adr(1, 0x40, false), 0xd73f0822]), 0x4000)
        .unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x4040);
    ctx.processing_block(&mut block(&[0x91000422, 0xd65f03c0]), 0x4040)
        .unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x4008);
    assert_eq!(value(&mut ctx, "x2"), 0x4041);
    assert_eq!(
        ctx.processing(&inst(0xd40000e1, 0x4008)).unwrap(),
        ExecutionFault::NoFault
    );
    assert_eq!(value(&mut ctx, "pc"), 0x400c);
}

#[test]
fn nested_semantics_replace_the_native_fault_latch_in_both_directions() {
    for (outer, nested, expected) in [
        (0xd4200000, 0xd503201f, ExecutionFault::NoFault),
        (0xd4000001, 0xd4200000, ExecutionFault::Breakpoint),
        (0xd5033bbf, 0xd4200000, ExecutionFault::Breakpoint),
    ] {
        let mut ctx = context();
        let first = Cell::new(false);
        ctx.on_symbolic_simplification(CallbackId(1), move |owner, root| {
            if !first.replace(true) {
                owner.processing(&inst(nested, 0x8000))?;
            }
            Ok(root.cloned())
        });
        assert_eq!(ctx.processing(&inst(outer, 0x4000)).unwrap(), expected);
        assert_eq!(value(&mut ctx, "pc"), 0x4004);
        assert_eq!(
            ctx.processing(&inst(0xd503201f, 0x4010)).unwrap(),
            ExecutionFault::NoFault
        );
    }
}

#[test]
fn nop_adapter_and_zero_address_pre_ir_use_the_same_native_fault_reset_boundary() {
    for nop_adapter in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "pc", 0x4000);
        let first = Cell::new(false);
        ctx.on_register_read(CallbackId(1), move |owner, _| {
            if !first.replace(true) {
                owner.processing(&inst(0xd4200000, 0x8000))?;
            }
            Ok(())
        });
        let instruction = inst(0xd503201f, 0);
        let fault = if nop_adapter {
            ctx.process_nop(&instruction)
        } else {
            ctx.processing(&instruction)
        }
        .unwrap();
        assert_eq!(fault, ExecutionFault::NoFault);
    }
}

#[test]
fn failed_pc_publication_preserves_link_and_omits_later_taint_and_path_stages() {
    let mut ctx = context();
    write(&mut ctx, "x1", 0x4040);
    let source = ctx.register("x1").unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    ctx.on_register_write(CallbackId(1), |_, reg, _| {
        if reg.get_name() == "pc" {
            Err("stop-pc".into())
        } else {
            Ok(())
        }
    });
    assert_eq!(
        ctx.processing(&inst(0xd73f0822, 0x4000)).unwrap_err(),
        "stop-pc"
    );
    assert_eq!(value(&mut ctx, "x30"), 0x4004);
    assert!(!tainted(&ctx, "x30"));
    assert!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .is_empty()
    );
}

#[test]
fn replacement_branch_root_is_used_by_paths_and_adr_samples_taint_after_publication() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    let first = Cell::new(false);
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, root| {
        let root = root.ok_or("missing root")?;
        if !first.replace(true) {
            return Ok(Some(AstContext::bitvector(
                &owner.ast_context(),
                0x5000u32.into(),
                64,
            )?));
        }
        Ok(Some(root.clone()))
    });
    ctx.processing(&inst(0xd71f0822, 0x4000)).unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x5000);
    assert_eq!(
        ctx.symbolic_registry().unwrap().path_manager().paths()[0].branch_constraints()[0]
            .destination_address(),
        0x5000
    );
    let mut ctx = context();
    ctx.on_register_write(CallbackId(2), |owner, reg, _| {
        if reg.get_name() == "x2" {
            let pc = owner.register("pc")?;
            owner.set_register_taint(&pc, true)?;
        }
        Ok(())
    });
    ctx.processing(&inst(adr(2, 0x40, false), 0x4000)).unwrap();
    assert!(tainted(&ctx, "x2"));
}

#[test]
fn malformed_prepared_system_operands_fail_before_clearing_prior_ir() {
    let mut ctx = context();
    let instruction = inst(adr(2, 0x40, false), 0x4000);
    ctx.processing(&instruction).unwrap();
    let expressions = instruction.borrow().expressions().len();
    instruction.borrow_mut().operands_mut()[1] =
        OperandWrapper::from_register(&ctx.register("w1").unwrap());
    assert!(ctx.build_semantics(&instruction).is_err());
    assert_eq!(instruction.borrow().expressions().len(), expressions);
}
