use ferriton_ast_foundation_core::{
    AstContext, NodeType, SymbolicExpression, dereference, duplicate, print_node,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use num_bigint::BigUint;

fn context() -> ferriton_ast_foundation_core::ContextHandle {
    AstContext::shared(AstContext::default_modes())
}

fn bv(
    ctx: &ferriton_ast_foundation_core::ContextHandle,
    value: u32,
    width: u32,
) -> ferriton_ast_foundation_core::NodeHandle {
    AstContext::bitvector(ctx, value.into(), width).unwrap()
}

#[test]
fn public_graph_builds_all_seventeen_scalar_node_kinds() {
    let ctx = context();
    let seven = bv(&ctx, 7, 8);
    let two = bv(&ctx, 2, 8);
    let cases: [(BinaryOp, NodeType, u32); 15] = [
        (BinaryOp::Sub, NodeType::Sub, 5),
        (BinaryOp::Mul, NodeType::Mul, 14),
        (BinaryOp::And, NodeType::And, 2),
        (BinaryOp::Or, NodeType::Or, 7),
        (BinaryOp::Nand, NodeType::Nand, 0xfd),
        (BinaryOp::Nor, NodeType::Nor, 0xf8),
        (BinaryOp::Xnor, NodeType::Xnor, 0xfa),
        (BinaryOp::Shl, NodeType::Shl, 28),
        (BinaryOp::Lshr, NodeType::Lshr, 1),
        (BinaryOp::Ashr, NodeType::Ashr, 1),
        (BinaryOp::Udiv, NodeType::Udiv, 3),
        (BinaryOp::Urem, NodeType::Urem, 1),
        (BinaryOp::Sdiv, NodeType::Sdiv, 3),
        (BinaryOp::Srem, NodeType::Srem, 1),
        (BinaryOp::Smod, NodeType::Smod, 1),
    ];
    for (operation, kind, expected) in cases {
        let node = AstContext::binary(&ctx, operation, &seven, &two).unwrap();
        assert_eq!(node.node_type(), kind);
        assert_eq!(node.evaluate(), BigUint::from(expected));
        assert_eq!(node.children().len(), 2);
        assert_eq!(node.parent_count(), 0);
        assert_eq!(
            node.children()
                .iter()
                .flatten()
                .next()
                .unwrap()
                .parent_count(),
            1
        );
        assert!(!print_node(&node).unwrap().is_empty());
    }
    for (operation, kind, expected) in [
        (UnaryOp::Neg, NodeType::Neg, 249u32),
        (UnaryOp::Not, NodeType::Not, 248u32),
    ] {
        let node = AstContext::unary(&ctx, operation, &seven).unwrap();
        assert_eq!(node.node_type(), kind);
        assert_eq!(node.evaluate(), BigUint::from(expected));
        assert!(!print_node(&node).unwrap().is_empty());
    }
}

#[test]
fn raw_bvor_value_composes_without_normalizing_cached_bits() {
    let ctx = context();
    let one = bv(&ctx, 1, 8);
    let wide = bv(&ctx, 256, 16);
    let raw = AstContext::binary(&ctx, BinaryOp::Or, &one, &wide).unwrap();
    assert_eq!(raw.evaluate(), BigUint::from(257u32));
    assert_eq!(raw.bitvector_size(), 8);
    assert_eq!(
        AstContext::binary(&ctx, BinaryOp::Lshr, &raw, &one)
            .unwrap()
            .evaluate(),
        BigUint::from(128u32)
    );
    assert_eq!(
        AstContext::binary(&ctx, BinaryOp::Udiv, &raw, &two(&ctx))
            .unwrap()
            .evaluate(),
        BigUint::from(0x80u32)
    );
    assert_eq!(
        AstContext::binary(&ctx, BinaryOp::Udiv, &raw, &one)
            .unwrap()
            .evaluate(),
        BigUint::from(257u32)
    );
}

fn two(
    ctx: &ferriton_ast_foundation_core::ContextHandle,
) -> ferriton_ast_foundation_core::NodeHandle {
    bv(ctx, 2, 8)
}

#[test]
fn optimizations_use_full_shift_count_and_constant_folding_keeps_native_masks() {
    let ctx = context();
    let value = AstContext::bitvector(&ctx, 128u32.into(), 64).unwrap();
    let shift = AstContext::bitvector(
        &ctx,
        (BigUint::from(1u8) << 32usize) + BigUint::from(1u8),
        64,
    )
    .unwrap();
    assert_eq!(
        AstContext::binary(&ctx, BinaryOp::Lshr, &value, &shift)
            .unwrap()
            .evaluate(),
        BigUint::from(64u8)
    );
    ctx.borrow().set_mode(Mode::AstOptimizations, true);
    let optimized = AstContext::binary(&ctx, BinaryOp::Lshr, &value, &shift).unwrap();
    assert_eq!(optimized.evaluate(), BigUint::from(0u8));
    ctx.borrow().set_mode(Mode::ConstantFolding, true);
    let constant = AstContext::binary(&ctx, BinaryOp::Sub, &two(&ctx), &two(&ctx)).unwrap();
    assert_eq!(constant.node_type(), NodeType::BitVector);
    assert_eq!(constant.evaluate(), BigUint::from(0u8));
}

#[test]
fn graph_nodes_remain_expression_roots_and_plain_dependency_surface() {
    let ctx = context();
    let source = bv(&ctx, 15, 8);
    let operand = bv(&ctx, 3, 8);
    let sum = AstContext::binary(&ctx, BinaryOp::Add, &source, &operand).unwrap();
    let expression = SymbolicExpression::new(Some(sum.clone()), 99, 2, "graph".into());
    let reference = AstContext::reference(&ctx, expression.clone()).unwrap();
    let difference = AstContext::binary(&ctx, BinaryOp::Sub, &reference, &operand).unwrap();
    assert_eq!(difference.evaluate(), BigUint::from(15u8));
    assert_eq!(print_node(&difference).unwrap(), "(bvsub ref!99 (_ bv3 8))");
    assert!(reference.has_parent(&difference));
}

#[test]
fn public_array_select_store_api_is_binding_free_and_snapshot_based() {
    let ctx = context();
    let array = AstContext::array(&ctx, 512);
    assert_eq!(array.node_type(), NodeType::Array);
    assert!(array.is_array());
    assert_eq!(array.bitvector_size(), 0);
    assert_eq!(array.index_size().unwrap(), 512);

    let hash = array.get_hash();
    array.store_byte(u64::MAX, 0x31).unwrap();
    assert_eq!(array.get_hash(), hash);
    assert_eq!(array.select_byte(u64::MAX).unwrap(), 0x31);

    let index_value = (BigUint::from(1u8) << 511usize) + BigUint::from(u64::MAX);
    let index = AstContext::bitvector(&ctx, index_value, 512).unwrap();
    let selected = AstContext::select_node(&ctx, &array, &index).unwrap();
    assert_eq!(selected.node_type(), NodeType::Select);
    assert!(!selected.is_array());
    assert_eq!(selected.bitvector_size(), 8);
    assert_eq!(selected.evaluate(), BigUint::from(0x31u8));

    let byte = bv(&ctx, 0xa7, 8);
    let stored = AstContext::store_node(&ctx, &array, &index, &byte).unwrap();
    assert_eq!(stored.node_type(), NodeType::Store);
    assert!(stored.is_array());
    assert_eq!(stored.bitvector_size(), 0);
    assert_eq!(stored.index_size().unwrap(), 512);
    assert_eq!(stored.select_byte(u64::MAX).unwrap(), 0xa7);
    array.store_byte(u64::MAX, 0x55).unwrap();
    assert_eq!(stored.select_byte(u64::MAX).unwrap(), 0xa7);
    assert_eq!(selected.evaluate(), BigUint::from(0x31u8));

    let copied = duplicate(&stored, false).unwrap();
    assert_eq!(copied.node_type(), NodeType::Store);
    assert_eq!(copied.select_byte(u64::MAX).unwrap(), 0xa7);
    ctx.borrow_mut().set_representation(1).unwrap();
    assert_eq!(
        print_node(&AstContext::declare(&ctx, &array).unwrap()).unwrap(),
        "Memory = bytearray()"
    );
}

#[test]
fn deep_graphs_on_small_stack_child() {
    if std::env::var_os("FERRITON_AST_BITVECTOR_SMALL_STACK_CHILD").is_none() {
        return;
    }

    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let ctx = context();
            let leaf = bv(&ctx, 3, 8);

            let mut unary = leaf.clone();
            for _ in 0..19_999 {
                unary = AstContext::unary(&ctx, UnaryOp::Neg, &unary).unwrap();
            }
            assert_eq!(unary.level(), 20_001);
            assert!(print_node(&unary).unwrap().len() > 100_000);
            let unary_copy = duplicate(&unary, false).unwrap();
            assert_eq!(unary_copy.level(), unary.level());
            assert_eq!(unary_copy.evaluate(), unary.evaluate());
            drop(unary_copy);
            drop(unary);

            let one = bv(&ctx, 1, 8);
            let mut binary = leaf.clone();
            for _ in 0..19_999 {
                binary = AstContext::binary(&ctx, BinaryOp::Add, &binary, &one).unwrap();
            }
            assert_eq!(binary.level(), 20_001);
            assert!(print_node(&binary).unwrap().len() > 100_000);
            let binary_copy = duplicate(&binary, false).unwrap();
            assert_eq!(binary_copy.level(), binary.level());
            assert_eq!(binary_copy.evaluate(), binary.evaluate());
            drop(binary_copy);
            drop(binary);

            let mut references = leaf.clone();
            for id in 1..20_000 {
                let expression =
                    SymbolicExpression::new(Some(references.clone()), id, 2, String::new());
                references = AstContext::reference(&ctx, expression).unwrap();
            }
            assert_eq!(references.level(), 20_001);
            assert!(dereference(&references).unwrap().ptr_eq(&leaf));
            assert!(!print_node(&references).unwrap().is_empty());
            let reference_copy = duplicate(&references, false).unwrap();
            assert_eq!(reference_copy.level(), references.level());
            assert_eq!(reference_copy.evaluate(), references.evaluate());
            drop(reference_copy);
            drop(references);

            drop(one);
            drop(leaf);
            for _ in 0..4 {
                ctx.borrow_mut().garbage();
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn deep_graphs_on_small_stack_subprocess() {
    if std::env::var_os("FERRITON_AST_BITVECTOR_SMALL_STACK_CHILD").is_some() {
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--exact")
        .arg("deep_graphs_on_small_stack_child")
        .arg("--nocapture")
        .env("FERRITON_AST_BITVECTOR_SMALL_STACK_CHILD", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "small-stack child failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
}
