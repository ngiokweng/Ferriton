//! Public byte metadata contracts beyond the UTF-8 observation seam.
use ferriton_ast_foundation_core::{
    AstContext, SymbolicExpression, SymbolicRegistry, lift_to_python_bytes, print_node,
    print_node_bytes,
};
use ferriton_modes_core::Mode;
use ferriton_symbolic_variable_core::VariableKind;

#[test]
fn byte_alias_lookup_distinguishes_invalid_utf8_from_replacement_text() {
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let variable = registry
        .new_variable_bytes(VariableKind::Undefined, 0, 8, vec![255, 0, 128])
        .unwrap();
    assert!(std::rc::Rc::ptr_eq(
        &registry.variable_by_name_bytes(&[255, 0, 128]).unwrap(),
        &variable
    ));
    assert!(registry.variable_by_name("�\0�").is_err());
    let node = AstContext::variable(&context, variable).unwrap();
    assert_eq!(print_node_bytes(&node).unwrap(), [255, 0, 128]);
    assert!(print_node(&node).unwrap_err().contains("use the bytes API"));
}

#[test]
fn byte_expression_allocation_preserves_optimization_prefixes_and_copy_rules() {
    let modes = AstContext::default_modes();
    modes.borrow_mut().set_mode(Mode::AstOptimizations, true);
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let variable = registry
        .new_variable(VariableKind::Undefined, 0, 8, String::new())
        .unwrap();
    let node = AstContext::variable(&context, variable).unwrap();
    let expression = registry
        .new_expression_bytes(Some(&node), 2, vec![255, 0])
        .unwrap();
    expression.set_disassembly_bytes(vec![128, 0]);
    let copy = expression.copy_construct();
    assert_eq!(copy.comment_bytes(), [255, 0]);
    assert!(copy.disassembly_bytes().is_empty());
    let destination = SymbolicExpression::new_bytes(Some(node), 9, 2, vec![1]);
    destination.set_disassembly_bytes(vec![254]);
    destination.copy_assign_from(&expression);
    assert_eq!(destination.comment_bytes(), [255, 0]);
    assert_eq!(destination.disassembly_bytes(), [254]);
    assert!(
        lift_to_python_bytes(&context, Some(&expression), true)
            .unwrap()
            .windows(7)
            .any(|part| part == [255, 0, b' ', b'-', b' ', 128, 0])
    );
}

#[test]
fn invalid_string_text_access_is_explicit_and_let_preserves_alias_bytes() {
    let context = AstContext::shared(AstContext::default_modes());
    let node = AstContext::string_bytes(&context, vec![0xed, 0xa0, 0x80]);
    assert!(node.string_value().is_err());
    assert_eq!(node.string_bytes().unwrap(), [0xed, 0xa0, 0x80]);
    let value = AstContext::bitvector(&context, 7u8.into(), 8).unwrap();
    let binding = AstContext::let_bytes(&context, vec![255, 0], &value, &value).unwrap();
    assert!(
        print_node_bytes(&binding)
            .unwrap()
            .windows(2)
            .any(|part| part == [255, 0])
    );
}
