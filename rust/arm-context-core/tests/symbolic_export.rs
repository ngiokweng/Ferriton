//! Public symbolic-program exports, dependency closure and native failure state.

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{
    AstContext, BasicBlock, Instruction, LogicalOp, SymbolicExpression,
};
use ferriton_numeric_core::BinaryOp;

fn context(arch: Architecture) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(arch);
    ctx
}

#[test]
fn all_three_arm_program_routes_export_their_live_result() {
    for (arch, thumb, words, target) in [
        (
            Architecture::Aarch64,
            false,
            vec![
                0x91000420u32.to_le_bytes().to_vec(),
                0xca010000u32.to_le_bytes().to_vec(),
            ],
            "x0",
        ),
        (
            Architecture::Arm32,
            false,
            vec![
                0xe2801005u32.to_le_bytes().to_vec(),
                0xe0212000u32.to_le_bytes().to_vec(),
            ],
            "r2",
        ),
        (
            Architecture::Arm32,
            true,
            vec![
                0x3001u16.to_le_bytes().to_vec(),
                0x4040u16.to_le_bytes().to_vec(),
            ],
            "r0",
        ),
    ] {
        let mut ctx = context(arch);
        ctx.set_thumb(thumb);
        for name in if arch == Architecture::Aarch64 {
            ["x0", "x1"]
        } else {
            ["r0", "r1"]
        } {
            let register = ctx.register(name).unwrap();
            ctx.write_register(&register, &37u32.into(), false).unwrap();
            ctx.symbolize_register(&register, format!("{name}_input"))
                .unwrap();
        }
        let instructions: Vec<_> = words
            .iter()
            .map(|bytes| {
                let mut instruction = Instruction::default();
                instruction.set_opcode(bytes).unwrap();
                instruction
            })
            .collect();
        let mut block = BasicBlock::from_instructions(&instructions);
        ctx.processing_block(&mut block, 0x4000).unwrap();
        let register = ctx.register(target).unwrap();
        let result = ctx.symbolic_register(&register).unwrap().unwrap();
        for representation in 0..3 {
            ctx.ast_context()
                .borrow_mut()
                .set_representation(representation)
                .unwrap();
            let python = ctx.lift_to_python(Some(&result), true).unwrap();
            let smt = ctx.lift_to_smt(Some(&result), false, true).unwrap();
            assert!(python.contains(&format!("ref_{} = ", result.id())));
            assert!(smt.contains(&format!("(define-fun ref!{} ", result.id())));
            let address = if thumb { "0x4002:" } else { "0x4004:" };
            assert!(python.contains(address));
            assert!(smt.contains(address));
            assert_eq!(ctx.ast_context().borrow().representation(), representation);
        }
    }
}

#[test]
fn query_assertions_preserve_duplicate_conjunct_order_and_failure_mode() {
    let mut ctx = context(Architecture::Aarch64);
    let ast = ctx.ast_context();
    let one = AstContext::bitvector(&ast, 1u32.into(), 8).unwrap();
    let two = AstContext::bitvector(&ast, 2u32.into(), 8).unwrap();
    let p = AstContext::equal(&ast, &one, &one).unwrap();
    let q = AstContext::equal(&ast, &two, &two).unwrap();
    let root = AstContext::logical_many(&ast, LogicalOp::And, &[p.clone(), q, p]).unwrap();
    let expr = ctx.new_expression(Some(&root), "predicate".into()).unwrap();
    let smt = ctx.lift_to_smt(Some(&expr), true, false).unwrap();
    assert!(smt.ends_with("(assert (= (_ bv1 8) (_ bv1 8)))\n(assert (= (_ bv2 8) (_ bv2 8)))\n(assert (= (_ bv1 8) (_ bv1 8)))\n(check-sat)\n(get-model)\n"));
    ast.borrow_mut().set_representation(2).unwrap();
    let bad = ctx.new_expression(Some(&one), "".into()).unwrap();
    assert_eq!(
        ctx.lift_to_smt(Some(&bad), true, false).unwrap_err(),
        "AssertNode::init(): Must take a logical node as argument."
    );
    assert_eq!(ast.borrow().representation(), 0);
}

