//! Public taint flows, independent byte membership and callback owner semantics.

use ferriton_architecture_values_core::Immediate;
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, MemoryAccess, OperandWrapper,
};
use ferriton_modes_core::Mode;
use std::{cell::Cell, collections::BTreeSet, rc::Rc};

fn context(arch: Architecture) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    ctx
}

fn memory(address: u64, size: u32) -> OperandWrapper {
    OperandWrapper::from_memory(&MemoryAccess::new(address, size).unwrap())
}

fn immediate() -> OperandWrapper {
    OperandWrapper::from_immediate(&Immediate::new(7, 1).unwrap())
}

#[test]
fn guards_precede_empty_arguments_and_invalid_propagation_destinations() {
    let donor = context(Architecture::Aarch64);
    let register = donor.register("x0").unwrap();
    let mem = MemoryAccess::default();
    let operand = immediate();
    let mut ctx = ArmContext::new();
    let taint_error = "Context::checkTaint(): Taint engine is undefined, you should define an architecture first.";
    macro_rules! check {
        ($value:expr) => {
            assert_eq!($value.err().as_deref(), Some(taint_error));
        };
    }
    check!(ctx.taint_engine());
    check!(ctx.tainted_memory());
    check!(ctx.tainted_registers());
    check!(ctx.is_tainted(&operand));
    check!(ctx.is_register_tainted(&register));
    check!(ctx.is_memory_tainted(&mem));
    check!(ctx.is_memory_range_tainted(u64::MAX, 0));
    check!(ctx.set_address_taint(0, true));
    check!(ctx.set_taint(&operand, false));
    check!(ctx.set_register_taint(&register, false));
    check!(ctx.set_memory_taint(&mem, true));
    check!(ctx.taint_assignment(&operand, &operand));
    check!(ctx.taint_union(&operand, &operand));
    assert_eq!(
        ctx.tainted_symbolic_expressions().err().as_deref(),
        Some(
            "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
        )
    );
}

#[test]
fn independent_byte_membership_and_parent_aliases_share_the_context_owner() {
    for (architecture, parent, alias) in [
        (Architecture::Aarch64, "x0", "w0"),
        (Architecture::Arm32, "sp", "SP"),
    ] {
        let mut ctx = context(architecture);
        let mut wanted = BTreeSet::new();
        for address in [u64::MAX - 1, u64::MAX, 0, 3, 17] {
            assert!(ctx.set_address_taint(address, true).unwrap());
            wanted.insert(address);
        }
        assert!(!ctx.set_address_taint(3, false).unwrap());
        wanted.remove(&3);
        let wrapped = MemoryAccess::new(u64::MAX, 4).unwrap();
        assert!(ctx.set_memory_taint(&wrapped, true).unwrap());
        wanted.extend([u64::MAX, 0, 1, 2]);
        assert_eq!(
            ctx.tainted_memory()
                .unwrap()
                .iter()
                .copied()
                .collect::<BTreeSet<_>>(),
            wanted
        );
        for origin in [u64::MAX - 2, u64::MAX, 0, 4, 17, 18] {
            for size in 0..8 {
                let expected = wanted
                    .iter()
                    .any(|&byte| byte.wrapping_sub(origin) < u64::from(size));
                assert_eq!(ctx.is_memory_range_tainted(origin, size).unwrap(), expected);
            }
        }
        let parent = ctx.register(parent).unwrap();
        let alias = ctx.register(alias).unwrap();
        assert!(
            ctx.set_taint(&OperandWrapper::from_register(&alias), true)
                .unwrap()
        );
        assert!(ctx.is_register_tainted(&parent).unwrap());
        assert_eq!(
            ctx.tainted_registers().unwrap(),
            std::slice::from_ref(&parent)
        );
        assert!(!ctx.set_register_taint(&parent, false).unwrap());
        assert!(
            !ctx.is_tainted(&OperandWrapper::from_register(&alias))
                .unwrap()
        );
        assert!(ctx.tainted_registers().unwrap().is_empty());
        assert!(!ctx.set_taint(&immediate(), true).unwrap());
        assert!(!ctx.is_tainted(&immediate()).unwrap());
    }
}

