#![cfg(feature = "llvm")]

use ferriton_ast_foundation_core::{AstContext, NodeHandle, SymbolicRegistry};
use ferriton_llvm_core::{LlvmContext, LlvmToTriton, lift_to_llvm, parse_ir};
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;

fn roundtrip(node: &NodeHandle, optimized: bool) -> Result<NodeHandle, String> {
    let ir = lift_to_llvm(node, "test", optimized)?;
    assert!(!ir.contains(" poison") && !ir.contains(" undef"), "{ir}");
    let llvm = LlvmContext::create();
    let module = parse_ir(&llvm, &ir)?;
    module.verify().map_err(|error| error.to_string())?;
    let result = LlvmToTriton::new(node.context())
        .convert_module(&module, "test")
        .map_err(|e| format!("{e}\n{ir}"))?
        .ok_or_else(|| format!("missing result\n{ir}"))?;
    assert_eq!(result.bitvector_size(), node.bitvector_size(), "{ir}");
    assert_eq!(result.evaluate(), node.evaluate(), "{ir}");
    Ok(result)
}

#[test]
fn rotations_wrap_at_the_operand_width() -> Result<(), String> {
    let ast = AstContext::shared(AstContext::default_modes());
    for width in [8, 1, 7, 13, 65, 127, 512] {
        let value = (BigUint::from(1u8) << (width - 1) as usize) | BigUint::from(1u8);
        let x = AstContext::bitvector(&ast, value, width)?;
        for count in [0, 1, width - 1, width, width + 1, 2 * width, u32::MAX] {
            for rotate in [AstContext::bvrol, AstContext::bvror] {
                let node = rotate(&ast, &x, count)?;
                for optimized in [false, true] {
                    roundtrip(&node, optimized)?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn symbolic_arithmetic_matches_ast_after_reassignment() -> Result<(), String> {
    use BinaryOp::*;
    for width in [1, 2, 5, 8, 13, 65, 128, 512] {
        let modes = AstContext::default_modes();
        let ast = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, ast.clone());
        let a = registry.new_variable(VariableKind::Undefined, 0, width, "a".into())?;
        let b = registry.new_variable(VariableKind::Undefined, 0, width, "b".into())?;
        let x = AstContext::variable(&ast, a.clone())?;
        let y = AstContext::variable(&ast, b.clone())?;
        let high = BigUint::from(1u8) << (width - 1) as usize;
        let max = (&high << 1usize) - 1u8;
        let mut values = vec![0u8.into(), 1u8.into(), &high - 1u8, high, max.clone()];
        values.extend([width - 1, width, width + 1].map(|n| BigUint::from(n) & &max));
        values.sort();
        values.dedup();
        let mut expressions = Vec::new();
        for op in [Shl, Lshr, Ashr, Udiv, Urem, Sdiv, Srem, Smod, Add, Sub, Mul] {
            expressions.push(AstContext::binary(&ast, op, &x, &y)?);
        }
        for count in [0, 1, width, width + 1] {
            expressions.push(AstContext::bvrol(&ast, &x, count)?);
            expressions.push(AstContext::bvror(&ast, &x, count)?);
        }
        for original in expressions {
            for optimized in [false, true] {
                let imported = roundtrip(&original, optimized)?;
                for lhs in &values {
                    registry.set_concrete_variable_value(&a, lhs.clone())?;
                    for rhs in &values {
                        registry.set_concrete_variable_value(&b, rhs.clone())?;
                        assert_eq!(
                            original.evaluate(),
                            imported.evaluate(),
                            "{:?} i{width} {lhs} {rhs} optimized={optimized}",
                            original.node_type()
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn constant_edge_cases_are_defined_before_and_after_o3() -> Result<(), String> {
    use BinaryOp::*;
    let ast = AstContext::shared(AstContext::default_modes());
    for (x, y) in [
        (0x80u8, 0xffu8),
        (0x80, 0),
        (0x7f, 0),
        (125, 126),
        (131, 130),
        (0xff, 8),
        (1, 9),
    ] {
        let a = AstContext::bitvector(&ast, x.into(), 8)?;
        let b = AstContext::bitvector(&ast, y.into(), 8)?;
        for op in [Shl, Lshr, Ashr, Udiv, Urem, Sdiv, Srem, Smod, Add, Sub, Mul] {
            let node = AstContext::binary(&ast, op, &a, &b)?;
            for optimized in [false, true] {
                roundtrip(&node, optimized)?;
            }
        }
    }
    Ok(())
}

#[test]
fn funnel_shifts_reduce_the_count_before_selecting_bits() -> Result<(), String> {
    let llvm = LlvmContext::create();
    let ast = AstContext::shared(AstContext::default_modes());
    for count in [0, 4, 8, 12, 16] {
        for (op, expected) in [
            ("fshl", if count % 8 == 0 { 0x12u8 } else { 0x23 }),
            ("fshr", if count % 8 == 0 { 0x34u8 } else { 0x23 }),
        ] {
            let ir = format!(
                "declare i8 @llvm.{op}.i8(i8, i8, i8)
                define i8 @test() {{
                    %v = call i8 @llvm.{op}.i8(i8 18, i8 52, i8 {count})
                    ret i8 %v
                }}"
            );
            let module = parse_ir(&llvm, &ir)?;
            let node = LlvmToTriton::new(ast.clone())
                .convert_module(&module, "test")?
                .unwrap();
            assert_eq!(node.evaluate(), expected.into());
        }
    }
    Ok(())
}
