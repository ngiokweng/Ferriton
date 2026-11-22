use ferriton_architecture_values_core::Immediate;
use ferriton_ast_foundation_core::{
    AstContext, ContextHandle, Instruction, MemoryAccess, NodeHandle, OperandType, OperandWrapper,
    SymbolicExpression, register_value,
};
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use std::cell::RefCell;
use std::rc::Rc;

fn context() -> ContextHandle {
    AstContext::shared(AstContext::default_modes())
}

fn bv(ctx: &ContextHandle, value: u32, width: u32) -> NodeHandle {
    AstContext::bitvector(ctx, value.into(), width).unwrap()
}

fn metadata_and_errors() {
    for size in 0..=16 {
        let mut value = Instruction::at(u64::MAX, &[0xff; 16]).unwrap();
        value.set_opcode(&vec![7; size]).unwrap();
        assert_eq!(&value.opcode_buffer()[size..], &vec![0xff; 16 - size]);
        assert_eq!(value.size(), size as u32);
        assert_eq!(value.next_address(), u64::MAX.wrapping_add(size as u64));
        assert_eq!(
            value.set_opcode(&[0; 17]).unwrap_err(),
            "Instruction::setOpcode(): Invalid size (too big)."
        );
        assert_eq!(value.size(), size as u32);
        for number in [0, 1, 16, 17, 1 << 31, u32::MAX] {
            value.set_size(number);
            value.set_thread_id(number);
            value.set_instruction_type(number);
            assert_eq!(value.size(), number);
            assert_eq!(value.thread_id(), number);
            assert_eq!(value.instruction_type(), number);
        }
        value.set_architecture(2);
        value.set_thumb(true);
        value.set_undefined_register(&register_value(288, 288, "x0".into(), 63, 0, true).unwrap());
        value.set_disassembly("text\0中🙂".into());
        let mut target = Instruction::default();
        target.assign_from(&value);
        assert!(!target.is_thumb());
        assert_eq!(target.disassembly(), "text\0中🙂");
        value.clear();
        assert_eq!(value.architecture(), 2);
        assert!(value.is_thumb());
        assert_eq!(value.undefined_registers().count(), 1);
        assert_eq!(value.opcode_buffer(), &[0; 16]);
        assert_eq!(value.size(), 0);
    }
}

fn effects_and_mutable_roots() {
    let ctx = context();
    let metadata = Rc::new(RefCell::new(
        SymbolicVariable::new(VariableKind::Undefined, 0, 0, 8, String::new()).unwrap(),
    ));
    let variable = AstContext::variable(&ctx, metadata).unwrap();
    let expression = SymbolicExpression::new(Some(variable), 7, 2, String::new());
    let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
    let a = MemoryAccess::new(1, 64).unwrap();
    let b = MemoryAccess::new(2, 1).unwrap();
    let mut instruction = Instruction::default();
    instruction.loads_mut().insert(&a, Some(&reference));
    instruction.loads_mut().insert(&b, Some(&reference));
    instruction.loads_mut().insert(&b, Some(&bv(&ctx, 2, 8)));
    instruction.loads_mut().insert(&a, None);
    assert_eq!(instruction.loads().groups().count(), 1);
    assert_eq!(instruction.loads().len(), 3);
    let mut copy = instruction.clone();
    assert!(!instruction.is_symbolized());
    instruction
        .add_symbolic_expression(Some(&expression))
        .unwrap();
    assert!(instruction.is_symbolized());
    AstContext::update_variable(&ctx, "SymVar_0", 9u32.into()).unwrap();
    assert_eq!(reference.evaluate(), BigUint::from(9u32));
    expression.set_root(&bv(&ctx, 42, 8)).unwrap();
    assert_eq!(reference.evaluate(), BigUint::from(42u32));
    assert!(!instruction.is_symbolized());
    assert!(
        copy.loads()
            .groups()
            .next()
            .unwrap()
            .members()
            .any(|entry| entry.node().is_some_and(|node| node.ptr_eq(&reference)))
    );
    instruction
        .loads_mut()
        .remove(&MemoryAccess::new(1, 1).unwrap());
    assert_eq!(instruction.loads().len(), 1);
    assert_eq!(copy.loads().len(), 3);
    copy.loads_mut().clear();
    assert!(!copy.is_memory_read());
    assert_eq!(reference.parent_count(), 0);
    for width in 1..=512 {
        let node = bv(&ctx, 1, width);
        instruction.reads_mut().clear();
        instruction.reads_mut().insert(
            &register_value(288, 288, "x0".into(), 63, 0, true).unwrap(),
            Some(&node),
        );
        assert_eq!(
            instruction
                .reads()
                .groups()
                .next()
                .unwrap()
                .members()
                .next()
                .unwrap()
                .node()
                .unwrap()
                .bitvector_size(),
            width
        );
        assert_eq!(node.parent_count(), 0);
    }
}

