//! Public symbolic-state injection, independent ARM models and callback failure ordering.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, ExpressionHandle, Instruction, MemoryAccess, NodeType,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::BinaryOp;
use num_bigint::BigUint;
use std::{cell::Cell, rc::Rc};

fn context(architecture: Architecture) -> ArmContext {
    let mut owner = ArmContext::new();
    owner.set_architecture(architecture);
    owner
}

fn constant(owner: &mut ArmContext, value: u64, bits: u32) -> ExpressionHandle {
    let node = AstContext::bitvector(&owner.ast_context(), value.into(), bits).unwrap();
    owner
        .new_expression(Some(&node), "injected".into())
        .unwrap()
}

#[test]
fn symbolic_guards_precede_width_and_empty_range_validation() {
    let mut donor = context(Architecture::Aarch64);
    let expression = constant(&mut donor, 1, 8);
    let register = donor.register("w0").unwrap();
    let mut owner = ArmContext::new();
    let expected = Some(
        "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.",
    );
    assert_eq!(
        owner
            .assign_register_expression(&expression, &register)
            .err()
            .as_deref(),
        expected
    );
    assert_eq!(
        owner
            .assign_memory_expression(&expression, &MemoryAccess::default())
            .err()
            .as_deref(),
        expected
    );
    assert_eq!(
        owner
            .is_memory_symbolized(&MemoryAccess::default())
            .err()
            .as_deref(),
        expected
    );
    assert_eq!(
        owner
            .is_memory_range_symbolized(u64::MAX, 0)
            .err()
            .as_deref(),
        expected
    );
}

