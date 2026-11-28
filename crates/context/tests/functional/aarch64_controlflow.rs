//! Binding-free programs and native ordering contracts for AArch64 conditional paths.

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

fn block(words: &[u32]) -> BasicBlock {
    BasicBlock::from_instructions(
        &words
            .iter()
            .map(|word| {
                let mut i = Instruction::default();
                i.set_opcode(&word.to_le_bytes()).unwrap();
                i
            })
            .collect::<Vec<_>>(),
    )
}

fn instruction(word: u32, address: u64) -> InstructionHandle {
    let mut i = Instruction::default();
    i.set_opcode(&word.to_le_bytes()).unwrap();
    i.set_address(address);
    Rc::new(RefCell::new(i))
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
fn a_public_pc_driven_program_branches_calls_returns_and_stores() {
    for (input, output) in [(0, 23u32), (5, 12u32)] {
        let mut ctx = context();
        ctx.set_mode(Mode::PcTrackingSymbolic, false);
        write(&mut ctx, "pc", 0x4000);
        write(&mut ctx, "x0", input);
        write(&mut ctx, "x10", 0x1000);
        let x0 = ctx.register("x0").unwrap();
        ctx.symbolize_register(&x0, "branch-input".into()).unwrap();
        ctx.set_register_taint(&x0, true).unwrap();
        let mut visited = Vec::new();
        for _ in 0..8 {
            let pc = value(&mut ctx, "pc");
            if pc == 0x403c {
                break;
            }
            let words: &[u32] = match pc {
                0x4000 => &[0xf100001f, 0x540000e0], // CMP; B.EQ 0x4020
                0x4008 => &[0xd2800161, 0x14000009], // MOV x1,11; B 0x4030
                0x4020 => &[0xd28002c1, 0x14000003], // MOV x1,22; B 0x4030
                0x4030 => &[0x94000004],             // BL 0x4040
                0x4040 => &[0x91000421, 0xd65f03c0], // ADD x1,1; RET
                0x4034 => &[0xf9000141, 0xd503201f], // STR x1,[x10]; NOP
                _ => panic!("unexpected program address {pc:x}"),
            };
            let mut current = block(words);
            assert_eq!(
                ctx.processing_block(&mut current, pc).unwrap(),
                ExecutionFault::NoFault
            );
            visited.push(pc);
        }
        assert_eq!(value(&mut ctx, "pc"), 0x403c);
        assert_eq!(value(&mut ctx, "x30"), 0x4034);
        assert_eq!(
            ctx.read_memory(&MemoryAccess::new(0x1000, 8).unwrap(), false)
                .unwrap(),
            output.into()
        );
        assert_eq!(visited.len(), 5);
        let paths = ctx.symbolic_registry().unwrap().path_manager();
        assert_eq!(paths.paths().len(), 3);
        assert!(paths.path_predicate().unwrap().is_symbolized());
        let branch = &paths.paths()[0];
        assert_eq!(branch.branch_constraints().len(), 2);
        assert_eq!(branch.branch_constraints()[0].is_taken(), input == 0);
        assert_eq!(branch.branch_constraints()[0].source_address(), 0x4004);
    }
}

#[test]
fn every_condition_uses_the_flag_truth_table_and_keeps_native_taken_metadata() {
    for flags in 0u32..16 {
        let n = flags & 8 != 0;
        let z = flags & 4 != 0;
        let c = flags & 2 != 0;
        let v = flags & 1 != 0;
        let truth = [
            z,
            !z,
            c,
            !c,
            n,
            !n,
            v,
            !v,
            c && !z,
            !c || z,
            n == v,
            n != v,
            !z && n == v,
            z || n != v,
            true,
            true,
        ];
        for (encoding, taken) in truth.into_iter().enumerate() {
            let mut ctx = context();
            ctx.set_mode(Mode::PcTrackingSymbolic, false);
            for (name, flag) in [("n", n), ("z", z), ("c", c), ("v", v)] {
                write(&mut ctx, name, u64::from(flag));
            }
            let i = instruction(0x54000100 | encoding as u32, 0x4000);
            ctx.processing(&i).unwrap();
            assert_eq!(value(&mut ctx, "pc"), if taken { 0x4020 } else { 0x4004 });
            assert_eq!(i.borrow().is_condition_taken(), encoding < 14 && taken);
            let registry = ctx.symbolic_registry().unwrap();
            assert_eq!(
                registry.path_manager().paths()[0]
                    .branch_constraints()
                    .len(),
                if encoding < 14 { 2 } else { 1 }
            );
        }
    }
}

#[test]
fn equal_destinations_preserve_both_path_records_even_when_condition_is_false() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    let i = instruction(0x54000020, 0x4000); // B.EQ fallthrough
    ctx.processing(&i).unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x4004);
    assert!(!i.borrow().is_condition_taken());
    let registry = ctx.symbolic_registry().unwrap();
    let paths = registry.path_manager().paths();
    let branches = paths[0].branch_constraints();
    assert_eq!(branches.len(), 2);
    assert!(branches.iter().all(|branch| branch.is_taken()));
    assert_eq!(branches[0].predicate().evaluate(), 0u32.into());
    assert_eq!(branches[1].predicate().evaluate(), 1u32.into());
}

