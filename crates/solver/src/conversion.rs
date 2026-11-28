//! Shared graph inspection; backend terms remain temporary query-local values.

use ferriton_ast_foundation_core::NodeHandle;
use num_bigint::BigUint;
#[cfg(feature = "bitwuzla")]
use num_traits::ToPrimitive;

pub(crate) fn children(node: &NodeHandle) -> Result<Vec<NodeHandle>, String> {
    node.children()
        .into_iter()
        .map(|n| n.ok_or_else(|| "solver conversion: null child".into()))
        .collect()
}

#[cfg(feature = "bitwuzla")]
pub(crate) fn integer(node: &NodeHandle) -> Result<u32, String> {
    // Native metadata access narrows uint512 to uint32 rather than rejecting large values.
    Ok((&node.integer_value()? & BigUint::from(u32::MAX))
        .to_u32()
        .unwrap_or(0))
}

pub(crate) fn referenced_root(node: &NodeHandle) -> Result<NodeHandle, String> {
    node.referenced_expression()
        .ok_or("SymbolicExpression::getAst(): No AST defined.")?
        .root()
}

pub(crate) fn decimal(value: &str) -> Result<BigUint, String> {
    let (digits, radix) = if let Some(v) = value.strip_prefix("#x") {
        (v, 16)
    } else if let Some(v) = value.strip_prefix("#b") {
        (v, 2)
    } else {
        (value, 10)
    };
    BigUint::parse_bytes(digits.as_bytes(), radix)
        .ok_or_else(|| "solver returned a non-numeral".into())
}
