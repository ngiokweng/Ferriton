//! Binding-free checks of NOP execution, common IR ordering and safe migration boundaries.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, InstructionHandle, NopFault,
};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, OperandWrapper};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context(arch: Architecture, thumb: bool) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    ctx.set_thumb(thumb);
    ctx
}

fn prepared(arch: Architecture, address: u64, size: u32) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_instruction_type(if arch == Architecture::Arm32 { 42 } else { 458 });
    value.set_address(address);
    value.set_size(size);
    Rc::new(RefCell::new(value))
}

fn opcode(ctx: &ArmContext) -> &'static [u8] {
    if ctx.architecture() == Some(Architecture::Aarch64) {
        &[0x1f, 0x20, 3, 0xd5]
    } else if ctx.is_thumb() {
        &[0, 0xbf]
    } else {
        &[0, 0xf0, 0x20, 0xe3]
    }
}

fn seed_effects(ctx: &mut ArmContext, inst: &InstructionHandle) -> Result<(), String> {
    let reg = ctx.register(if ctx.architecture() == Some(Architecture::Aarch64) {
        "x0"
    } else {
        "r0"
    })?;
    let node = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8)?;
    let expr = ctx.new_expression(Some(&node), "old".into())?;
    let mut inst = inst.borrow_mut();
    inst.reads_mut().insert(&reg, Some(&node));
    inst.add_symbolic_expression(Some(&expr))?;
    Ok(())
}

#[test]
fn native_guards_precede_shared_borrow_conflicts() {
    let mut ctx = ArmContext::new();
    let inst = prepared(Architecture::Arm32, 0, 4);
    let _borrow = inst.borrow_mut();
    assert_eq!(
        ctx.process_nop(&inst).unwrap_err(),
        "Context::checkArchitecture(): You must define an architecture."
    );
    assert_eq!(
        ctx.build_nop_semantics(&inst).unwrap_err(),
        "Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first."
    );
}

#[test]
fn configured_borrow_conflicts_return_errors_without_mutation() {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    let borrow = inst.borrow();
    for result in [ctx.process_nop(&inst), ctx.build_nop_semantics(&inst)] {
        assert_eq!(
            result.unwrap_err(),
            "Instruction is already borrowed during NOP semantics."
        );
    }
    assert_eq!(borrow.address(), 0x1000);
}

#[test]
fn every_cpu_processes_real_nop_with_symbolic_pc_and_untaint() -> Result<(), String> {
    for (arch, thumb) in [
        (Architecture::Arm32, false),
        (Architecture::Arm32, true),
        (Architecture::Aarch64, false),
    ] {
        let mut ctx = context(arch, thumb);
        let pc = ctx.register("pc")?;
        ctx.set_register_taint(&pc, true)?;
        let inst = prepared(arch, 0x1000, 0);
        inst.borrow_mut().set_opcode(opcode(&ctx))?;
        assert_eq!(ctx.process_nop(&inst)?, NopFault::NoFault);
        let expected = if thumb { 0x1002u32 } else { 0x1004 };
        assert_eq!(ctx.read_register(&pc, false)?, expected.into());
        let expr = ctx.symbolic_register(&pc)?.ok_or("missing PC owner")?;
        assert_eq!(expr.root()?.evaluate(), expected.into());
        assert_eq!(expr.comment(), "Program Counter");
        assert!(!ctx.taint_engine()?.is_register_tainted(&pc));
        assert!(!expr.is_tainted());
        assert_eq!(inst.borrow().writes().len(), 1);
        assert_eq!(inst.borrow().expressions().len(), 1);
        assert!(ctx.symbolic_registry()?.path_manager().paths().is_empty());
    }
    Ok(())
}

