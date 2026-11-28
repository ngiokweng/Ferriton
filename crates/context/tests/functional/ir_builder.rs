//! Complete IR-builder lifecycle, cleanup, ownership and executable caller contracts.

use ferriton_architecture_values_core::{Immediate, Register};
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, MemoryAccess, OperandWrapper,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::BinaryOp;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn context() -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    owner
}
fn instruction(address: u64) -> InstructionHandle {
    let mut value = Instruction::default();
    value.set_address(address);
    Rc::new(RefCell::new(value))
}

#[test]
fn guards_precede_borrows_and_builder_views_leave_engines_owned() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let inst = instruction(0);
    let borrow = inst.borrow_mut();
    let guard = "Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first.";
    assert!(matches!(owner.ir_builder(),Err(e) if e==guard));
    assert_eq!(owner.pre_ir_init(&inst).unwrap_err(), guard);
    assert_eq!(owner.post_ir_init(&inst).unwrap_err(), guard);
    drop(borrow);
    owner.set_architecture(Architecture::Aarch64);
    {
        let _view = owner.ir_builder()?;
    }
    assert!(owner.symbolic_expressions()?.is_empty());
    owner.remove_engines();
    assert!(matches!(owner.ir_builder(),Err(e) if e==guard));
    owner.init_engines()?;
    owner.ir_builder()?.pre_ir_init(&inst)?;
    Ok(())
}

#[test]
fn pre_clears_five_effect_sets_without_removing_registry_or_sticky_metadata() -> Result<(), String>
{
    let mut owner = context();
    let inst = instruction(0x4000);
    let r = owner.register("x0")?;
    let mem = MemoryAccess::new(0x1000, 8)?;
    let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 64)?;
    let expression = owner.create_volatile_expression(&inst, Some(&node), "retained".into())?;
    {
        let mut i = inst.borrow_mut();
        i.loads_mut().insert(&mem, Some(&node));
        i.stores_mut().insert(&mem, Some(&node));
        i.reads_mut().insert(&r, Some(&node));
        i.writes_mut().insert(&r, Some(&node));
        i.immediates_mut()
            .insert(&Immediate::new(7, 8)?, Some(&node));
        i.set_undefined_register(&r);
        i.set_taint(true);
        i.set_condition_taken(true);
    }
    owner.on_register_read(CallbackId(1), |_, _| Err("unexpected read".into()));
    owner.ir_builder()?.pre_ir_init(&inst)?;
    let i = inst.borrow();
    assert!(
        i.expressions().is_empty()
            && i.loads().is_empty()
            && i.stores().is_empty()
            && i.reads().is_empty()
            && i.writes().is_empty()
            && i.immediates().is_empty()
    );
    assert!(i.is_tainted() && i.is_condition_taken());
    assert_eq!(i.undefined_registers().count(), 1);
    assert!(owner.symbolic_expressions()?.contains_key(&expression.id()));
    Ok(())
}

#[test]
fn pre_reads_pc_after_publication_and_leaves_operand_lea_untouched() -> Result<(), String> {
    let mut owner = context();
    let inst = instruction(0);
    let pc = owner.register("pc")?;
    let root = AstContext::bitvector(&owner.ast_context(), 99u32.into(), 64)?;
    let mut mem = MemoryAccess::new(0x1000, 8)?;
    mem.set_lea(Some(&root));
    inst.borrow_mut()
        .operands_mut()
        .push(OperandWrapper::from_memory(&mem));
    owner.create_volatile_expression(&inst, Some(&root), "old".into())?;
    let observed = Rc::new(Cell::new(false));
    let seen = observed.clone();
    let live = inst.clone();
    owner.on_register_read(CallbackId(1), move |scope, register| {
        assert!(live.borrow().expressions().is_empty());
        assert_eq!(live.borrow().address(), 0);
        seen.set(true);
        scope.write_register(register, &0x6000u32.into(), false)
    });
    owner.pre_ir_init(&inst)?;
    assert!(observed.get());
    assert_eq!(inst.borrow().address(), 0x6000);
    assert_eq!(
        inst.borrow().operands()[0]
            .memory()
            .lea()
            .unwrap()
            .evaluate(),
        99u32.into()
    );
    assert_eq!(owner.read_register(&pc, false)?, 0x6000u32.into());
    Ok(())
}