#[test]
fn three_arm_execution_modes_match_independent_wrapping_integer_models() -> Result<(), String> {
    for arch in 0..3 {
        for mode in 0..4 {
            for value in [0u64, 1, 37, 100, u32::MAX as u64, 1 << 63, u64::MAX] {
                let mut owner = context(if arch == 0 {
                    Architecture::Aarch64
                } else {
                    Architecture::Arm32
                });
                owner.set_thumb(arch == 2);
                owner.set_mode(Mode::PcTrackingSymbolic, false);
                owner.set_mode(Mode::AlignedMemory, mode == 1);
                owner.set_mode(Mode::MemoryArray, mode == 2);
                owner.set_mode(Mode::OnlyOnSymbolized, mode == 3);
                let bits = if arch == 0 { 64 } else { 32 };
                let mask = (BigUint::from(1u32) << bits) - 1u32;
                let input = owner.new_symbolic_variable(bits, "input".into())?;
                let ast = owner.ast_context();
                let variable = AstContext::variable(&ast, input.clone())?;
                owner.set_concrete_variable_value(&input, BigUint::from(value) & &mask)?;
                let five = AstContext::bitvector(&ast, 5u32.into(), bits)?;
                let sum = AstContext::binary(&ast, BinaryOp::Add, &variable, &five)?;
                let expression = owner.new_expression(Some(&sum), "input + 5".into())?;
                let target = owner.register(if arch == 0 { "x0" } else { "r0" })?;
                let base = owner.register(if arch == 0 {
                    "x10"
                } else if arch == 1 {
                    "r11"
                } else {
                    "r3"
                })?;
                owner.write_register(&base, &0x1000u32.into(), false)?;
                let memory = MemoryAccess::new(0x1000, bits / 8)?;
                owner.assign_register_expression(&expression, &target)?;
                owner.assign_memory_expression(&expression, &memory)?;
                assert!(owner.is_memory_symbolized(&memory)?);
                let codes: Vec<Vec<u8>> = match arch {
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
                        instruction.set_opcode(code)?;
                        Ok(instruction)
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let mut block = BasicBlock::from_instructions(&instructions);
                assert_eq!(
                    owner.processing_block(&mut block, 0x4000)?,
                    ExecutionFault::NoFault
                );
                let expected = (((BigUint::from(value) & &mask) + 5u32) * 2u32) & &mask;
                let result = owner.register(if arch == 0 { "x2" } else { "r2" })?;
                let mut output = MemoryAccess::new(0x1000 + u64::from(bits / 8), bits / 8)?;
                assert_eq!(owner.read_register(&result, false)?, expected);
                assert_eq!(owner.read_memory(&output, false)?, expected);
                assert_eq!(owner.symbolic_memory_value(&mut output)?, expected);
                owner.set_concrete_variable_value(&input, 1u32.into())?;
                assert_eq!(owner.symbolic_register_value(&result)?, 12u32.into());
                assert_eq!(owner.symbolic_memory_value(&mut output)?, 12u32.into());
                assert_eq!(owner.read_memory(&output, false)?, expected);
            }
        }
    }
    Ok(())
}

#[test]
fn parent_and_width_errors_precede_metadata_changes_and_immutable_registers_skip_writes()
-> Result<(), String> {
    let mut owner = context(Architecture::Aarch64);
    let expression = constant(&mut owner, 42, 64);
    let alias = owner.register("w0")?;
    assert_eq!(
        owner
            .assign_register_expression(&expression, &alias)
            .err()
            .as_deref(),
        Some(
            "SymbolicEngine::assignSymbolicExpressionToRegister(): We can assign an expression only on parent registers."
        )
    );
    assert_eq!(expression.kind(), 2);
    let narrow = constant(&mut owner, 42, 8);
    let parent = owner.register("x0")?;
    assert_eq!(
        owner
            .assign_register_expression(&narrow, &parent)
            .err()
            .as_deref(),
        Some(
            "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register."
        )
    );
    assert_eq!(
        owner
            .assign_memory_expression(&narrow, &MemoryAccess::new(0x1000, 2)?)
            .err()
            .as_deref(),
        Some(
            "SymbolicEngine::assignSymbolicExpressionToMemory(): The size of the symbolic expression is not equal to the memory access."
        )
    );
    assert_eq!(narrow.kind(), 2);
    assert!(owner.symbolic_memory()?.is_empty());
    owner.on_register_write(CallbackId(0), |_, _, _| {
        Err("immutable SET must not dispatch".into())
    });
    let zero = owner.register("xzr")?;
    owner.assign_register_expression(&expression, &zero)?;
    assert_eq!(expression.kind(), 1);
    assert_eq!(expression.origin_register(), zero);
    assert!(owner.symbolic_register(&zero)?.is_none());
    assert_eq!(owner.read_register(&zero, false)?, 0u32.into());
    Ok(())
}

#[test]
fn assignments_keep_shared_handle_metadata_and_independent_taint_membership() -> Result<(), String>
{
    for array in [false, true] {
        let mut owner = context(Architecture::Aarch64);
        owner.set_mode(Mode::AlignedMemory, !array);
        owner.set_mode(Mode::MemoryArray, array);
        let x0 = owner.register("x0")?;
        let x1 = owner.register("x1")?;
        let expression = constant(&mut owner, 0x4433, 64);
        expression.set_tainted(true);
        owner.set_register_taint(&x0, true)?;
        let memory = MemoryAccess::new(0x1000, 8)?;
        owner.set_address_taint(0x1000, true)?;
        owner.assign_register_expression(&expression, &x0)?;
        owner.assign_register_expression(&expression, &x1)?;
        assert!(owner.symbolic_register(&x0)?.unwrap().ptr_eq(&expression));
        assert!(owner.symbolic_register(&x1)?.unwrap().ptr_eq(&expression));
        assert_eq!(expression.origin_register(), x1);
        let count = owner.symbolic_registry()?.next_expression_id();
        owner.assign_memory_expression(&expression, &memory)?;
        assert_eq!(
            owner.symbolic_registry()?.next_expression_id() - count,
            8 + u64::from(array)
        );
        assert_eq!(expression.kind(), 1);
        assert_eq!(expression.origin_register(), x1);
        assert!(expression.is_tainted());
        assert!(owner.is_register_tainted(&x0)?);
        assert!(!owner.is_register_tainted(&x1)?);
        assert_eq!(owner.tainted_memory()?.len(), 1);
        assert!(!owner.is_memory_symbolized(&memory)?);
        for byte in owner.symbolic_memory()?.values() {
            assert!(!byte.is_tainted());
            assert_eq!(byte.comment(), "Byte reference");
        }
        if !array {
            assert!(
                owner
                    .memory_ast(&mut memory.clone())?
                    .ptr_eq(&expression.root()?)
            );
        }
    }
    Ok(())
}

#[test]
fn wrapping_membership_queries_match_an_independent_byte_set_without_callbacks()
-> Result<(), String> {
    let mut owner = context(Architecture::Arm32);
    let input = owner.new_symbolic_variable(32, "wrapped".into())?;
    let root = AstContext::variable(&owner.ast_context(), input)?;
    let expression = owner.new_expression(Some(&root), String::new())?;
    let memory = MemoryAccess::new(u64::MAX - 1, 4)?;
    owner.assign_memory_expression(&expression, &memory)?;
    owner.on_memory_read(CallbackId(0), |_, _| Err("query must not read".into()));
    for origin in [u64::MAX - 2, u64::MAX - 1, u64::MAX, 0, 1, 2, 3] {
        for size in 0..8 {
            let expected = [u64::MAX - 1, u64::MAX, 0, 1]
                .into_iter()
                .any(|at| at.wrapping_sub(origin) < u64::from(size));
            assert_eq!(owner.is_memory_range_symbolized(origin, size)?, expected);
        }
    }
    owner.concretize_memory(&memory)?;
    assert!(!owner.is_memory_symbolized(&memory)?);
    Ok(())
}

#[test]
fn register_set_failure_retains_owner_and_retry_suppression() -> Result<(), String> {
    let mut owner = context(Architecture::Aarch64);
    let register = owner.register("x0")?;
    owner.write_register(&register, &7u32.into(), false)?;
    let expression = constant(&mut owner, 42, 64);
    let shared = expression.clone();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    owner.on_register_write(CallbackId(0), move |scoped, reg, value| {
        seen.set(seen.get() + 1);
        assert_eq!(*value, 42u32.into());
        assert!(scoped.symbolic_register(reg)?.unwrap().ptr_eq(&shared));
        assert_eq!(scoped.read_register(reg, false)?, 7u32.into());
        let replacement = AstContext::bitvector(&scoped.ast_context(), 99u32.into(), 64)?;
        shared.set_root(&replacement)?;
        Err("blocked SET".into())
    });
    assert_eq!(
        owner
            .assign_register_expression(&expression, &register)
            .err()
            .as_deref(),
        Some("blocked SET")
    );
    assert_eq!(owner.read_register(&register, false)?, 7u32.into());
    assert_eq!(owner.symbolic_register_value(&register)?, 99u32.into());
    owner.assign_register_expression(&expression, &register)?;
    assert_eq!(calls.get(), 1);
    assert_eq!(owner.read_register(&register, false)?, 99u32.into());
    Ok(())
}

#[test]
fn memory_set_failure_preserves_all_byte_owners_and_retry_suppression() -> Result<(), String> {
    for array in [false, true] {
        let mut owner = context(Architecture::Arm32);
        owner.set_mode(Mode::MemoryArray, array);
        let memory = MemoryAccess::new(0x1000, 4)?;
        owner.write_memory(&memory, &7u32.into(), false)?;
        let expression = constant(&mut owner, 0x44332211, 32);
        let calls = Rc::new(Cell::new(0));
        let seen = calls.clone();
        owner.on_memory_write(CallbackId(0), move |scoped, mem, value| {
            seen.set(seen.get() + 1);
            assert_eq!(*value, 0x44332211u32.into());
            assert_eq!(scoped.symbolic_memory()?.len(), 4);
            assert_eq!(scoped.read_memory(mem, false)?, 7u32.into());
            Err("blocked memory SET".into())
        });
        assert_eq!(
            owner
                .assign_memory_expression(&expression, &memory)
                .err()
                .as_deref(),
            Some("blocked memory SET")
        );
        assert_eq!(owner.read_memory(&memory, false)?, 7u32.into());
        assert_eq!(
            owner.symbolic_memory_value(&mut memory.clone())?,
            0x44332211u32.into()
        );
        owner.assign_memory_expression(&expression, &memory)?;
        assert_eq!(calls.get(), 1);
        assert_eq!(owner.read_memory(&memory, false)?, 0x44332211u32.into());
    }
    Ok(())
}

#[test]
fn failed_byte_simplification_keeps_descending_prefix_and_consumed_id() -> Result<(), String> {
    for aligned in [false, true] {
        let mut owner = context(Architecture::Arm32);
        owner.set_mode(Mode::AlignedMemory, aligned);
        let expression = constant(&mut owner, 0x44332211, 32);
        owner.on_symbolic_simplification(CallbackId(0), |scoped, node| {
            if scoped.symbolic_registry()?.next_expression_id() == 3 {
                return Err("second byte blocked".into());
            }
            Ok(node.cloned())
        });
        let memory = MemoryAccess::new(0x1000, 4)?;
        assert_eq!(
            owner
                .assign_memory_expression(&expression, &memory)
                .err()
                .as_deref(),
            Some("second byte blocked")
        );
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), 3);
        assert_eq!(owner.symbolic_memory()?.len(), 1);
        assert_eq!(
            owner
                .symbolic_memory_byte(0x1003)?
                .unwrap()
                .root()?
                .evaluate(),
            0x44u32.into()
        );
        assert!(owner.symbolic_memory_byte(0x1002)?.is_none());
        assert!(!owner.symbolic_expression_exists(2)?);
        assert_eq!(owner.read_memory(&memory, false)?, 0u32.into());
        owner.assign_memory_expression(&expression, &memory)?;
        assert_eq!(owner.symbolic_memory()?.len(), 4);
        assert_eq!(owner.read_memory(&memory, false)?, 0x44332211u32.into());
    }
    Ok(())
}

