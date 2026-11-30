//! Full-width integer preservation through LLVM import and optimization.
#![cfg(feature = "llvm")]

use ferriton_ast_foundation_core::AstContext;
use ferriton_llvm_core::{LlvmContext, LlvmToTriton, parse_ir, simplify_ast_via_llvm};
use ferriton_numeric_core::BinaryOp;
use num_bigint::BigUint;

#[test]
fn imports_positive_and_negative_constants_without_losing_high_limbs() -> Result<(), String> {
    let llvm = LlvmContext::create();
    let ast = AstContext::shared(AstContext::default_modes());
    for (bits, decimal, expected) in [
        (1, "true".to_owned(), BigUint::from(1u8)),
        (
            128,
            (BigUint::from(1u8) << 100usize).to_string(),
            BigUint::from(1u8) << 100usize,
        ),
        (128, "-1".to_owned(), (BigUint::from(1u8) << 128usize) - 1u8),
        (512, "-2".to_owned(), (BigUint::from(1u8) << 512usize) - 2u8),
    ] {
        let text = format!("define i{bits} @constant() {{ ret i{bits} {decimal} }}");
        let module = parse_ir(&llvm, &text)?;
        let node = LlvmToTriton::new(ast.clone())
            .convert_module(&module, "constant")?
            .ok_or("missing constant")?;
        assert_eq!(node.bitvector_size(), bits);
        assert_eq!(node.evaluate(), expected);
    }
    Ok(())
}

#[test]
fn optimization_roundtrips_wide_constants_and_folded_arithmetic() -> Result<(), String> {
    let ast = AstContext::shared(AstContext::default_modes());
    for bits in [65, 128, 256, 512] {
        let high = BigUint::from(1u8) << (bits - 1) as usize;
        let literal = AstContext::bitvector(&ast, high.clone(), bits)?;
        let seven = AstContext::bitvector(&ast, 7u8.into(), bits)?;
        let sum = AstContext::binary(&ast, BinaryOp::Add, &literal, &seven)?;
        for (input, expected) in [(&literal, high.clone()), (&sum, &high + 7u8)] {
            let output = simplify_ast_via_llvm(input)?.ok_or("missing optimized constant")?;
            assert_eq!(output.bitvector_size(), bits);
            assert_eq!(output.evaluate(), expected);
        }
    }
    Ok(())
}