#[test]
fn compare_and_test_branches_cover_w_truncation_and_high_bits() {
    for (opcode, seed, taken) in [
        (0x34000040, 1u64 << 32, true),
        (0x35000040, 1u64 << 32, false),
        (0xb4000040, 1u64 << 32, false),
        (0xb5000040, 1u64 << 32, true),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x0", seed);
        let i = instruction(opcode, 0x4000);
        ctx.processing(&i).unwrap();
        assert_eq!(value(&mut ctx, "pc"), if taken { 0x4008 } else { 0x4004 });
        assert_eq!(i.borrow().is_condition_taken(), taken);
    }
    for bit in [0u32, 31, 32, 63] {
        for nonzero in [false, true] {
            for set in [false, true] {
                let opcode = 0x36000040
                    | ((bit & 32) << 26)
                    | ((bit & 31) << 19)
                    | (u32::from(nonzero) << 24);
                let mut ctx = context();
                write(&mut ctx, "x0", if set { 1u64 << bit } else { 0 });
                let i = instruction(opcode, 0x4000);
                ctx.processing(&i).unwrap();
                let taken = set == nonzero;
                assert_eq!(value(&mut ctx, "pc"), if taken { 0x4008 } else { 0x4004 });
                assert_eq!(i.borrow().is_condition_taken(), taken);
            }
        }
    }
}

#[test]
fn indirect_call_reads_x30_before_overwriting_it_and_ret_does_not_push_a_path() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    write(&mut ctx, "x30", 0x5000);
    let x30 = ctx.register("x30").unwrap();
    ctx.set_register_taint(&x30, true).unwrap();
    let call = instruction(0xd63f03c0, 0x4000); // BLR x30
    ctx.processing(&call).unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x5000);
    assert_eq!(value(&mut ctx, "x30"), 0x4004);
    assert!(call.borrow().is_condition_taken());
    assert_eq!(call.borrow().expressions().len(), 2);
    let ret = instruction(0xd65f03c0, 0x5000);
    ctx.processing(&ret).unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x4004);
    assert!(!ret.borrow().is_condition_taken());
    assert_eq!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .len(),
        1
    );
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("pc").unwrap())
    );
}

#[test]
fn explicit_return_and_direct_branch_have_distinct_metadata_and_paths() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    write(&mut ctx, "x5", 0x6000);
    let ret = instruction(0xd65f00a0, 0x4000); // RET x5
    ctx.processing(&ret).unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x6000);
    assert!(!ret.borrow().is_condition_taken());
    assert!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .is_empty()
    );
    let branch = instruction(0xd61f00a0, 0x4004); // BR x5
    ctx.processing(&branch).unwrap();
    assert!(branch.borrow().is_condition_taken());
    assert_eq!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .len(),
        1
    );
}

#[test]
fn tst_writes_flags_in_native_order_and_clears_only_carry_and_overflow_taint() {
    let mut ctx = context();
    write(&mut ctx, "x0", 1u64 << 63);
    write(&mut ctx, "x1", u64::MAX);
    let x0 = ctx.register("x0").unwrap();
    ctx.set_register_taint(&x0, true).unwrap();
    for name in ["c", "n", "v", "z"] {
        let register = ctx.register(name).unwrap();
        write(&mut ctx, name, 1);
        ctx.set_register_taint(&register, true).unwrap();
    }
    let writes = Rc::new(RefCell::new(Vec::new()));
    let observed = writes.clone();
    ctx.on_register_write(CallbackId(1), move |_, register, _| {
        observed.borrow_mut().push(register.get_name());
        Ok(())
    });
    let i = instruction(0xea01001f, 0x4000); // TST x0,x1
    ctx.processing(&i).unwrap();
    assert_eq!(*writes.borrow(), ["c", "n", "v", "z", "pc"]);
    assert_eq!(
        [
            value(&mut ctx, "c"),
            value(&mut ctx, "n"),
            value(&mut ctx, "v"),
            value(&mut ctx, "z")
        ],
        [0, 1, 0, 0]
    );
    for (name, taint) in [("c", false), ("n", true), ("v", false), ("z", true)] {
        assert_eq!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register(name).unwrap()),
            taint
        );
    }
    assert_eq!(value(&mut ctx, "x0"), 1u64 << 63);
    assert_eq!(value(&mut ctx, "pc"), 0x4004);
}