#[test]
fn scoped_assignment_entry_points_share_live_engines() -> Result<(), String> {
    let mut owner = context(Architecture::Aarch64);
    owner.on_register_read(CallbackId(0), |scoped, _| {
        let variable = scoped.new_symbolic_variable(64, "scoped input".into())?;
        let root = AstContext::variable(&scoped.ast_context(), variable.clone())?;
        scoped.set_concrete_variable_value(&variable, 42u32.into())?;
        let expression = scoped.new_expression(Some(&root), "scoped".into())?;
        let register = scoped.register("x0")?;
        scoped.assign_register_expression(&expression, &register)?;
        let memory = MemoryAccess::new(u64::MAX - 3, 8)?;
        scoped.assign_memory_expression(&expression, &memory)?;
        assert!(scoped.is_memory_symbolized(&memory)?);
        assert!(scoped.is_memory_range_symbolized(0, 4)?);
        Ok(())
    });
    let trigger = owner.register("x3")?;
    owner.read_register(&trigger, true)?;
    assert_eq!(
        owner.read_register(&owner.register("x0")?, false)?,
        42u32.into()
    );
    assert_eq!(
        owner.read_memory(&MemoryAccess::new(u64::MAX - 3, 8)?, false)?,
        42u32.into()
    );
    Ok(())
}