#[test]
fn prepared_sizes_wrap_without_reading_opcode_or_stored_architecture() -> Result<(), String> {
    for arch in [Architecture::Arm32, Architecture::Aarch64] {
        for (address, size) in [
            (u64::MAX, 1),
            (u64::MAX, 4),
            (0x1001, 0),
            (0x1000, u32::MAX),
        ] {
            let mut ctx = context(arch, false);
            let pc = ctx.register("pc")?;
            let inst = prepared(arch, address, size);
            inst.borrow_mut().set_architecture(99);
            let expected = address.wrapping_add(u64::from(size));
            let expected = if arch == Architecture::Arm32 {
                expected & u64::from(u32::MAX)
            } else {
                expected
            };
            ctx.build_nop_semantics(&inst)?;
            let expr = ctx.symbolic_register(&pc)?.ok_or("missing PC owner")?;
            assert_eq!(expr.root()?.evaluate(), expected.into());
            assert_eq!(
                ctx.read_register(&pc, false)?,
                (if arch == Architecture::Arm32 {
                    expected & !1
                } else {
                    expected
                })
                .into()
            );
            assert_eq!(inst.borrow().architecture(), 99);
            assert_eq!(inst.borrow().size(), size);
            assert_eq!(
                ctx.is_thumb(),
                arch == Architecture::Arm32 && expected & 1 != 0
            );
        }
    }
    Ok(())
}

#[test]
fn prepared_condition_taken_and_sticky_instruction_taint_survive() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    {
        let mut v = inst.borrow_mut();
        v.set_condition(2);
        v.set_condition_taken(true);
        v.set_taint(true);
    }
    ctx.set_mode(Mode::OnlyOnTainted, true);
    ctx.build_nop_semantics(&inst)?;
    assert!(inst.borrow().is_condition_taken());
    assert!(inst.borrow().is_tainted());
    assert_eq!(inst.borrow().condition(), 2);
    assert_eq!(inst.borrow().expressions().len(), 1);
    Ok(())
}

#[test]
fn symbolized_mode_wins_over_tainted_mode_and_concretizes_pc() -> Result<(), String> {
    let mut ctx = context(Architecture::Aarch64, false);
    let pc = ctx.register("pc")?;
    let inst = prepared(Architecture::Aarch64, 0x1000, 4);
    inst.borrow_mut().set_taint(true);
    ctx.set_mode(Mode::OnlyOnSymbolized, true);
    ctx.set_mode(Mode::OnlyOnTainted, true);
    ctx.build_nop_semantics(&inst)?;
    assert!(inst.borrow().is_tainted());
    assert!(inst.borrow().expressions().is_empty());
    assert!(inst.borrow().writes().is_empty());
    assert!(ctx.symbolic_register(&pc)?.is_none());
    assert_eq!(ctx.read_register(&pc, false)?, 0x1004u32.into());
    Ok(())
}

#[test]
fn symbolic_replacement_root_survives_while_concrete_write_is_filtered() -> Result<(), String> {
    let mut ctx = context(Architecture::Aarch64, false);
    let reg = ctx.register("x0")?;
    ctx.write_register(&reg, &0x7000u32.into(), false)?;
    let var = ctx.symbolize_register(&reg, "source".into())?;
    let root = AstContext::variable(&ctx.ast_context(), var)?;
    ctx.on_symbolic_simplification(CallbackId(1), move |_, _| Ok(Some(root.clone())));
    ctx.set_mode(Mode::OnlyOnSymbolized, true);
    let inst = prepared(Architecture::Aarch64, 0x1000, 4);
    ctx.build_nop_semantics(&inst)?;
    assert_eq!(inst.borrow().expressions().len(), 1);
    assert!(inst.borrow().writes().is_empty());
    assert!(inst.borrow().expressions()[0].is_symbolized());
    let pc = ctx.register("pc")?;
    assert_eq!(ctx.read_register(&pc, false)?, 0x7000u32.into());
    Ok(())
}

#[test]
fn unknown_fault_runs_pre_and_post_but_does_not_execute() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let pc = ctx.register("pc")?;
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    seed_effects(&mut ctx, &inst)?;
    inst.borrow_mut().set_instruction_type(0);
    ctx.set_register_taint(&pc, true)?;
    assert_eq!(
        ctx.build_nop_semantics(&inst)?,
        NopFault::UndefinedInstruction
    );
    assert!(inst.borrow().reads().is_empty());
    assert!(inst.borrow().expressions().is_empty());
    assert!(ctx.taint_engine()?.is_register_tainted(&pc));
    assert_eq!(ctx.read_register(&pc, false)?, 0u32.into());
    Ok(())
}

#[test]
fn known_non_nop_is_rejected_before_ir_clear_or_pc_write() -> Result<(), String> {
    let mut ctx = context(Architecture::Aarch64, false);
    let inst = prepared(Architecture::Aarch64, 0x1000, 4);
    seed_effects(&mut ctx, &inst)?;
    inst.borrow_mut().set_instruction_type(1);
    assert_eq!(
        ctx.build_nop_semantics(&inst).unwrap_err(),
        "Context::build_nop_semantics(): Instruction type is outside the NOP migration unit."
    );
    assert_eq!(inst.borrow().reads().len(), 1);
    assert_eq!(inst.borrow().expressions().len(), 1);
    Ok(())
}