#[test]
fn dependencies_are_sorted_unused_expressions_excluded_and_comments_are_optional() {
    let mut ctx = context(Architecture::Aarch64);
    let ast = ctx.ast_context();
    let n = AstContext::bitvector(&ast, 7u32.into(), 64).unwrap();
    let first = ctx.new_expression(Some(&n), "first".into()).unwrap();
    let unused = ctx.new_expression(Some(&n), "unused".into()).unwrap();
    let reference = AstContext::reference(&ast, first.clone()).unwrap();
    let root = AstContext::binary(&ast, BinaryOp::Add, &reference, &reference).unwrap();
    let last = ctx.new_expression(Some(&root), "last".into()).unwrap();
    last.set_disassembly("0x4000: add x0, x1, x1".into());
    let source = ctx.lift_to_python(Some(&last), false).unwrap();
    assert!(source.contains("# first"));
    assert!(source.contains("# last"));
    assert!(!source.contains("unused"));
    assert!(!source.contains("0x4000"));
    assert_eq!(source.matches("ref_0 = ").count(), 1);
    assert!(source.find("ref_0 = ").unwrap() < source.find("ref_2 = ").unwrap());
    assert!(
        ctx.lift_to_python(Some(&last), true)
            .unwrap()
            .contains("# last - 0x4000")
    );
    assert!(
        ctx.lift_to_smt(Some(&last), false, true)
            .unwrap()
            .contains("; last - 0x4000")
    );
    drop(unused);
}

#[test]
fn absent_lifter_precedes_null_expression_and_graph_errors_preserve_target_mode() {
    let ctx = ArmContext::new();
    assert_eq!(
        ctx.lift_to_python(None, false).unwrap_err(),
        "Context::checkLifting(): Lifting engine is undefined, you should define an architecture first."
    );
    let ctx = context(Architecture::Arm32);
    let ast = ctx.ast_context();
    ast.borrow_mut().set_representation(2).unwrap();
    assert_eq!(
        ctx.lift_to_python(None, false).unwrap_err(),
        "SymbolicEngine::sliceExpressions(): expr cannot be null."
    );
    assert_eq!(ast.borrow().representation(), 1);
    let empty = SymbolicExpression::new(None, 0, 2, String::new());
    assert_eq!(
        ctx.lift_to_smt(Some(&empty), false, false).unwrap_err(),
        "SymbolicExpression::getAst(): No AST defined."
    );
    assert_eq!(ast.borrow().representation(), 0);
}

#[test]
fn scoped_exports_observe_the_same_owner_during_a_concrete_callback() {
    use ferriton_arm_context_core::CallbackId;
    use std::{cell::RefCell, rc::Rc};
    let mut ctx = context(Architecture::Aarch64);
    let n = AstContext::bitvector(&ctx.ast_context(), 42u32.into(), 8).unwrap();
    let expression = ctx.new_expression(Some(&n), "callback".into()).unwrap();
    let expected = (
        ctx.lift_to_python(Some(&expression), true).unwrap(),
        ctx.lift_to_smt(Some(&expression), false, true).unwrap(),
    );
    let observed = Rc::new(RefCell::new(None));
    let capture = observed.clone();
    ctx.on_register_read(CallbackId(901), move |owner, _| {
        *capture.borrow_mut() = Some((
            owner.lift_to_python(Some(&expression), true)?,
            owner.lift_to_smt(Some(&expression), false, true)?,
        ));
        Ok(())
    });
    let register = ctx.register("x0").unwrap();
    ctx.read_register(&register, true).unwrap();
    assert_eq!(*observed.borrow(), Some(expected));
}