#[test]
fn a_pc_write_error_preserves_link_publication_before_taint_and_paths() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    write(&mut ctx, "pc", 0x7000);
    let link = ctx.register("x30").unwrap();
    ctx.set_register_taint(&link, true).unwrap();
    ctx.on_register_write(CallbackId(9), |_, register, _| {
        if register.get_name() == "pc" {
            Err("stop-pc".into())
        } else {
            Ok(())
        }
    });
    let call = instruction(0x94000004, 0x4000);
    assert_eq!(ctx.processing(&call).unwrap_err(), "stop-pc");
    assert_eq!(value(&mut ctx, "x30"), 0x4004);
    assert_eq!(value(&mut ctx, "pc"), 0x7000);
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&link));
    assert!(!call.borrow().is_condition_taken());
    assert_eq!(call.borrow().expressions().len(), 1);
    let pc = ctx.register("pc").unwrap();
    assert_eq!(ctx.register_ast(&pc).unwrap().evaluate(), 0x4010u32.into());
    assert!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .is_empty()
    );
}

#[test]
fn prepared_taken_state_is_sticky_and_no_extra_next_pc_is_generated() {
    let mut ctx = context();
    let i = instruction(0x54000100, 0x4000);
    ctx.disassemble(&mut i.borrow_mut()).unwrap();
    i.borrow_mut().set_condition_taken(true);
    write(&mut ctx, "z", 0);
    ctx.build_semantics(&i).unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x4004);
    assert!(i.borrow().is_condition_taken());
    assert_eq!(i.borrow().expressions().len(), 1);
    assert_eq!(
        i.borrow().expressions()[0].comment(),
        "B operation - Program Counter"
    );
}

#[test]
fn a_controlflow_guard_runs_after_branch_effects_and_before_the_next_instruction() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    let mut invalid = block(&[0x14000008, 0xd503201f]);
    assert_eq!(
        ctx.processing_block(&mut invalid, 0x4000).unwrap_err(),
        "IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction."
    );
    assert_eq!(value(&mut ctx, "pc"), 0x4020);
    assert_eq!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .len(),
        1
    );
    assert!(invalid.instructions()[1].expressions().is_empty());
}

#[test]
fn scoped_callbacks_can_execute_a_prepared_branch_on_the_active_owner() {
    let mut ctx = context();
    write(&mut ctx, "x0", 0);
    let mut program = block(&[0xb4000040]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    let program = RefCell::new(program);
    let called = Rc::new(Cell::new(false));
    let seen = called.clone();
    ctx.on_register_read(CallbackId(9), move |owner, _| {
        if !seen.replace(true) {
            owner.build_semantics_block(&mut program.borrow_mut())?;
        }
        Ok(())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert!(called.get());
    assert_eq!(value(&mut ctx, "pc"), 0x4008);
}

#[test]
fn branch_paths_use_the_simplified_expression_but_taken_uses_the_original_condition() {
    let mut ctx = context();
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    write(&mut ctx, "z", 1);
    ctx.on_symbolic_simplification(CallbackId(4), |owner, node| {
        Ok(Some(AstContext::bitvector(
            &owner.ast_context(),
            0x5000u32.into(),
            node.unwrap().bitvector_size(),
        )?))
    });
    let branch = instruction(0x54000100, 0x4000);
    ctx.processing(&branch).unwrap();
    assert_eq!(value(&mut ctx, "pc"), 0x5000);
    assert!(branch.borrow().is_condition_taken());
    let registry = ctx.symbolic_registry().unwrap();
    let paths = registry.path_manager().paths();
    assert_eq!(paths[0].branch_constraints().len(), 1);
    assert_eq!(
        paths[0].branch_constraints()[0].destination_address(),
        0x5000
    );
}

#[test]
fn malformed_prepared_controlflow_operands_return_errors_before_pre_ir() {
    for kind in [16, 21, 22, 27, 34, 35, 381, 383, 473] {
        let mut ctx = context();
        let i = instruction(0xd503201f, 0x4000);
        ctx.processing(&i).unwrap();
        let expressions = i.borrow().expressions().len();
        i.borrow_mut().set_instruction_type(kind);
        assert!(
            ctx.build_semantics(&i)
                .unwrap_err()
                .contains("malformed integer operands")
        );
        assert_eq!(i.borrow().expressions().len(), expressions);
    }
}
