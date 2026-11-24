//! Callback-safe expression reservation, publication and instruction attachment.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, InstructionHandle};
use ferriton_ast_foundation_core::{AstContext, Instruction, NodeType};
use ferriton_modes_core::Mode;
use std::{cell::Cell, rc::Rc};

fn instruction() -> InstructionHandle {
    let mut instruction = Instruction::default();
    instruction.set_address(0x400);
    instruction.set_disassembly("allocation fixture".into());
    Rc::new(std::cell::RefCell::new(instruction))
}

#[test]
fn direct_allocation_reserves_before_nested_callbacks_and_publishes_after_success()
-> Result<(), String> {
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let mut context = ArmContext::new();
        context.set_architecture(architecture);
        let ast = context.ast_context();
        let root = AstContext::bitvector(&ast, 7u32.into(), 8)?;
        let nested = Rc::new(Cell::new(false));
        let active = nested.clone();
        context.on_symbolic_simplification(CallbackId(1), move |owner, node| {
            if !active.get() {
                active.set(true);
                assert_eq!(owner.symbolic_registry()?.next_expression_id(), 1);
                assert!(!owner.symbolic_registry()?.expression_exists(0));
                let child = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
                let expression = owner.new_expression(Some(&child), "nested".into())?;
                assert_eq!(expression.id(), 1);
                active.set(false);
            }
            Ok(node.cloned())
        });

        let expression = context.new_expression(Some(&root), "outer".into())?;
        assert_eq!(expression.id(), 0);
        assert!(expression.root()?.ptr_eq(&root));
        assert!(context.symbolic_registry()?.expression_exists(0));
        assert!(!context.symbolic_registry()?.expression_exists(1));
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 2);
    }
    Ok(())
}

#[test]
fn callback_failure_consumes_the_outer_id_but_keeps_successful_nested_state() -> Result<(), String>
{
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Arm32);
    let root = AstContext::bitvector(&context.ast_context(), 7u32.into(), 8)?;
    let nested = Rc::new(Cell::new(false));
    let active = nested.clone();
    context.on_symbolic_simplification(CallbackId(1), move |owner, node| {
        if !active.get() {
            active.set(true);
            let child = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
            let expression = owner.new_expression(Some(&child), "nested".into())?;
            assert_eq!(expression.id(), 1);
            active.set(false);
            return Err("allocation callback failure".into());
        }
        Ok(node.cloned())
    });

    assert_eq!(
        context
            .new_expression(Some(&root), "outer".into())
            .err()
            .as_deref(),
        Some("allocation callback failure")
    );
    assert_eq!(context.symbolic_registry()?.next_expression_id(), 2);
    assert!(!context.symbolic_registry()?.expression_exists(0));
    assert!(!context.symbolic_registry()?.expression_exists(1));
    assert!(context.symbolic_expressions()?.is_empty());
    Ok(())
}

#[test]
fn volatile_nested_allocation_sweeps_live_ids_and_uses_current_instruction_metadata()
-> Result<(), String> {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    let ast = context.ast_context();
    let instruction = instruction();
    let root = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    let nested = Rc::new(Cell::new(false));
    let active = nested.clone();
    let callback_instruction = instruction.clone();
    context.on_symbolic_simplification(CallbackId(1), move |owner, node| {
        if !active.get() {
            active.set(true);
            {
                let mut instruction = callback_instruction.borrow_mut();
                instruction.set_address(0x500);
                instruction.set_disassembly("callback allocation".into());
            }
            let child = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
            let expression = owner.create_volatile_expression(
                &callback_instruction,
                Some(&child),
                "nested".into(),
            )?;
            assert_eq!(expression.id(), 1);
            active.set(false);
        }
        Ok(node.cloned())
    });

    let returned = context.create_volatile_expression(&instruction, Some(&root), "outer".into())?;
    assert_eq!(returned.id(), 1);
    let attached = instruction.borrow().expressions().to_vec();
    assert_eq!(
        attached
            .iter()
            .map(|expression| expression.id())
            .collect::<Vec<_>>(),
        [1, 0, 1]
    );
    assert!(
        attached
            .iter()
            .all(|expression| expression.address() == 0x500)
    );
    assert!(
        attached
            .iter()
            .all(|expression| { expression.disassembly() == "0x500: callback allocation" })
    );
    Ok(())
}

#[test]
fn extension_auxiliaries_publish_before_outer_callbacks_and_rewrite_the_child() -> Result<(), String>
{
    for architecture in [Architecture::Arm32, Architecture::Aarch64] {
        let mut context = ArmContext::new();
        context.set_architecture(architecture);
        context.set_mode(Mode::AstOptimizations, true);
        let ast = context.ast_context();
        let leaf = AstContext::bitvector(&ast, 7u32.into(), 8)?;
        let inner = AstContext::sx(&ast, 8, &leaf)?;
        let root = AstContext::zx(&ast, 8, &inner)?;
        let visited = Rc::new(std::cell::RefCell::new(Vec::new()));
        let trace = visited.clone();
        context.on_symbolic_simplification(CallbackId(1), move |_, node| {
            trace.borrow_mut().push(node.map(|node| node.node_type()));
            Ok(node.cloned())
        });

        let outer = context.new_expression(Some(&root), "outer".into())?;
        let child = root.children()[1]
            .clone()
            .ok_or("missing rewritten extension child")?;
        assert_eq!(child.node_type(), NodeType::Reference);
        assert_eq!(outer.id(), 2);
        assert_eq!(context.symbolic_registry()?.next_expression_id(), 3);
        assert_eq!(
            context.symbolic_registry_mut()?.expression(0)?.comment(),
            "Extended part - Extended part - outer"
        );
        assert_eq!(
            context.symbolic_registry_mut()?.expression(1)?.comment(),
            "Extended part - outer"
        );
        assert_eq!(
            *visited.borrow(),
            [
                Some(NodeType::BitVector),
                Some(NodeType::Sx),
                Some(NodeType::Reference),
                Some(NodeType::Zx),
                Some(NodeType::Reference),
            ]
        );
    }
    Ok(())
}

#[test]
fn null_root_consumes_one_id_after_symbolic_state_validation() -> Result<(), String> {
    let mut context = ArmContext::new();
    assert_eq!(
        context.new_expression(None, "null".into()).err().as_deref(),
        Some(
            "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
        )
    );
    context.set_architecture(Architecture::Arm32);
    assert_eq!(
        context.new_expression(None, "null".into()).err().as_deref(),
        Some("SymbolicSimplification::simplify(): node cannot be null.")
    );
    assert_eq!(context.symbolic_registry()?.next_expression_id(), 1);
    assert!(!context.symbolic_registry()?.expression_exists(0));
    Ok(())
}

#[test]
fn instruction_borrow_conflict_is_rejected_before_reserving_an_id() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Arm32);
    let ast = context.ast_context();
    let instruction = instruction();
    let root = AstContext::bitvector(&ast, 7u32.into(), 8)?;
    let held = instruction.borrow_mut();
    assert_eq!(
        context
            .create_volatile_expression(&instruction, Some(&root), "outer".into())
            .err()
            .as_deref(),
        Some("Instruction is already borrowed during expression creation.")
    );
    drop(held);
    assert_eq!(context.symbolic_registry()?.next_expression_id(), 0);
    Ok(())
}
