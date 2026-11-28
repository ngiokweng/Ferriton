//! Public DOT exports preserve live SSA metadata, shared graph identities and lifter lifetime.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, DotLifter, NodeType, SymbolicExpression};
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::VariableKind;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    context
}

#[test]
fn expression_slice_legend_and_clusters_survive_ast_export_with_live_metadata() {
    let mut ctx = context();
    let ast = ctx.ast_context();
    let n = AstContext::bitvector(&ast, 7u32.into(), 8).unwrap();
    let first = ctx.new_expression(Some(&n), "first".into()).unwrap();
    first.set_disassembly("load\0資料".into());
    let reference = AstContext::reference(&ast, first.clone()).unwrap();
    let root = AstContext::binary(&ast, BinaryOp::Add, &reference, &n).unwrap();
    let last = ctx.new_expression(Some(&root), "last".into()).unwrap();
    last.set_disassembly("add\nnext".into());
    let dead = ctx.new_expression(Some(&n), "dead".into()).unwrap();
    dead.set_disassembly("excluded".into());
    let text = ctx.lift_expression_to_dot(Some(&last)).unwrap();
    assert!(text.contains("load\0資料\\ladd\nnext\\l"));
    assert!(!text.contains("excluded"));
    assert!(text.contains(&format!("{} -> {}", reference.identity(), n.identity())));
    assert!(text.contains(&format!("subgraph cluster_{}", root.identity())));
    last.set_disassembly("updated".into());
    let repeated = ctx.lift_to_dot(Some(&n)).unwrap();
    assert!(repeated.contains("updated"));
    assert!(repeated.contains("BVADD"));
    assert!(repeated.contains(&format!("legend -> {} [style=dotted];", n.identity())));
}

#[test]
fn persistent_variable_copies_accumulate_and_new_engines_reset_the_lifter() {
    let mut ctx = context();
    let ast = ctx.ast_context();
    let variable = ctx
        .symbolic_registry_mut()
        .unwrap()
        .new_variable(VariableKind::Undefined, 0, 8, "input".into())
        .unwrap();
    let x = AstContext::variable(&ast, variable).unwrap();
    let root = AstContext::binary(&ast, BinaryOp::Add, &x, &x).unwrap();
    assert_eq!(
        ctx.lift_to_dot(Some(&root))
            .unwrap()
            .matches("fillcolor=lightgreen")
            .count(),
        2
    );
    assert_eq!(
        ctx.lift_to_dot(Some(&root))
            .unwrap()
            .matches("fillcolor=lightgreen")
            .count(),
        4
    );
    ctx.init_engines().unwrap();
    assert_eq!(
        ctx.lift_to_dot(Some(&root))
            .unwrap()
            .matches("fillcolor=lightgreen")
            .count(),
        2
    );
    assert!(ctx.lift_to_dot(Some(&x)).unwrap().contains("BVADD"));
    assert!(
        !DotLifter::new()
            .lift_ast(Some(&x))
            .unwrap()
            .contains("lightgreen")
    );
}

#[test]
fn null_inputs_use_native_priority_without_changing_representation() {
    let mut ctx = ArmContext::new();
    assert!(
        ctx.lift_to_dot(None)
            .unwrap_err()
            .starts_with("Context::checkLifting()")
    );
    assert!(
        ctx.lift_expression_to_dot(None)
            .unwrap_err()
            .starts_with("Context::checkLifting()")
    );
    ctx.set_architecture(Architecture::Arm32);
    ctx.set_ast_representation_mode(2).unwrap();
    assert_eq!(
        ctx.lift_to_dot(None).unwrap_err(),
        "triton::ast::nodesExtraction(): Node cannot be null."
    );
    assert_eq!(
        ctx.lift_expression_to_dot(None).unwrap_err(),
        "SymbolicEngine::sliceExpressions(): expr cannot be null."
    );
    let expression = SymbolicExpression::new(None, 3, 2, String::new());
    assert_eq!(
        ctx.lift_expression_to_dot(Some(&expression)).unwrap_err(),
        "SymbolicExpression::getAst(): No AST defined."
    );
    assert_eq!(ctx.ast_representation_mode(), 2);
}

#[test]
fn callback_exports_share_the_owners_lifter_and_representation() {
    let mut ctx = context();
    let root = AstContext::bitvector(&ctx.ast_context(), 42u32.into(), 8).unwrap();
    let expression = ctx.new_expression(Some(&root), String::new()).unwrap();
    expression.set_disassembly("callback".into());
    let seen = Rc::new(RefCell::new(None));
    let capture = seen.clone();
    ctx.on_register_read(CallbackId(704), move |owner, _| {
        let text = owner.lift_expression_to_dot(Some(&expression))?;
        assert!(text.contains("callback"));
        *capture.borrow_mut() = Some(owner.lift_to_dot(Some(&root))?);
        Ok(())
    });
    let register = ctx.register("x0").unwrap();
    ctx.read_register(&register, true).unwrap();
    let text = seen.borrow();
    assert!(text.as_ref().unwrap().contains("legend ->"));
    assert!(text.as_ref().unwrap().contains("callback"));
}

#[test]
fn arm32_unconditional_predicate_keeps_distinct_constant_allocations() {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Arm32);
    let mut instruction = ferriton_ast_foundation_core::Instruction::default();
    instruction
        .set_opcode(&0xe2801005u32.to_le_bytes())
        .unwrap();
    let instruction = Rc::new(RefCell::new(instruction));
    ctx.processing(&instruction).unwrap();
    let register = ctx.register("r1").unwrap();
    let expression = ctx.symbolic_register(&register).unwrap().unwrap();
    let root = expression.root().unwrap();
    assert_eq!(root.node_type(), NodeType::Ite);
    let predicate = root.children()[0].clone().unwrap();
    let children = predicate.children();
    assert!(
        !children[0]
            .as_ref()
            .unwrap()
            .ptr_eq(children[1].as_ref().unwrap())
    );
    assert_eq!(
        children[0].as_ref().unwrap().evaluate(),
        children[1].as_ref().unwrap().evaluate()
    );
}

#[test]
fn shared_root_metadata_uses_reference_traversal_overwrite_order() {
    for reversed in [false, true] {
        let mut ctx = context();
        let ast = ctx.ast_context();
        let value = AstContext::bitvector(&ast, 3u32.into(), 8).unwrap();
        let first = ctx.new_expression(Some(&value), String::new()).unwrap();
        let second = ctx.new_expression(Some(&value), String::new()).unwrap();
        first.set_disassembly("FIRST".into());
        second.set_disassembly("SECOND".into());
        let first = AstContext::reference(&ast, first).unwrap();
        let second = AstContext::reference(&ast, second).unwrap();
        let (a, b) = if reversed {
            (&second, &first)
        } else {
            (&first, &second)
        };
        let root = AstContext::binary(&ast, BinaryOp::Add, a, b).unwrap();
        let expression = ctx.new_expression(Some(&root), String::new()).unwrap();
        let dot = ctx.lift_expression_to_dot(Some(&expression)).unwrap();
        let expected = if reversed { "FIRST" } else { "SECOND" };
        assert!(dot.contains(&format!("label=\"{expected}\";\n  {};", value.identity())));
    }
}
