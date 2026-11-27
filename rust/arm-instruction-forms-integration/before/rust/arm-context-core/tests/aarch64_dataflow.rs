//! Public, binding-free execution workloads and native error-order contracts.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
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
    let values = words
        .iter()
        .map(|word| {
            let mut i = Instruction::default();
            i.set_opcode(&word.to_le_bytes()).unwrap();
            i
        })
        .collect::<Vec<_>>();
    BasicBlock::from_instructions(&values)
}

fn value(ctx: &mut ArmContext, name: &str) -> u64 {
    let reg = ctx.register(name).unwrap();
    ctx.read_register(&reg, false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}

fn write(ctx: &mut ArmContext, name: &str, n: u64) {
    let reg = ctx.register(name).unwrap();
    ctx.write_register(&reg, &n.into(), false).unwrap();
}

fn seed_memory(ctx: &mut ArmContext) {
    write(ctx, "x10", 0x1000);
    write(ctx, "x11", 0x1020);
    write(ctx, "x1", 7);
    ctx.write_memory(&MemoryAccess::new(0x1000, 8).unwrap(), &10u32.into(), false)
        .unwrap();
}

#[test]
fn a_symbolic_tainted_memory_to_memory_program_is_usable_without_python() {
    let mut ctx = context();
    seed_memory(&mut ctx);
    let input = MemoryAccess::new(0x1000, 8).unwrap();
    ctx.symbolize_memory(&mut input.clone(), "input-memory".into())
        .unwrap();
    let x1 = ctx.register("x1").unwrap();
    ctx.symbolize_register(&x1, "input-register".into())
        .unwrap();
    ctx.set_register_taint(&x1, true).unwrap();
    let mut program = block(&[0xf9400140, 0x8b010002, 0xf9000162, 0xd503201f]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    let mut output = MemoryAccess::new(0x1020, 8).unwrap();
    assert_eq!(ctx.read_memory(&output, false).unwrap(), 17u32.into());
    assert_eq!(value(&mut ctx, "pc"), 0x4010);
    assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
    assert!(program.instructions()[1].is_tainted());
    assert_eq!(program.instructions()[2].stores().len(), 1);
    assert!(
        ctx.symbolic_registry()
            .unwrap()
            .path_manager()
            .paths()
            .is_empty()
    );
}

#[test]
fn integer_carry_overflow_sign_and_zero_flags_cover_both_widths() {
    for (wide, a, b, sub, expected, flags) in [
        (true, u64::MAX, 1, false, 0, [1, 0, 0, 1]),
        (true, i64::MAX as u64, 1, false, 1u64 << 63, [0, 1, 1, 0]),
        (true, 0, 1, true, u64::MAX, [0, 1, 0, 0]),
        (false, u32::MAX as u64, 1, false, 0, [1, 0, 0, 1]),
        (false, i32::MAX as u64, 1, false, 1u64 << 31, [0, 1, 1, 0]),
        (false, 0, 1, true, u32::MAX as u64, [0, 1, 0, 0]),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x0", a);
        write(&mut ctx, "x1", b);
        let opcode = 0x2b010002 | (u32::from(wide) << 31) | (u32::from(sub) << 30);
        let mut program = block(&[opcode]);
        ctx.processing_block(&mut program, 0x4000).unwrap();
        assert_eq!(value(&mut ctx, "x2"), expected);
        assert_eq!(
            [
                value(&mut ctx, "c"),
                value(&mut ctx, "n"),
                value(&mut ctx, "v"),
                value(&mut ctx, "z")
            ],
            flags
        );
    }
}

#[test]
fn constant_building_and_movk_preserve_other_lanes_and_destination_taint() {
    let mut ctx = context();
    let mut first = block(&[0xd2a24680]);
    ctx.processing_block(&mut first, 0x4000).unwrap();
    let x0 = ctx.register("x0").unwrap();
    ctx.set_register_taint(&x0, true).unwrap();
    let mut rest = block(&[0xf2f579a0]);
    ctx.processing_block(&mut rest, 0x4004).unwrap();
    assert_eq!(value(&mut ctx, "x0"), 0xabcd000012340000);
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&x0));
}

#[test]
fn loads_and_stores_publish_base_writeback_after_the_access() {
    for (opcode, expected) in [(0xf8408540, 10), (0xf8408d40, 0)] {
        let mut ctx = context();
        seed_memory(&mut ctx);
        let mut program = block(&[opcode]);
        ctx.processing_block(&mut program, 0x4000).unwrap();
        assert_eq!(value(&mut ctx, "x10"), 0x1008);
        assert_eq!(value(&mut ctx, "x0"), expected);
        assert_eq!(program.instructions()[0].loads().len(), 1);
    }
}

#[test]
fn callback_scoped_block_execution_uses_the_actual_context() {
    let mut ctx = context();
    seed_memory(&mut ctx);
    let called = Rc::new(Cell::new(false));
    let seen = called.clone();
    ctx.on_register_read(CallbackId(900), move |owner, _| {
        let mut program = block(&[0xf9400140, 0x8b010002, 0xf9000162]);
        owner.processing_block(&mut program, 0x4000)?;
        seen.set(true);
        Ok(())
    });
    let trigger = ctx.register("x20").unwrap();
    ctx.read_register(&trigger, true).unwrap();
    assert!(called.get());
    assert_eq!(value(&mut ctx, "x2"), 17);
    assert_eq!(
        ctx.read_memory(&MemoryAccess::new(0x1020, 8).unwrap(), false)
            .unwrap(),
        17u32.into()
    );
}