#[test]
fn processing_non_nop_keeps_decode_updates_but_does_not_execute() -> Result<(), String> {
    let mut ctx = context(Architecture::Aarch64, false);
    let inst = prepared(Architecture::Aarch64, 0x1000, 4);
    seed_effects(&mut ctx, &inst)?;
    inst.borrow_mut().set_opcode(&[0x20, 0, 0x80, 0xd2])?;
    assert!(ctx.process_nop(&inst).is_err());
    assert!(inst.borrow().disassembly().starts_with("mov"));
    assert_eq!(inst.borrow().expressions().len(), 1);
    assert_eq!(inst.borrow().reads().len(), 1);
    let reg = ctx.register("x0")?;
    assert_eq!(ctx.read_register(&reg, false)?, 0u32.into());
    Ok(())
}

#[test]
fn processing_rejects_oversize_before_decoder_mutations() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 17);
    seed_effects(&mut ctx, &inst)?;
    assert_eq!(
        ctx.process_nop(&inst).unwrap_err(),
        "Instruction::disassemble(): Opcode size exceeds the 16-byte buffer."
    );
    assert_eq!(inst.borrow().reads().len(), 1);
    assert_eq!(inst.borrow().size(), 17);
    Ok(())
}

#[test]
fn lea_failure_precedes_old_semantics_clear() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    seed_effects(&mut ctx, &inst)?;
    let reg = ctx.register("r0")?;
    let mut memory = MemoryAccess::new(0, 4)?;
    *memory.base_mut() = reg;
    inst.borrow_mut()
        .operands_mut()
        .push(OperandWrapper::from_memory(&memory));
    ctx.on_register_read(CallbackId(1), |_, _| Err("lea-stop".into()));
    assert_eq!(ctx.build_nop_semantics(&inst).unwrap_err(), "lea-stop");
    assert_eq!(inst.borrow().reads().len(), 1);
    assert_eq!(inst.borrow().expressions().len(), 1);
    assert!(inst.borrow().operands()[0].memory().lea().is_none());
    Ok(())
}

#[test]
fn pre_ir_read_failure_occurs_after_old_semantics_clear() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0, 4);
    seed_effects(&mut ctx, &inst)?;
    ctx.on_register_read(CallbackId(1), |_, _| Err("pc-stop".into()));
    assert_eq!(ctx.build_nop_semantics(&inst).unwrap_err(), "pc-stop");
    assert!(inst.borrow().reads().is_empty());
    assert!(inst.borrow().expressions().is_empty());
    Ok(())
}

#[test]
fn simplification_failure_consumes_id_without_publishing_pc() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    ctx.on_symbolic_simplification(CallbackId(1), |_, _| Err("simplify-stop".into()));
    assert_eq!(ctx.build_nop_semantics(&inst).unwrap_err(), "simplify-stop");
    let pc = ctx.register("pc")?;
    assert!(ctx.symbolic_register(&pc)?.is_none());
    let root = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 32)?;
    let next = ctx.new_expression_without_callbacks(&root, "after".into())?;
    assert_eq!(next.id(), 1);
    assert!(inst.borrow().expressions().is_empty());
    Ok(())
}

#[test]
fn write_failure_retains_symbolic_owner_but_not_physical_write_or_attachment() -> Result<(), String>
{
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    let pc = ctx.register("pc")?;
    ctx.set_register_taint(&pc, true)?;
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    ctx.on_register_write(CallbackId(1), move |_, _, _| {
        observed.set(observed.get() + 1);
        Err("write-stop".into())
    });
    assert_eq!(ctx.build_nop_semantics(&inst).unwrap_err(), "write-stop");
    let owner = ctx
        .symbolic_register(&pc)?
        .ok_or("missing partial PC owner")?;
    assert_eq!(owner.root()?.evaluate(), 0x1004u32.into());
    assert_eq!(ctx.read_register(&pc, false)?, 0u32.into());
    assert!(ctx.taint_engine()?.is_register_tainted(&pc));
    assert!(inst.borrow().writes().is_empty());
    assert!(inst.borrow().expressions().is_empty());
    ctx.build_nop_semantics(&inst)?;
    assert_eq!(calls.get(), 1);
    assert_eq!(ctx.read_register(&pc, false)?, 0x1004u32.into());
    assert!(!ctx.taint_engine()?.is_register_tainted(&pc));
    Ok(())
}