#[test]
fn pre_callback_failure_retains_clearing_and_native_sticky_suppression() -> Result<(), String> {
    let mut owner = context();
    let inst = instruction(0);
    let pc = owner.register("pc")?;
    owner.write_register(&pc, &0x7000u32.into(), false)?;
    let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 64)?;
    owner.create_volatile_expression(&inst, Some(&root), "old".into())?;
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    owner.on_register_read(CallbackId(1), move |_, _| {
        count.set(count.get() + 1);
        Err("PC unavailable".into())
    });
    assert_eq!(owner.pre_ir_init(&inst).unwrap_err(), "PC unavailable");
    assert!(inst.borrow().expressions().is_empty());
    assert_eq!(inst.borrow().address(), 0);
    owner.pre_ir_init(&inst)?;
    assert_eq!(calls.get(), 1);
    assert_eq!(inst.borrow().address(), 0x7000);
    Ok(())
}

#[test]
fn symbolized_collection_covers_every_effect_class_and_lea() -> Result<(), String> {
    let mut owner = context();
    let inst = instruction(0);
    let r = owner.register("x0")?;
    let r1 = owner.register("x1")?;
    let variable = owner.symbolize_register(&r, "input".into())?;
    let source = owner.register_ast(&r)?;
    let constant = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 64)?;
    let expression = owner.create_register_expression(&inst, &source, &r1, "symbolic".into())?;
    let concrete = owner.create_volatile_expression(&inst, Some(&constant), "concrete".into())?;
    {
        let mut i = inst.borrow_mut();
        for (address, node) in [(0x1000, &source), (0x1010, &constant)] {
            let mut mem = MemoryAccess::new(address, 8)?;
            mem.set_lea(Some(node));
            i.loads_mut().insert(&mem, Some(node));
            i.stores_mut().insert(&mem, Some(node));
            i.immediates_mut()
                .insert(&Immediate::new(address, 8)?, Some(node));
            i.operands_mut().push(OperandWrapper::from_memory(&mem));
        }
        i.reads_mut().insert(&r, Some(&source));
        i.reads_mut().insert(&r1, Some(&constant));
        i.reads_mut().insert(&Register::default(), None);
        i.writes_mut().insert(&r, Some(&constant));
    }
    owner.set_mode(Mode::OnlyOnSymbolized, true);
    owner.ir_builder()?.post_ir_init(&inst)?;
    let i = inst.borrow();
    assert_eq!(
        (
            i.reads().len(),
            i.writes().len(),
            i.loads().len(),
            i.stores().len(),
            i.immediates().len()
        ),
        (1, 1, 1, 1, 1)
    );
    assert!(i.operands()[0].memory().lea().is_some());
    assert!(i.operands()[1].memory().lea().is_none());
    assert_eq!(i.expressions().len(), 1);
    assert_eq!(i.expressions()[0].id(), expression.id());
    let registry = owner.symbolic_expressions()?;
    assert!(registry.contains_key(&expression.id()));
    assert!(!registry.contains_key(&concrete.id()));
    assert_eq!(i.address(), 0);
    drop(variable);
    Ok(())
}

#[test]
fn taint_collection_preserves_sticky_and_expression_taint() -> Result<(), String> {
    for (sticky, tainted) in [(false, false), (true, false), (false, true)] {
        let mut owner = context();
        let inst = instruction(0x4000);
        let node = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 64)?;
        let expression = owner.create_volatile_expression(&inst, Some(&node), "value".into())?;
        expression.set_tainted(tainted);
        inst.borrow_mut().set_taint(sticky);
        let mut mem = MemoryAccess::new(0x1000, 8)?;
        mem.set_lea(Some(&node));
        inst.borrow_mut()
            .operands_mut()
            .push(OperandWrapper::from_memory(&mem));
        owner.set_mode(Mode::OnlyOnTainted, true);
        owner.post_ir_init(&inst)?;
        assert_eq!(inst.borrow().is_tainted(), sticky || tainted);
        assert_eq!(
            inst.borrow().expressions().len(),
            usize::from(sticky || tainted)
        );
        assert_eq!(
            inst.borrow().operands()[0].memory().lea().is_some(),
            sticky || tainted
        );
        owner.post_ir_init(&inst)?;
    }
    Ok(())
}

#[test]
fn symbolic_mode_wins_over_taint_and_post_never_runs_pre() -> Result<(), String> {
    let mut owner = context();
    let inst = instruction(0);
    let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 64)?;
    let expr = owner.create_volatile_expression(&inst, Some(&root), "tainted concrete".into())?;
    expr.set_tainted(true);
    owner.on_register_read(CallbackId(1), |_, _| Err("post must not read PC".into()));
    owner.set_mode(Mode::OnlyOnTainted, true);
    owner.set_mode(Mode::OnlyOnSymbolized, true);
    owner.post_ir_init(&inst)?;
    assert!(inst.borrow().is_tainted());
    assert!(inst.borrow().expressions().is_empty());
    assert_eq!(inst.borrow().address(), 0);
    assert!(!owner.symbolic_expressions()?.contains_key(&expr.id()));
    Ok(())
}