#[test]
fn source_root_replacement_changes_later_bytes_and_final_physical_value() -> Result<(), String> {
    let mut owner = context(Architecture::Arm32);
    let expression = constant(&mut owner, 0x44332211, 32);
    let shared = expression.clone();
    let fired = Cell::new(false);
    owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
        if !fired.replace(true) {
            let replacement =
                AstContext::bitvector(&scoped.ast_context(), 0x88776655u32.into(), 32)?;
            shared.set_root(&replacement)?;
        }
        Ok(node.cloned())
    });
    let memory = MemoryAccess::new(0x1000, 4)?;
    owner.assign_memory_expression(&expression, &memory)?;
    assert_eq!(owner.read_memory(&memory, false)?, 0x88776655u32.into());
    assert_eq!(
        owner
            .symbolic_memory_byte(0x1003)?
            .unwrap()
            .root()?
            .evaluate(),
        0x44u32.into()
    );
    assert_eq!(
        owner.symbolic_memory_value(&mut memory.clone())?,
        0x44776655u32.into()
    );
    Ok(())
}

#[test]
fn mode_toggles_during_allocation_preserve_the_selected_array_branch() -> Result<(), String> {
    for initial_array in [false, true] {
        let mut owner = context(Architecture::Arm32);
        owner.set_mode(Mode::MemoryArray, initial_array);
        let expression = constant(&mut owner, 0x71, 8);
        let fired = Cell::new(false);
        owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
            let selected = node.is_some_and(|root| {
                if initial_array {
                    root.node_type() == NodeType::Store
                } else {
                    root.bitvector_size() == 8
                }
            });
            if selected && !fired.replace(true) {
                scoped.set_mode(Mode::MemoryArray, !initial_array);
            }
            Ok(node.cloned())
        });
        owner.assign_memory_expression(&expression, &MemoryAccess::new(0x1000, 1)?)?;
        assert_eq!(owner.is_mode_enabled(Mode::MemoryArray), !initial_array);
        let byte = owner.symbolic_memory_byte(0x1000)?.unwrap();
        assert_eq!(byte.root()?.node_type() == NodeType::Store, initial_array);
        let array = owner.symbolic_registry()?.current_memory_array();
        assert_eq!(array.is_some(), initial_array);
        if let Some(array) = array {
            assert!(array.ptr_eq(&byte));
        }
        assert_eq!(owner.read_byte(0x1000, false)?, 0x71);
    }
    Ok(())
}