#[test]
fn pointer_queries_include_each_metadata_register_without_tainting_raw_bytes() {
    let mut ctx = context(Architecture::Aarch64);
    let pointer = ctx.register("w3").unwrap();
    ctx.set_register_taint(&pointer, true).unwrap();
    for slot in 0..3 {
        let mut empty = MemoryAccess::default();
        match slot {
            0 => *empty.base_mut() = pointer.clone(),
            1 => *empty.index_mut() = pointer.clone(),
            _ => *empty.segment_mut() = pointer.clone(),
        }
        for enabled in [false, true, false] {
            ctx.set_mode(Mode::TaintThroughPointers, enabled);
            assert_eq!(ctx.is_memory_tainted(&empty).unwrap(), enabled);
            assert_eq!(
                ctx.is_tainted(&OperandWrapper::from_memory(&empty))
                    .unwrap(),
                enabled
            );
            assert!(!ctx.is_memory_range_tainted(empty.address(), 0).unwrap());
            assert!(ctx.set_memory_taint(&empty, true).unwrap());
            assert!(ctx.tainted_memory().unwrap().is_empty());
        }
    }
    assert!(ctx.tainted_symbolic_expressions().unwrap().is_empty());
}

#[test]
fn overlapping_propagation_retains_wrapping_live_reads_and_unequal_widths() {
    for union in [false, true] {
        let mut ctx = context(Architecture::Arm32);
        ctx.set_address_taint(u64::MAX - 1, true).unwrap();
        let result = if union {
            ctx.taint_union(&memory(u64::MAX, 1), &memory(u64::MAX - 1, 4))
        } else {
            ctx.taint_assignment(&memory(u64::MAX, 1), &memory(u64::MAX - 1, 4))
        };
        assert!(result.unwrap());
        let expected: BTreeSet<_> = if union {
            [u64::MAX - 1, u64::MAX].into_iter().collect()
        } else {
            [u64::MAX - 1, u64::MAX, 0, 1, 2].into_iter().collect()
        };
        assert_eq!(
            ctx.tainted_memory()
                .unwrap()
                .iter()
                .copied()
                .collect::<BTreeSet<_>>(),
            expected
        );
        let snapshot = ctx.tainted_memory().unwrap().clone();
        assert_eq!(
            ctx.taint_assignment(&immediate(), &memory(0, 1))
                .err()
                .as_deref(),
            Some("TaintEngine::taintAssignment(): Invalid operands.")
        );
        assert_eq!(
            ctx.taint_union(&immediate(), &memory(0, 1))
                .err()
                .as_deref(),
            Some("TaintEngine::taintUnion(): Invalid operands.")
        );
        assert_eq!(ctx.tainted_memory().unwrap(), &snapshot);
    }
}

#[test]
fn expression_flags_are_live_and_distinct_from_membership_and_weak_registry_entries() {
    for array in [false, true] {
        let mut ctx = context(Architecture::Arm32);
        ctx.set_mode(Mode::MemoryArray, array);
        let target = MemoryAccess::new(0x1000, 2).unwrap();
        ctx.write_memory(&target, &0x2917u32.into(), false).unwrap();
        ctx.symbolize_memory_area(target.address(), 2).unwrap();
        let old = ctx.symbolic_memory_byte(0x1000).unwrap().unwrap();
        old.set_tainted(true);
        ctx.symbolize_memory_area(0x1000, 1).unwrap();
        let live = ctx.symbolic_memory_byte(0x1000).unwrap().unwrap();
        live.set_tainted(true);
        let pointer = ctx.register("r2").unwrap();
        ctx.set_register_taint(&pointer, true).unwrap();
        ctx.set_mode(Mode::TaintThroughPointers, true);
        let mut source = MemoryAccess::new(0x2000, 2).unwrap();
        *source.base_mut() = pointer;
        assert!(
            ctx.taint_assignment(
                &OperandWrapper::from_memory(&target),
                &OperandWrapper::from_memory(&source)
            )
            .unwrap()
        );
        assert!(ctx.is_memory_tainted(&target).unwrap());
        assert!(old.is_tainted());
        assert!(!live.is_tainted());
        live.set_tainted(true);
        let listed = ctx.tainted_symbolic_expressions().unwrap();
        assert!(listed.iter().any(|expression| expression.id() == live.id()));
        assert!(
            !ctx.taint_union(&OperandWrapper::from_memory(&target), &immediate())
                .unwrap()
        );
        assert!(ctx.is_memory_range_tainted(0x1000, 2).unwrap());
        assert!(!live.is_tainted());
        assert!(
            !listed
                .iter()
                .find(|expression| expression.id() == live.id())
                .unwrap()
                .is_tainted()
        );
        assert_eq!(ctx.read_memory(&target, false).unwrap(), 0x2917u32.into());

        let node = AstContext::bitvector(&ctx.ast_context(), 3u32.into(), 8).unwrap();
        let temporary = ctx.new_expression(Some(&node), "temporary".into()).unwrap();
        temporary.set_tainted(true);
        let id = temporary.id();
        drop(temporary);
        assert!(
            !ctx.tainted_symbolic_expressions()
                .unwrap()
                .iter()
                .any(|expression| expression.id() == id)
        );
        assert!(
            ctx.symbolic_expression(id)
                .err()
                .unwrap()
                .ends_with("id not found")
        );
    }
}

