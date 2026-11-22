use ferriton_ast_foundation_core::{
    AstContext, ContextHandle, MemoryAccess, NodeHandle, NodeType, SymbolicExpression, dereference,
    duplicate, print_node,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use std::cell::RefCell;
use std::rc::Rc;

fn bv(ctx: &ContextHandle, value: u32, width: u32) -> NodeHandle {
    AstContext::bitvector(ctx, value.into(), width).unwrap()
}

fn context() -> ContextHandle {
    AstContext::shared(AstContext::default_modes())
}

fn public_graph() {
    let ctx = context();
    let input = bv(&ctx, 0x1234, 16);
    let low = AstContext::extract(&ctx, 7, 0, &input).unwrap();
    let high = AstContext::extract(&ctx, 15, 8, &input).unwrap();
    let cases = [
        (
            AstContext::bswap(&ctx, &input).unwrap(),
            NodeType::Bswap,
            0x3412,
        ),
        (
            AstContext::bvrol(&ctx, &low, 1).unwrap(),
            NodeType::Rol,
            0x68,
        ),
        (
            AstContext::bvror(&ctx, &low, 1).unwrap(),
            NodeType::Ror,
            0x1a,
        ),
        (
            AstContext::concat(&ctx, &low, &high).unwrap(),
            NodeType::Concat,
            0x3412,
        ),
        (low.clone(), NodeType::Extract, 0x34),
        (
            AstContext::sx(&ctx, 8, &bv(&ctx, 0x81, 8)).unwrap(),
            NodeType::Sx,
            0xff81,
        ),
        (AstContext::zx(&ctx, 8, &low).unwrap(), NodeType::Zx, 0x34),
    ];
    for (node, kind, expected) in cases {
        assert_eq!(node.node_type(), kind);
        assert_eq!(node.evaluate(), BigUint::from(expected as u32));
        for representation in 0..3 {
            ctx.borrow_mut().set_representation(representation).unwrap();
            assert!(!print_node(&node).unwrap().is_empty());
        }
        let copy = duplicate(&node, false).unwrap();
        assert!(copy.equal_to(&node));
    }
    ctx.borrow_mut().set_representation(0).unwrap();
    let collected = AstContext::concat_many(&ctx, &[high.clone(), low.clone()]).unwrap();
    assert_eq!(collected.evaluate(), input.evaluate());
    let expression = SymbolicExpression::new(Some(collected.clone()), 99, 2, "transforms".into());
    let mut memory = MemoryAccess::new(0x1000, 2).unwrap();
    memory.set_lea(Some(&collected));
    expression.set_origin_memory(&memory);
    assert!(expression.origin_memory().lea().unwrap().ptr_eq(&collected));
    let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
    let graph = AstContext::binary(&ctx, BinaryOp::Add, &reference, &bv(&ctx, 1, 16)).unwrap();
    assert_eq!(graph.evaluate(), BigUint::from(0x1235u32));
    assert!(dereference(&reference).unwrap().ptr_eq(&collected));
    expression
        .set_root(&AstContext::bswap(&ctx, &input).unwrap())
        .unwrap();
    assert_eq!(graph.evaluate(), BigUint::from(0x3413u32));
    // Memory LEA ownership continues to point at the original root.
    assert!(expression.origin_memory().lea().unwrap().ptr_eq(&collected));
}

fn rotation_modes() {
    for bits in 0..8 {
        let ctx = context();
        for (bit, mode) in [
            (0, Mode::AstOptimizations),
            (1, Mode::ConstantFolding),
            (2, Mode::SymbolizeIndexRotation),
        ] {
            ctx.borrow().set_mode(mode, bits & (1 << bit) != 0);
        }
        let value_metadata = Rc::new(RefCell::new(
            SymbolicVariable::new(VariableKind::Undefined, 0, 10, 8, String::new()).unwrap(),
        ));
        let count_metadata = Rc::new(RefCell::new(
            SymbolicVariable::new(VariableKind::Undefined, 0, 11, 8, String::new()).unwrap(),
        ));
        let value = AstContext::variable(&ctx, value_metadata.clone()).unwrap();
        let count = AstContext::variable(&ctx, count_metadata.clone()).unwrap();
        AstContext::update_variable(&ctx, value_metadata.borrow().get_name(), 0x81u32.into())
            .unwrap();
        AstContext::update_variable(&ctx, count_metadata.borrow().get_name(), 1u32.into()).unwrap();
        let rotated = AstContext::bvrol_node(&ctx, &value, &count).unwrap();
        let fixed = AstContext::bvrol(&ctx, &value, 1).unwrap();
        assert_eq!(rotated.evaluate(), BigUint::from(3u32));
        AstContext::update_variable(&ctx, count_metadata.borrow().get_name(), 2u32.into()).unwrap();
        assert_eq!(
            rotated.evaluate(),
            BigUint::from(if bits & 4 == 0 { 3u32 } else { 6u32 })
        );
        AstContext::update_variable(&ctx, value_metadata.borrow().get_name(), 0x12u32.into())
            .unwrap();
        assert_eq!(
            rotated.evaluate(),
            BigUint::from(if bits & 4 == 0 { 0x24u32 } else { 0x48u32 })
        );
        assert_eq!(fixed.evaluate(), BigUint::from(0x24u32));
    }
}

fn deep_graph() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let ctx = context();
            let leaf = bv(&ctx, 0x81, 8);
            let byte = bv(&ctx, 1, 8);
            let mut graph = leaf.clone();
            for index in 0..20_000 {
                graph = match index % 8 {
                    0 => AstContext::bswap(&ctx, &graph),
                    1 => AstContext::bvrol(&ctx, &graph, 1),
                    2 => AstContext::bvror(&ctx, &graph, 1),
                    3 => AstContext::concat(&ctx, &graph, &byte),
                    4 | 6 => AstContext::extract(&ctx, 7, 0, &graph),
                    5 => AstContext::sx(&ctx, 8, &graph),
                    _ => AstContext::zx(&ctx, 8, &graph),
                }
                .unwrap();
                if index % 127 == 0 {
                    let expression =
                        SymbolicExpression::new(Some(graph.clone()), index, 2, String::new());
                    graph = AstContext::reference(&ctx, expression).unwrap();
                }
            }
            assert!(graph.level() >= 20_000);
            for representation in 0..3 {
                ctx.borrow_mut().set_representation(representation).unwrap();
                assert!(!print_node(&graph).unwrap().is_empty());
            }
            let mut pending = vec![graph.clone()];
            let mut visited = 0;
            while let Some(node) = pending.pop() {
                visited += 1;
                if node.node_type() == NodeType::Reference {
                    pending.push(dereference(&node).unwrap());
                } else {
                    pending.extend(node.children().into_iter().flatten());
                }
            }
            assert!(visited > 20_000);
            for unroll in [false, true] {
                let copy = duplicate(&graph, unroll).unwrap();
                assert_eq!(copy.evaluate(), graph.evaluate());
                assert!(!print_node(&copy).unwrap().is_empty());
                drop(copy);
            }
            drop(graph);
            drop(byte);
            drop(leaf);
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
    rotation_modes();
    if std::env::args().any(|arg| arg == "--small-stack") {
        deep_graph();
    }
    println!("pure Rust transform consumer passed");
}

#[cfg(test)]
mod tests {
    #[test]
    fn public_transforms_expressions_and_lea() {
        super::public_graph();
    }

    #[test]
    fn all_eight_rotation_mode_combinations() {
        super::rotation_modes();
    }
}
