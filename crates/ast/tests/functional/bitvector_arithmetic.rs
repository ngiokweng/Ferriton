//! Bitvector arithmetic through AST construction, folding and variable updates.

use ferriton_ast_foundation_core::{AstContext, SymbolicRegistry};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;

#[test]
fn oversized_shifts_agree_across_ast_modes_and_variable_updates() -> Result<(), String> {
    for optimized in [false, true] {
        for folded in [false, true] {
            let modes = AstContext::default_modes();
            modes
                .borrow_mut()
                .set_mode(Mode::AstOptimizations, optimized);
            modes.borrow_mut().set_mode(Mode::ConstantFolding, folded);
            let ast = AstContext::shared(modes.clone());
            let mut registry = SymbolicRegistry::new(modes, ast.clone());
            let count_variable =
                registry.new_variable(VariableKind::Undefined, 0, 128, "count".into())?;
            let count_node = AstContext::variable(&ast, count_variable.clone())?;
            let positive = AstContext::bitvector(&ast, 1u8.into(), 128)?;
            let maximum = (BigUint::from(1u8) << 128usize) - 1u8;
            let negative = AstContext::bitvector(&ast, maximum.clone(), 128)?;
            let left = AstContext::binary(&ast, BinaryOp::Shl, &positive, &count_node)?;
            let logical_right = AstContext::binary(&ast, BinaryOp::Lshr, &positive, &count_node)?;
            let signed_right = AstContext::binary(&ast, BinaryOp::Ashr, &negative, &count_node)?;
            assert_eq!(left.evaluate(), 1u8.into());
            assert_eq!(logical_right.evaluate(), 1u8.into());
            for count in [32usize, 64, 100] {
                let count = BigUint::from(1u8) << count;
                registry.set_concrete_variable_value(&count_variable, count.clone())?;
                assert_eq!(left.evaluate(), 0u8.into());
                assert_eq!(logical_right.evaluate(), 0u8.into());
                assert_eq!(signed_right.evaluate(), maximum);
                let literal = AstContext::bitvector(&ast, count, 128)?;
                for (operation, input, expected) in [
                    (BinaryOp::Shl, &positive, BigUint::from(0u8)),
                    (BinaryOp::Lshr, &positive, BigUint::from(0u8)),
                    (BinaryOp::Ashr, &negative, maximum.clone()),
                ] {
                    assert_eq!(
                        AstContext::binary(&ast, operation, input, &literal)?.evaluate(),
                        expected
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn signed_modulo_retains_512_bit_values_when_folded_or_updated() -> Result<(), String> {
    for folded in [false, true] {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::ConstantFolding, folded);
        let ast = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, ast.clone());
        let variable = registry.new_variable(VariableKind::Undefined, 0, 512, "input".into())?;
        let dividend = AstContext::variable(&ast, variable.clone())?;
        let expected = BigUint::from(1u8) << 510usize;
        let divisor = AstContext::bitvector(&ast, (&expected << 1usize) - 1u8, 512)?;
        let remainder = AstContext::binary(&ast, BinaryOp::Smod, &dividend, &divisor)?;
        registry.set_concrete_variable_value(&variable, expected.clone())?;
        assert_eq!(remainder.evaluate(), expected);
        let literal = AstContext::bitvector(&ast, expected.clone(), 512)?;
        assert_eq!(
            AstContext::binary(&ast, BinaryOp::Smod, &literal, &divisor)?.evaluate(),
            expected
        );
    }
    Ok(())
}

#[test]
fn scalable_values_keep_high_bits_through_arithmetic_extraction_and_updates() -> Result<(), String>
{
    for folded in [false, true] {
        let modes = AstContext::default_modes();
        modes.borrow_mut().set_mode(Mode::ConstantFolding, folded);
        let ast = AstContext::shared(modes.clone());
        let mut registry = SymbolicRegistry::new(modes, ast.clone());
        let variable = registry.new_variable(VariableKind::Undefined, 0, 2048, "z".into())?;
        let input = AstContext::variable(&ast, variable.clone())?;
        let high = (BigUint::from(1u8) << 2047usize) | (BigUint::from(1u8) << 1023usize);
        registry.set_concrete_variable_value(&variable, high.clone())?;
        let shift = AstContext::bitvector(&ast, 1024u32.into(), 2048)?;
        let right = AstContext::binary(&ast, BinaryOp::Lshr, &input, &shift)?;
        assert_eq!(right.evaluate(), BigUint::from(1u8) << 1023usize);
        let upper = AstContext::extract(&ast, 2047, 1024, &input)?;
        let lower = AstContext::extract(&ast, 1023, 0, &input)?;
        assert_eq!(AstContext::concat(&ast, &upper, &lower)?.evaluate(), high);
        let sign = AstContext::extract(&ast, 2047, 2047, &input)?;
        let extended = AstContext::sx(&ast, 2047, &sign)?;
        assert_eq!(extended.evaluate(), (BigUint::from(1u8) << 2048usize) - 1u8);
        registry.set_concrete_variable_value(&variable, BigUint::from(1u8) << 1536usize)?;
        assert_eq!(right.evaluate(), BigUint::from(1u8) << 512usize);
        assert_eq!(upper.evaluate(), BigUint::from(1u8) << 512usize);
        assert_eq!(extended.evaluate(), 0u8.into());
    }
    Ok(())
}