#[test]
fn callback_scope_borrows_builder_and_can_reenter_lifecycle() -> Result<(), String> {
    let mut owner = context();
    let inst = instruction(0x5000);
    let live = inst.clone();
    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    owner.on_symbolic_simplification(CallbackId(1), move |scope, node| {
        scope.ir_builder()?.pre_ir_init(&live)?;
        scope.ir_builder()?.post_ir_init(&live)?;
        calls.set(calls.get() + 1);
        Ok(node.cloned())
    });
    let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 64)?;
    owner.new_expression(Some(&root), "trigger".into())?;
    assert_eq!(count.get(), 1);
    assert_eq!(inst.borrow().address(), 0x5000);
    Ok(())
}

#[test]
fn borrowed_builder_preserves_first_fault_and_block_branch_order() -> Result<(), String> {
    let mut owner = context();
    let pc = owner.register("pc")?;
    let mut bad = Instruction::default();
    bad.set_address(0x4000);
    let mut nop = Instruction::at(0x4004, &[0x1f, 0x20, 3, 0xd5])?;
    owner.disassemble(&mut nop)?;
    let mut block = BasicBlock::new();
    block.add(&bad);
    block.add(&nop);
    assert_eq!(
        owner.ir_builder()?.build_semantics_block(&mut block)?,
        ExecutionFault::UndefinedInstruction
    );
    assert!(block.instructions()[1].expressions().is_empty());
    let mut branch = Instruction::at(0x4000, &0x14000002u32.to_le_bytes())?;
    owner.disassemble(&mut branch)?;
    let mut block = BasicBlock::new();
    block.add(&branch);
    block.add(&nop);
    assert_eq!(
        owner
            .ir_builder()?
            .build_semantics_block(&mut block)
            .unwrap_err(),
        "IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction."
    );
    assert_eq!(owner.read_register(&pc, false)?, 0x4008u32.into());
    assert!(block.instructions()[1].expressions().is_empty());
    Ok(())
}

#[test]
fn complete_custom_ir_programs_preserve_symbolic_flow_on_all_arm_targets() -> Result<(), String> {
    for (architecture, thumb) in [
        (Architecture::Aarch64, false),
        (Architecture::Arm32, false),
        (Architecture::Arm32, true),
    ] {
        let mut owner = ArmContext::new();
        owner.set_architecture(architecture);
        owner.set_thumb(thumb);
        let a64 = architecture == Architecture::Aarch64;
        let size = if a64 { 8 } else { 4 };
        let input = owner.register(if a64 { "x0" } else { "r0" })?;
        let output = owner.register(if a64 { "x1" } else { "r1" })?;
        let result = owner.register(if a64 { "x2" } else { "r2" })?;
        owner.write_register(&input, &37u32.into(), false)?;
        let variable = owner.symbolize_register(&input, "input".into())?;
        let inst = instruction(0x4000);
        owner.ir_builder()?.pre_ir_init(&inst)?;
        let source = owner.register_ast(&input)?;
        let five = AstContext::bitvector(&owner.ast_context(), 5u32.into(), size * 8)?;
        let sum = AstContext::binary(&owner.ast_context(), BinaryOp::Add, &source, &five)?;
        let expr = owner.create_register_expression(&inst, &sum, &output, "custom".into())?;
        let mem = MemoryAccess::new(0x1000, size)?;
        let store = owner.create_memory_expression(&inst, &sum, &mem, "store".into())?;
        owner.ir_builder()?.post_ir_init(&inst)?;
        let code: u32 = if a64 {
            0x91000422
        } else if thumb {
            0x1c4a
        } else {
            0xe2812001
        };
        let consumer = Rc::new(RefCell::new(Instruction::at(
            0x8000,
            &code.to_le_bytes()[..if thumb { 2 } else { 4 }],
        )?));
        assert_eq!(owner.processing(&consumer)?, ExecutionFault::NoFault);
        assert_eq!(owner.read_register(&result, false)?, 43u32.into());
        assert_eq!(owner.read_memory(&mem, false)?, 42u32.into());
        assert!(owner.symbolic_register(&result)?.unwrap().is_symbolized());
        assert!(consumer.borrow().is_symbolized());
        drop((variable, expr, store));
    }
    Ok(())
}