#[test]
fn scoped_taint_operations_use_live_state_without_dispatching_concrete_callbacks() {
    let mut ctx = context(Architecture::Aarch64);
    let source = ctx.register("x0").unwrap();
    let target = ctx.register("x1").unwrap();
    ctx.set_register_taint(&source, true).unwrap();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let source_operand = OperandWrapper::from_register(&source);
    let target_operand = OperandWrapper::from_register(&target);
    let callback_target = target.clone();
    ctx.on_memory_read(CallbackId(31), move |scoped, _| {
        seen.set(seen.get() + 1);
        assert!(scoped.is_tainted(&source_operand)?);
        assert!(scoped.taint_assignment(&target_operand, &source_operand)?);
        assert!(scoped.is_register_tainted(&callback_target)?);
        assert_eq!(scoped.tainted_registers()?.len(), 2);
        assert!(scoped.set_address_taint(u64::MAX, true)?);
        assert!(scoped.set_memory_taint(&MemoryAccess::new(0, 2)?, true)?);
        assert!(scoped.is_memory_range_tainted(u64::MAX, 3)?);
        assert!(scoped.is_memory_tainted(&MemoryAccess::new(0, 1)?)?);
        assert_eq!(scoped.tainted_memory()?.len(), 3);
        assert!(!scoped.set_taint(&target_operand, false)?);
        assert!(scoped.taint_union(&target_operand, &source_operand)?);
        assert!(scoped.tainted_symbolic_expressions()?.is_empty());
        // This explicit nested read is the only operation here that dispatches.
        scoped.read_register(&callback_target, true)?;
        Ok(())
    });
    let nested = Rc::new(Cell::new(0));
    let nested_seen = nested.clone();
    let target_for_nested = target.clone();
    ctx.on_register_read(CallbackId(32), move |scoped, _| {
        nested_seen.set(nested_seen.get() + 1);
        assert!(scoped.is_register_tainted(&target_for_nested)?);
        assert!(!scoped.set_register_taint(&target_for_nested, false)?);
        Ok(())
    });
    assert_eq!(ctx.read_byte(0x4000, true).unwrap(), 0);
    assert_eq!(calls.get(), 1);
    assert_eq!(nested.get(), 1);
    assert!(!ctx.is_register_tainted(&target).unwrap());
    assert_eq!(ctx.tainted_memory().unwrap().len(), 3);
}

#[test]
fn failed_callback_retains_taint_updates_and_native_suppression() {
    let mut ctx = context(Architecture::Arm32);
    let register = ctx.register("r0").unwrap();
    let callback_register = register.clone();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    ctx.on_memory_read(CallbackId(33), move |scoped, _| {
        seen.set(seen.get() + 1);
        scoped.set_register_taint(&callback_register, true)?;
        scoped.set_address_taint(0x1000, true)?;
        Err("taint hook failed".into())
    });
    assert_eq!(
        ctx.read_byte(0x1000, true).err().as_deref(),
        Some("taint hook failed")
    );
    assert!(ctx.is_register_tainted(&register).unwrap());
    assert!(ctx.is_memory_range_tainted(0x1000, 1).unwrap());
    assert_eq!(ctx.read_byte(0x1000, true).unwrap(), 0);
    assert_eq!(calls.get(), 1);
}

