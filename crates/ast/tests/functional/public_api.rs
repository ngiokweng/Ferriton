use ferriton_ast_foundation_core::{AstContext, MemoryAccess, SymbolicExpression, print_node};
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn external_consumer_uses_graph_expression_variable_and_memory_apis() {
    let context = AstContext::shared(AstContext::default_modes());
    let one = AstContext::bitvector(&context, BigUint::from(1u8), 8).unwrap();
    let two = AstContext::bitvector(&context, BigUint::from(2u8), 8).unwrap();
    let sum = AstContext::binary(&context, BinaryOp::Add, &one, &two).unwrap();
    assert_eq!(sum.evaluate(), BigUint::from(3u8));
    assert_eq!(print_node(&sum).unwrap(), "(bvadd (_ bv1 8) (_ bv2 8))");

    let variable = Rc::new(RefCell::new(
        SymbolicVariable::new(VariableKind::Register, 0x1000, 7, 8, String::new()).unwrap(),
    ));
    let variable_node = AstContext::variable(&context, variable.clone()).unwrap();
    AstContext::update_variable(&context, "SymVar_7", BigUint::from(5u8)).unwrap();
    assert_eq!(variable_node.evaluate(), BigUint::from(5u8));

    let expression = SymbolicExpression::new(Some(sum.clone()), 5, 2, "origin".into());
    assert_eq!(expression.id(), 5);
    assert_eq!(expression.formatted_id().unwrap(), "ref!5");
    expression.set_root(&two).unwrap();
    assert_eq!(expression.root().unwrap().evaluate(), BigUint::from(2u8));
    let copied = expression.copy_construct();
    copied.set_comment("copied".into());
    expression.copy_assign_from(&copied);
    assert_eq!(expression.comment(), "copied");

    let mut memory = MemoryAccess::new(0x1000, 8).unwrap();
    memory.set_pc_relative(0x2000);
    memory.set_lea(Some(&sum));
    let copied_memory = memory.clone();
    assert_eq!(copied_memory.address(), 0x1000);
    assert!(copied_memory.lea().unwrap().ptr_eq(&sum));
    assert_eq!(copied_memory.to_string(), "[@0x1000]:64 bv[63..0]");
}