#[test]
fn callbacks_can_inspect_live_instruction_without_borrow_conflicts() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0, 4);
    inst.borrow_mut().set_opcode(opcode(&ctx))?;
    let count = Rc::new(Cell::new(0));
    {
        let inst = inst.clone();
        let count = count.clone();
        ctx.on_register_read(CallbackId(1), move |_, _| {
            assert!(inst.try_borrow().is_ok());
            count.set(count.get() + 1);
            Ok(())
        });
    }
    {
        let inst = inst.clone();
        ctx.on_symbolic_simplification(CallbackId(2), move |_, node| {
            assert!(inst.try_borrow().is_ok());
            Ok(node.cloned())
        });
    }
    {
        let inst = inst.clone();
        ctx.on_register_write(CallbackId(3), move |_, _, _| {
            assert!(inst.try_borrow().is_ok());
            Ok(())
        });
    }
    ctx.process_nop(&inst)?;
    assert_eq!(count.get(), 2);
    Ok(())
}

#[test]
fn nested_expression_tail_is_the_untainted_returned_factory_expression() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    let fired = Cell::new(false);
    let retained = Rc::new(RefCell::new(None));
    let retained_by_callback = retained.clone();
    ctx.on_symbolic_simplification(CallbackId(1), move |owner, node| {
        if !fired.replace(true) {
            let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 32)?;
            let nested = owner.new_expression(Some(&root), "nested".into())?;
            nested.set_tainted(true);
            *retained_by_callback.borrow_mut() = Some(nested);
        }
        Ok(node.cloned())
    });
    ctx.build_nop_semantics(&inst)?;
    assert_eq!(inst.borrow().expressions().len(), 2);
    assert_eq!(inst.borrow().expressions()[1].comment(), "nested");
    assert!(!inst.borrow().expressions()[1].is_tainted());
    Ok(())
}

#[test]
fn only_on_tainted_clears_lea_but_keeps_memory_operand() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    let mut mem = MemoryAccess::new(0, 4)?;
    *mem.base_mut() = ctx.register("r0")?;
    inst.borrow_mut()
        .operands_mut()
        .push(OperandWrapper::from_memory(&mem));
    ctx.set_mode(Mode::OnlyOnTainted, true);
    ctx.build_nop_semantics(&inst)?;
    assert_eq!(inst.borrow().operands().len(), 1);
    assert!(inst.borrow().operands()[0].memory().lea().is_none());
    assert!(inst.borrow().expressions().is_empty());
    Ok(())
}

#[test]
fn lea_callbacks_can_inspect_operand_and_previous_effects() -> Result<(), String> {
    let mut ctx = context(Architecture::Arm32, false);
    let inst = prepared(Architecture::Arm32, 0x1000, 4);
    seed_effects(&mut ctx, &inst)?;
    let mut mem = MemoryAccess::new(0, 4)?;
    *mem.base_mut() = ctx.register("r0")?;
    inst.borrow_mut()
        .operands_mut()
        .push(OperandWrapper::from_memory(&mem));
    {
        let inst = inst.clone();
        ctx.on_register_read(CallbackId(1), move |_, _| {
            let inst = inst.try_borrow().map_err(|_| "guard spans LEA callback")?;
            assert_eq!(inst.reads().len(), 1);
            assert!(inst.operands()[0].memory().lea().is_none());
            Ok(())
        });
    }
    ctx.build_nop_semantics(&inst)?;
    assert!(inst.borrow().operands()[0].memory().lea().is_some());
    Ok(())
}

#[test]
fn pc_tracking_flag_does_not_control_nop_expression_creation() -> Result<(), String> {
    for enabled in [false, true] {
        let mut ctx = context(Architecture::Aarch64, false);
        ctx.set_mode(Mode::PcTrackingSymbolic, enabled);
        let inst = prepared(Architecture::Aarch64, 0x1000, 4);
        ctx.build_nop_semantics(&inst)?;
        assert_eq!(inst.borrow().expressions().len(), 1);
        assert!(ctx.symbolic_registry()?.path_manager().paths().is_empty());
    }
    Ok(())
}
