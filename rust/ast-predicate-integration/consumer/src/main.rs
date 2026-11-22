use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, ContextHandle, MemoryAccess, NodeHandle, NodeType,
    SymbolicExpression, dereference, duplicate, extract_nodes, print_node, search,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

fn context() -> ContextHandle {
    AstContext::shared(AstContext::default_modes())
}

fn bv(ctx: &ContextHandle, value: u32, width: u32) -> NodeHandle {
    AstContext::bitvector(ctx, value.into(), width).unwrap()
}

fn public_graph() {
    let ctx = context();
    let input = bv(&ctx, 0x81, 8);
    let zero = bv(&ctx, 0, 8);
    let mut nodes = vec![input.clone()];
    let t = AstContext::equal(&ctx, &input, &input).unwrap();
    let f = AstContext::distinct(&ctx, &input, &input).unwrap();
    for (operation, expected) in [
        (ComparisonOp::Sge, false),
        (ComparisonOp::Sgt, false),
        (ComparisonOp::Sle, true),
        (ComparisonOp::Slt, true),
        (ComparisonOp::Uge, true),
        (ComparisonOp::Ugt, true),
        (ComparisonOp::Ule, false),
        (ComparisonOp::Ult, false),
        (ComparisonOp::Equal, false),
        (ComparisonOp::Distinct, true),
    ] {
        let node = AstContext::comparison(&ctx, operation, &input, &zero).unwrap();
        assert_eq!(node.evaluate(), BigUint::from(expected));
        assert!(node.is_logical());
        nodes.push(node);
    }
    nodes.extend([
        AstContext::iff(&ctx, &t, &f).unwrap(),
        AstContext::land(&ctx, &t, &f).unwrap(),
        AstContext::lnot(&ctx, &t).unwrap(),
        AstContext::lor(&ctx, &t, &f).unwrap(),
        AstContext::lxor(&ctx, &t, &f).unwrap(),
        AstContext::ite(&ctx, &t, &input, &zero).unwrap(),
        AstContext::land_many(&ctx, &[t.clone(), t.clone(), f.clone()]).unwrap(),
        AstContext::lor_many(&ctx, &[f.clone(), t.clone(), f.clone()]).unwrap(),
        AstContext::lxor_many(&ctx, &[t.clone(), t.clone(), t.clone()]).unwrap(),
    ]);
    for operation in [
        BinaryOp::Add,
        BinaryOp::Sub,
        BinaryOp::Mul,
        BinaryOp::And,
        BinaryOp::Or,
        BinaryOp::Xor,
        BinaryOp::Nand,
        BinaryOp::Nor,
        BinaryOp::Xnor,
        BinaryOp::Shl,
        BinaryOp::Lshr,
        BinaryOp::Ashr,
        BinaryOp::Udiv,
        BinaryOp::Urem,
        BinaryOp::Sdiv,
        BinaryOp::Srem,
        BinaryOp::Smod,
    ] {
        nodes.push(AstContext::binary(&ctx, operation, &input, &bv(&ctx, 1, 8)).unwrap());
    }
    for operation in [UnaryOp::Neg, UnaryOp::Not] {
        nodes.push(AstContext::unary(&ctx, operation, &input).unwrap());
    }
    let wide = AstContext::concat(&ctx, &input, &zero).unwrap();
    nodes.extend([
        AstContext::bswap(&ctx, &input).unwrap(),
        AstContext::bvrol(&ctx, &input, 1).unwrap(),
        AstContext::bvror(&ctx, &input, 1).unwrap(),
        wide.clone(),
        AstContext::extract(&ctx, 7, 0, &wide).unwrap(),
        AstContext::sx(&ctx, 8, &input).unwrap(),
        AstContext::zx(&ctx, 8, &input).unwrap(),
    ]);
    let metadata = Rc::new(RefCell::new(
        SymbolicVariable::new(VariableKind::Undefined, 0, 199, 8, "input".into()).unwrap(),
    ));
    let variable = AstContext::variable(&ctx, metadata.clone()).unwrap();
    nodes.push(variable.clone());
    let p = AstContext::equal(&ctx, &variable, &zero).unwrap();
    let expression = SymbolicExpression::new(Some(p.clone()), 19, 2, "predicate".into());
    let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
    nodes.push(reference.clone());
    let choice = AstContext::ite(&ctx, &reference, &input, &zero).unwrap();
    let mut memory = MemoryAccess::new(0x1000, 1).unwrap();
    memory.set_lea(Some(&wide));
    expression.set_origin_memory(&memory);
    assert!(expression.origin_memory().lea().unwrap().ptr_eq(&wide));
    assert!(dereference(&reference).unwrap().ptr_eq(&p));
    assert!(reference.is_logical());
    let copied = duplicate(&choice, false).unwrap();
    let unrolled = duplicate(&choice, true).unwrap();
    AstContext::update_variable(&ctx, metadata.borrow().get_name(), 1u32.into()).unwrap();
    assert_eq!(choice.evaluate(), zero.evaluate());
    assert_eq!(unrolled.evaluate(), zero.evaluate());
    // Native shallow copies retain reference caches without registering their
    // expression root. Explicit init reconnects that copied reference.
    assert_eq!(copied.evaluate(), input.evaluate());
    copied.children()[0].as_ref().unwrap().init(true).unwrap();
    assert_eq!(copied.evaluate(), zero.evaluate());
    expression.set_root(&t).unwrap();
    assert_eq!(choice.evaluate(), input.evaluate());
    assert_eq!(copied.evaluate(), input.evaluate());
    assert_eq!(unrolled.evaluate(), zero.evaluate());
    let mut kinds = BTreeSet::new();
    for node in &nodes {
        for descendant in extract_nodes(node, true, false).unwrap() {
            kinds.insert(descendant.node_type() as u32);
        }
        let found = search(node, Some(node.node_type())).unwrap();
        assert!(found.iter().any(|candidate| candidate.ptr_eq(node)));
        let copy = duplicate(node, false).unwrap();
        assert_eq!(copy.evaluate(), node.evaluate());
        for representation in 0..3 {
            ctx.borrow_mut().set_representation(representation).unwrap();
            assert!(!print_node(node).unwrap().is_empty());
        }
    }
    assert_eq!(kinds.len(), 46);
    for operation in [
        AstContext::bvsge,
        AstContext::bvsgt,
        AstContext::bvsle,
        AstContext::bvslt,
        AstContext::bvuge,
        AstContext::bvugt,
        AstContext::bvule,
        AstContext::bvult,
    ] {
        assert!(operation(&ctx, &input, &zero).unwrap().is_logical());
    }
}