fn expression_writeback_and_queries() {
    let ctx = context();
    let expression = SymbolicExpression::new(None, 7, 2, String::new());
    let mut first = Instruction::at(17, &[1]).unwrap();
    first.set_disassembly("one".into());
    first.add_symbolic_expression(Some(&expression)).unwrap();
    first.add_symbolic_expression(Some(&expression)).unwrap();
    let mut second = Instruction::at(108, &[2]).unwrap();
    second.add_symbolic_expression(Some(&expression)).unwrap();
    assert_eq!(first.expressions()[0].address(), 108);
    assert_eq!(
        first.expressions()[1].disassembly(),
        "0x6c: <not disassembled>"
    );
    assert_eq!(
        first.add_symbolic_expression(None).unwrap_err(),
        "Instruction::addSymbolicExpression(): Cannot add a null expression."
    );
    assert_eq!(first.expressions().len(), 2);
    assert!(!first.is_symbolized());
    expression.set_root(&bv(&ctx, 1, 8)).unwrap();
    expression.set_tainted(true);
    assert!(!first.is_tainted());
    first.recompute_taint();
    expression.set_tainted(false);
    first.expressions_mut().clear();
    first.recompute_taint();
    assert!(first.is_tainted());
    first.set_taint(false);
    assert!(!first.is_tainted());
    let r = register_value(288, 288, "x0".into(), 63, 0, true).unwrap();
    let alias = register_value(289, 288, "w0".into(), 31, 0, true).unwrap();
    first.reads_mut().insert(&r, None);
    first.writes_mut().insert(&r, None);
    assert!(first.is_read_from(&OperandWrapper::from_register(&alias)));
    assert!(first.is_write_to(&OperandWrapper::from_register(&alias)));
    first
        .immediates_mut()
        .insert(&Immediate::new(7, 1).unwrap(), None);
    assert!(first.is_read_from(&OperandWrapper::from_immediate(
        &Immediate::new(7, 1).unwrap()
    )));
    assert!(!first.is_read_from(&OperandWrapper::from_immediate(
        &Immediate::new(7, 2).unwrap()
    )));
    assert!(!first.is_write_to(&OperandWrapper::from_immediate(
        &Immediate::new(7, 1).unwrap()
    )));
}

fn inactive_ownership_and_assignment() {
    let old = context();
    let weak_old = Rc::downgrade(&old);
    let node = bv(&old, 3, 8);
    let mut memory = MemoryAccess::new(1, 64).unwrap();
    memory.set_lea(Some(&node));
    let mut operand = OperandWrapper::from_immediate(&Immediate::new(7, 1).unwrap());
    operand.set_memory(&memory);
    assert_eq!(operand.kind(), OperandType::Immediate);
    assert_eq!(operand.size(), 1);
    let mut destination = Instruction::default();
    destination.operands_mut().push(operand);
    let held = destination.operands()[0].clone();
    drop(node);
    drop(memory);
    drop(old);
    destination.clear();
    assert!(weak_old.upgrade().is_some());
    drop(held);
    assert!(weak_old.upgrade().is_none());
    let new = context();
    let weak_new = Rc::downgrade(&new);
    let node = bv(&new, 4, 8);
    let expression = SymbolicExpression::new(Some(node.clone()), 1, 2, String::new());
    destination
        .add_symbolic_expression(Some(&expression))
        .unwrap();
    let returned = destination.expressions()[0].clone();
    drop(expression);
    drop(node);
    drop(new);
    destination.assign_from(&Instruction::default());
    assert!(weak_new.upgrade().is_some());
    drop(returned);
    assert!(weak_new.upgrade().is_none());
}

fn deep_release() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            for release in 0..6 {
                let ctx = context();
                let weak = Rc::downgrade(&ctx);
                let one = bv(&ctx, 1, 8);
                let mut root = one.clone();
                for step in 0..20_000 {
                    root = if step % 2 == 0 {
                        AstContext::binary(&ctx, BinaryOp::Add, &root, &one).unwrap()
                    } else {
                        AstContext::reference(
                            &ctx,
                            SymbolicExpression::new(Some(root.clone()), step, 2, String::new()),
                        )
                        .unwrap()
                    };
                }
                assert!(root.level() >= 20_000);
                let mut instruction = Instruction::default();
                if release < 3 {
                    instruction
                        .loads_mut()
                        .insert(&MemoryAccess::new(1, 8).unwrap(), Some(&root));
                } else if release == 3 {
                    let mut operand =
                        OperandWrapper::from_immediate(&Immediate::new(7, 1).unwrap());
                    operand.memory_mut().set_lea(Some(&root));
                    instruction.operands_mut().push(operand);
                } else {
                    instruction
                        .add_symbolic_expression(Some(&SymbolicExpression::new(
                            Some(root.clone()),
                            7,
                            2,
                            String::new(),
                        )))
                        .unwrap();
                }
                let copy = instruction.clone();
                let held = (release == 5).then(|| instruction.expressions()[0].clone());
                drop(root);
                drop(one);
                drop(ctx);
                drop(copy);
                assert!(weak.upgrade().is_some());
                if release == 1 {
                    instruction.clear();
                }
                if release == 2 {
                    instruction.assign_from(&Instruction::default());
                }
                drop(instruction);
                // Retain the native context depth-anchor policy; drain only unowned anchors.
                for _ in 0..4 {
                    if let Some(ctx) = weak.upgrade() {
                        ctx.borrow_mut().garbage();
                    }
                }
                assert_eq!(weak.upgrade().is_some(), held.is_some());
                drop(held);
                for _ in 0..4 {
                    if let Some(ctx) = weak.upgrade() {
                        ctx.borrow_mut().garbage();
                    }
                }
                assert!(weak.upgrade().is_none());
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn main() {
    metadata_and_errors();
    effects_and_mutable_roots();
    expression_writeback_and_queries();
    inactive_ownership_and_assignment();
    if std::env::args().any(|arg| arg == "--small-stack") {
        deep_release();
    }
    println!("pure Rust Instruction consumer passed");
}

#[cfg(test)]
mod tests {
    #[test]
    fn metadata_and_native_errors() {
        super::metadata_and_errors();
    }
    #[test]
    fn effects_shared_mutation_and_all_512_widths() {
        super::effects_and_mutable_roots();
    }
    #[test]
    fn expressions_writeback_sticky_taint_and_overlap() {
        super::expression_writeback_and_queries();
    }
    #[test]
    fn inactive_payload_and_returned_handle_release() {
        super::inactive_ownership_and_assignment();
    }
}