#[test]
fn load_add_store_callers_propagate_taint_on_aarch64_arm_and_thumb() {
    for route in 0..3 {
        for taint_source in 0..3 {
            for (a, b) in [(37u64, 5u64), (u32::MAX as u64, 2), (0, 0), (u64::MAX, 1)] {
                let mut ctx = context(if route == 0 {
                    Architecture::Aarch64
                } else {
                    Architecture::Arm32
                });
                ctx.set_thumb(route == 2);
                ctx.set_mode(Mode::PcTrackingSymbolic, false);
                let bytes = if route == 0 { 8 } else { 4 };
                let mask = if route == 0 {
                    u64::MAX
                } else {
                    u32::MAX as u64
                };
                let source = ctx.register(if route == 0 { "x0" } else { "r0" }).unwrap();
                let base = ctx
                    .register(if route == 0 {
                        "x10"
                    } else if route == 1 {
                        "r11"
                    } else {
                        "r3"
                    })
                    .unwrap();
                let result = ctx.register(if route == 0 { "x2" } else { "r2" }).unwrap();
                ctx.write_register(&source, &(a & mask).into(), false)
                    .unwrap();
                ctx.write_register(&base, &0x1000u32.into(), false).unwrap();
                let mut input = MemoryAccess::new(0x1000, bytes).unwrap();
                ctx.write_memory(&input, &(b & mask).into(), false).unwrap();
                ctx.symbolize_register(&source, "register".into()).unwrap();
                ctx.symbolize_memory(&mut input, "memory".into()).unwrap();
                ctx.set_register_taint(&source, taint_source == 1).unwrap();
                ctx.set_memory_taint(&input, taint_source == 2).unwrap();
                let codes: Vec<Vec<u8>> = match route {
                    0 => [0xf9400141u32, 0x8b010002, 0xf9000542]
                        .iter()
                        .map(|word| word.to_le_bytes().to_vec())
                        .collect(),
                    1 => [0xe59b1000u32, 0xe0802001, 0xe58b2004]
                        .iter()
                        .map(|word| word.to_le_bytes().to_vec())
                        .collect(),
                    _ => [0x6819u16, 0x1842, 0x605a]
                        .iter()
                        .map(|word| word.to_le_bytes().to_vec())
                        .collect(),
                };
                let instructions = codes
                    .iter()
                    .map(|code| {
                        let mut instruction = Instruction::default();
                        instruction.set_opcode(code).unwrap();
                        instruction
                    })
                    .collect::<Vec<_>>();
                let mut block = BasicBlock::from_instructions(&instructions);
                assert_eq!(
                    ctx.processing_block(&mut block, 0x4000).unwrap(),
                    ExecutionFault::NoFault
                );
                let output = MemoryAccess::new(0x1000 + u64::from(bytes), bytes).unwrap();
                let expected = a.wrapping_add(b) & mask;
                assert_eq!(ctx.read_memory(&output, false).unwrap(), expected.into());
                assert_eq!(
                    ctx.symbolic_register_value(&result).unwrap(),
                    expected.into()
                );
                assert_eq!(ctx.is_register_tainted(&result).unwrap(), taint_source != 0);
                assert_eq!(ctx.is_memory_tainted(&output).unwrap(), taint_source != 0);
                assert_eq!(block.instructions()[1].is_tainted(), taint_source != 0);
                let tainted = ctx.tainted_symbolic_expressions().unwrap();
                let expression = ctx.symbolic_register(&result).unwrap().unwrap();
                assert_eq!(
                    tainted.iter().any(|item| item.id() == expression.id()),
                    taint_source != 0
                );
                for offset in 0..u64::from(bytes) {
                    assert_eq!(
                        ctx.is_memory_range_tainted(output.address() + offset, 1)
                            .unwrap(),
                        taint_source != 0
                    );
                }
            }
        }
    }
}