#[test]
fn a_late_decode_error_executes_none_of_a_block() {
    let mut ctx = context();
    write(&mut ctx, "pc", 0x7000);
    write(&mut ctx, "x2", 0x55);
    let mut program = block(&[0x91000402, 0xffffffff]);
    assert!(ctx.processing_block(&mut program, 0x4000).is_err());
    assert_eq!(value(&mut ctx, "pc"), 0x7000);
    assert_eq!(value(&mut ctx, "x2"), 0x55);
    assert_eq!(program.instructions()[0].instruction_type(), 6);
    assert!(program.instructions()[0].expressions().is_empty());
}

#[test]
fn a_store_callback_error_retains_prior_instruction_work_and_symbolic_bytes() {
    let mut ctx = context();
    seed_memory(&mut ctx);
    ctx.on_memory_write(CallbackId(9), |_, _, _| Err("stop-store".into()));
    let mut program = block(&[0xf9400140, 0x8b010002, 0xf9000162, 0xd503201f]);
    assert_eq!(
        ctx.processing_block(&mut program, 0x4000).unwrap_err(),
        "stop-store"
    );
    assert_eq!(value(&mut ctx, "x2"), 17);
    assert_eq!(value(&mut ctx, "pc"), 0x4008);
    assert_eq!(
        ctx.read_memory(&MemoryAccess::new(0x1020, 8).unwrap(), false)
            .unwrap(),
        0u32.into()
    );
    assert!(program.instructions()[3].expressions().is_empty());
    assert_eq!(program.instructions()[2].stores().len(), 1);
}

#[test]
fn prepared_execution_does_not_decode_the_opcode_again() {
    let mut ctx = context();
    write(&mut ctx, "x0", 10);
    let mut program = block(&[0x91000402]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    program.instructions_mut()[0]
        .set_opcode(&0xffffffffu32.to_le_bytes())
        .unwrap();
    ctx.build_semantics_block(&mut program).unwrap();
    assert_eq!(value(&mut ctx, "x2"), 11);
}

#[test]
fn native_invalid_fault_stops_prepared_block_before_later_nop() {
    let mut ctx = context();
    write(&mut ctx, "pc", 0x7000);
    let mut program = block(&[0xd503201f, 0xd503201f]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    program.instructions_mut()[0].set_instruction_type(0);
    assert_eq!(
        ctx.build_semantics_block(&mut program).unwrap(),
        ExecutionFault::UndefinedInstruction
    );
    assert_eq!(value(&mut ctx, "pc"), 0x7000);
    assert!(program.instructions()[1].expressions().is_empty());
}

#[test]
fn native_control_flow_block_guard_runs_after_completed_instruction_effects() {
    let mut ctx = context();
    let mut program = block(&[0xd503201f, 0xd503201f]);
    ctx.disassemble_block(&mut program, 0x4000).unwrap();
    program.instructions_mut()[0].set_control_flow(true);
    assert_eq!(
        ctx.build_semantics_block(&mut program).unwrap_err(),
        "IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction."
    );
    assert_eq!(value(&mut ctx, "pc"), 0x4004);
    assert!(!program.instructions()[0].expressions().is_empty());
    assert!(program.instructions()[1].expressions().is_empty());
}

#[test]
fn empty_blocks_still_guard_context_and_configured_empty_blocks_succeed() {
    let mut empty = block(&[]);
    let mut ctx = ArmContext::new();
    assert_eq!(
        ctx.processing_block(&mut empty, 0).unwrap_err(),
        "Context::checkArchitecture(): You must define an architecture."
    );
    assert_eq!(
        ctx.build_semantics_block(&mut empty).unwrap_err(),
        "Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first."
    );
    ctx.set_architecture(Architecture::Aarch64);
    assert_eq!(
        ctx.processing_block(&mut empty, 0).unwrap(),
        ExecutionFault::NoFault
    );
}

#[test]
fn unported_instructions_are_distinct_from_native_faults_and_do_not_clear_effects() {
    let mut ctx = context();
    let mut program = block(&[0xd503201f]);
    ctx.processing_block(&mut program, 0x4000).unwrap();
    let mut inst = program.instructions_mut().remove(0);
    let effects = inst.expressions().len();
    // UXTB is now supported; YIELD still exercises rejection before IR effects clear.
    inst.set_opcode(&0xd503203fu32.to_le_bytes()).unwrap();
    let inst: InstructionHandle = Rc::new(RefCell::new(inst));
    assert!(
        ctx.processing(&inst)
            .unwrap_err()
            .contains("outside the supported integer execution domain")
    );
    assert_eq!(inst.borrow().expressions().len(), effects);
}

#[test]
fn flag_writes_precede_pc_and_receive_the_arithmetic_taint() {
    let mut ctx = context();
    let x1 = ctx.register("x1").unwrap();
    ctx.set_register_taint(&x1, true).unwrap();
    let writes = Rc::new(RefCell::new(Vec::new()));
    let seen = writes.clone();
    ctx.on_register_write(CallbackId(1), move |_, r, _| {
        seen.borrow_mut().push(r.get_name());
        Ok(())
    });
    let mut program = block(&[0xab010002]);
    ctx.processing_block(&mut program, 0x4000).unwrap();
    assert_eq!(*writes.borrow(), ["x2", "c", "n", "v", "z", "pc"]);
    for name in ["x2", "c", "n", "v", "z"] {
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register(name).unwrap())
        );
    }
}

#[test]
fn malformed_prepared_integer_operands_return_an_error_instead_of_panicking() {
    let mut ctx = context();
    let mut i = Instruction::default();
    i.set_instruction_type(6);
    let i = Rc::new(RefCell::new(i));
    assert!(
        ctx.build_semantics(&i)
            .unwrap_err()
            .contains("malformed integer operands")
    );
}