#[test]
fn physical_set_uses_the_value_captured_before_a_successful_callback() -> Result<(), String> {
    for memory in [false, true] {
        let mut owner = context(Architecture::Aarch64);
        let expression = constant(&mut owner, 42, 64);
        let shared = expression.clone();
        let callback = move |scoped: &mut ferriton_arm_context_core::CallbackContext<'_>| {
            let replacement = AstContext::bitvector(&scoped.ast_context(), 99u32.into(), 64)?;
            shared.set_root(&replacement)
        };
        if memory {
            owner.on_memory_write(CallbackId(0), move |scoped, _, value| {
                assert_eq!(*value, 42u32.into());
                callback(scoped)
            });
            let target = MemoryAccess::new(0x1000, 8)?;
            owner.assign_memory_expression(&expression, &target)?;
            assert_eq!(owner.read_memory(&target, false)?, 42u32.into());
        } else {
            owner.on_register_write(CallbackId(0), move |scoped, _, value| {
                assert_eq!(*value, 42u32.into());
                callback(scoped)
            });
            let register = owner.register("x0")?;
            owner.assign_register_expression(&expression, &register)?;
            assert_eq!(owner.read_register(&register, false)?, 42u32.into());
            assert_eq!(owner.symbolic_register_value(&register)?, 99u32.into());
        }
        assert_eq!(expression.root()?.evaluate(), 99u32.into());
    }
    Ok(())
}

#[test]
fn array_membership_observes_symbolic_history_after_a_concrete_overwrite() -> Result<(), String> {
    for array in [false, true] {
        let mut owner = context(Architecture::Arm32);
        owner.set_mode(Mode::MemoryArray, array);
        let input = owner.new_symbolic_variable(8, "old input".into())?;
        let variable = AstContext::variable(&owner.ast_context(), input)?;
        let expression = owner.new_expression(Some(&variable), String::new())?;
        let memory = MemoryAccess::new(0x1000, 1)?;
        owner.assign_memory_expression(&expression, &memory)?;
        assert!(owner.is_memory_symbolized(&memory)?);
        let concrete = constant(&mut owner, 7, 8);
        owner.assign_memory_expression(&concrete, &memory)?;
        assert_eq!(owner.is_memory_symbolized(&memory)?, array);
        assert_eq!(
            owner.symbolic_memory_value(&mut memory.clone())?,
            7u32.into()
        );
        owner.concretize_memory(&memory)?;
        assert!(!owner.is_memory_symbolized(&memory)?);
    }
    Ok(())
}

#[test]
fn final_memory_set_drops_the_root_lookup_before_callback_dependency_queries() -> Result<(), String>
{
    for architecture in [Architecture::Aarch64, Architecture::Arm32] {
        let mut owner = context(architecture);
        let width = owner.gpr_bit_size()?;
        let ast = owner.ast_context();
        let old = constant(&mut owner, 42, width);
        let old_id = old.id();
        let root = AstContext::reference(&ast, old)?;
        let source = owner.new_expression(Some(&root), "source".into())?;
        drop(root);
        owner.set_mode(Mode::ConstantFolding, true);
        let shared = source.clone();
        owner.on_memory_write(CallbackId(0), move |scoped, _, value| {
            assert_eq!(*value, 42u32.into());
            assert!(scoped.symbolic_expression_exists(old_id)?);
            let replacement = AstContext::bitvector(&scoped.ast_context(), 99u32.into(), width)?;
            shared.set_root(&replacement)?;
            assert!(!scoped.symbolic_expression_exists(old_id)?);
            Ok(())
        });
        let memory = MemoryAccess::new(0x1000, width / 8)?;
        owner.assign_memory_expression(&source, &memory)?;
        assert!(!owner.symbolic_expression_exists(old_id)?);
        assert_eq!(owner.read_memory(&memory, false)?, 42u32.into());
        assert_eq!(source.root()?.evaluate(), 99u32.into());
    }
    Ok(())
}