fn modes_and_references() {
    for bits in 0..4 {
        let ctx = context();
        let receiver = context();
        receiver
            .borrow()
            .set_mode(Mode::AstOptimizations, bits & 1 != 0);
        receiver
            .borrow()
            .set_mode(Mode::ConstantFolding, bits & 2 != 0);
        let one = bv(&ctx, 1, 1);
        let wide = bv(&ctx, 0x81, 8);
        let logical = AstContext::equal(&receiver, &one, &one).unwrap();
        assert_eq!(logical.node_type(), NodeType::Equal);
        let selected = AstContext::ite(&receiver, &one, &wide, &logical);
        if bits == 0 {
            assert!(selected.is_err());
        } else {
            assert!(selected.unwrap().ptr_eq(&wide));
        }
        let collection =
            AstContext::land_many(&receiver, &[logical.clone(), logical.clone()]).unwrap();
        assert!(Rc::ptr_eq(&collection.context(), &receiver));
        let binary = AstContext::land(&receiver, &logical, &logical).unwrap();
        assert!(Rc::ptr_eq(&binary.context(), &ctx));
        assert!(!binary.ptr_eq(&logical));
        let expression = SymbolicExpression::new(Some(logical), 71, 2, String::new());
        let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
        let not = AstContext::lnot(&ctx, &reference).unwrap();
        assert!(expression.set_root(&one).is_err());
        assert!(!reference.is_logical());
        let false_node = AstContext::distinct(&ctx, &one, &one).unwrap();
        expression.set_root(&false_node).unwrap();
        assert!(reference.is_logical());
        assert_eq!(not.evaluate(), BigUint::from(1u32));
    }
}

fn deep_graph() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let ctx = context();
            let zero = bv(&ctx, 0, 8);
            let one = bv(&ctx, 1, 8);
            let t = AstContext::equal(&ctx, &zero, &zero).unwrap();
            let f = AstContext::distinct(&ctx, &zero, &zero).unwrap();
            let mut graph = one.clone();
            for step in 0..20_000 {
                graph = match step % 10 {
                    0 => AstContext::bvugt(&ctx, &graph, &zero),
                    1 => AstContext::land(&ctx, &graph, &t),
                    2 => AstContext::lnot(&ctx, &graph),
                    3 => AstContext::lor(&ctx, &graph, &f),
                    4 => AstContext::lxor(&ctx, &graph, &t),
                    5 => AstContext::ite(&ctx, &graph, &one, &zero),
                    6 => AstContext::bswap(&ctx, &graph),
                    7 => AstContext::binary(&ctx, BinaryOp::Add, &graph, &one),
                    8 => AstContext::bvrol(&ctx, &graph, 1),
                    _ => AstContext::reference(
                        &ctx,
                        SymbolicExpression::new(Some(graph.clone()), step, 2, String::new()),
                    ),
                }
                .unwrap();
            }
            assert!(graph.level() >= 20_000);
            assert!(extract_nodes(&graph, true, false).unwrap().len() > 20_000);
            assert_eq!(search(&graph, Some(NodeType::Ite)).unwrap().len(), 2000);
            for unroll in [false, true] {
                let copy = duplicate(&graph, unroll).unwrap();
                assert_eq!(copy.evaluate(), graph.evaluate());
                for representation in 0..3 {
                    ctx.borrow_mut().set_representation(representation).unwrap();
                    assert!(!print_node(&copy).unwrap().is_empty());
                }
                drop(copy);
            }
            drop(graph);
            drop(t);
            drop(f);
            drop(one);
            drop(zero);
            for _ in 0..5 {
                ctx.borrow_mut().garbage();
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn main() {
    public_graph();
    modes_and_references();
    if std::env::args().any(|arg| arg == "--small-stack") {
        deep_graph();
    }
    println!("pure Rust predicate consumer passed");
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_46_kinds_search_expressions_and_memory_lea() {
        super::public_graph();
    }

    #[test]
    fn receiver_modes_identity_and_logical_reference_updates() {
        super::modes_and_references();
    }
}
