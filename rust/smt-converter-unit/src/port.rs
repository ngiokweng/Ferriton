//! Verification transport for direct public SMT converters; all conversion lives in solver-core.
#![forbid(unsafe_code)]

use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, ContextHandle, LogicalOp, NodeHandle, SymbolicRegistry, print_node,
};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use ferriton_solver_core::{TritonToBitwuzla, TritonToZ3, Z3ToTriton, bitwuzla::TermManager};
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde_json::{Value, json};

fn fixtures(
    context: &ContextHandle,
    registry: &mut SymbolicRegistry,
    width: u32,
    value: BigUint,
    group: &str,
) -> Result<Vec<NodeHandle>, String> {
    let v = registry.new_variable(VariableKind::Undefined, 0, width, "first".into())?;
    let w = registry.new_variable(VariableKind::Undefined, 0, width, "second".into())?;
    let x = AstContext::variable(context, v.clone())?;
    let y = AstContext::variable(context, w.clone())?;
    registry.set_concrete_variable_value(&v, value)?;
    registry.set_concrete_variable_value(&w, 1u8.into())?;
    let bv = |value: u32, size| AstContext::bitvector(context, value.into(), size);
    let eq = AstContext::equal(context, &x, &y)?;
    let ne = AstContext::distinct(context, &x, &y)?;
    match group {
        "arith" => {
            let mut out = vec![x.clone(), y.clone(), bv(0, width)?, bv(3, width)?];
            for op in [
                BinaryOp::Add,
                BinaryOp::Sub,
                BinaryOp::Mul,
                BinaryOp::And,
                BinaryOp::Or,
                BinaryOp::Xor,
                BinaryOp::Nand,
                BinaryOp::Nor,
                BinaryOp::Xnor,
            ] {
                out.push(AstContext::binary(context, op, &x, &y)?);
            }
            for op in [UnaryOp::Not, UnaryOp::Neg] {
                out.push(AstContext::unary(context, op, &x)?);
            }
            for op in [
                BinaryOp::Sdiv,
                BinaryOp::Udiv,
                BinaryOp::Srem,
                BinaryOp::Urem,
                BinaryOp::Smod,
                BinaryOp::Shl,
                BinaryOp::Lshr,
                BinaryOp::Ashr,
            ] {
                out.push(AstContext::binary(context, op, &x, &y)?);
            }
            out.extend([
                AstContext::bvrol(context, &x, 3)?,
                AstContext::bvror(context, &x, 3)?,
                AstContext::extract(context, width - 1, 0, &x)?,
                AstContext::ite(context, &eq, &x, &y)?,
            ]);
            if width < 512 {
                out.extend([
                    AstContext::zx(context, 1, &x)?,
                    AstContext::sx(context, 1, &x)?,
                ]);
            }
            if width <= 256 {
                out.push(AstContext::concat(context, &x, &y)?);
            }
            if width.is_multiple_of(8) {
                out.push(AstContext::bswap(context, &x)?);
            }
            Ok(out)
        }
        "predicate" => {
            let mut out = vec![eq.clone(), ne.clone()];
            for op in [
                ComparisonOp::Ule,
                ComparisonOp::Ult,
                ComparisonOp::Uge,
                ComparisonOp::Ugt,
                ComparisonOp::Sle,
                ComparisonOp::Slt,
                ComparisonOp::Sge,
                ComparisonOp::Sgt,
            ] {
                out.push(AstContext::comparison(context, op, &x, &y)?);
            }
            out.push(AstContext::iff(context, &eq, &ne)?);
            for op in [LogicalOp::And, LogicalOp::Or, LogicalOp::Xor] {
                out.push(AstContext::logical_many(
                    context,
                    op,
                    &[eq.clone(), ne.clone()],
                )?);
            }
            out.extend([
                AstContext::lnot(context, &eq)?,
                AstContext::forall(context, &[x], &eq)?,
            ]);
            Ok(out)
        }
        "array" => {
            let array = AstContext::array(context, width);
            let stored = AstContext::store_node(context, &array, &x, &bv(42, 8)?)?;
            Ok(vec![
                array,
                stored.clone(),
                AstContext::select_node(context, &stored, &x)?,
            ])
        }
        "errors" => Ok(vec![
            AstContext::integer(context, 123u8.into()),
            AstContext::string(context, "unbound".into()),
            AstContext::assert_(context, &eq)?,
            AstContext::declare(context, &x)?,
            AstContext::compound(context, &[x.clone(), y.clone()])?,
            AstContext::let_(context, "bound".into(), &x, &y)?,
        ]),
        _ => {
            let expression = registry.new_expression(Some(&x), 0, "reference".into())?;
            Ok(vec![
                x.clone(),
                x.clone(),
                y.clone(),
                AstContext::binary(context, BinaryOp::Add, &x, &y)?,
                AstContext::reference(context, expression)?,
                bv(1, 8)?,
                bv(1, 128)?,
            ])
        }
    }
}

fn observe(arg: &Value) -> Result<Value, String> {
    let width = arg["width"].as_u64().ok_or("invalid request")? as u32;
    let value = BigUint::parse_bytes(
        arg["value"].as_str().ok_or("invalid request")?.as_bytes(),
        10,
    )
    .ok_or("invalid request")?;
    let modes = AstContext::default_modes();
    let context = AstContext::shared(modes.clone());
    let mut registry = SymbolicRegistry::new(modes, context.clone());
    let nodes = fixtures(
        &context,
        &mut registry,
        width,
        value,
        arg["op"].as_str().ok_or("invalid request")?,
    )?;
    let mut outputs = Vec::new();
    let mut reversed = Vec::new();
    let mut variables = Vec::new();
    let mut sorts = Vec::new();
    if arg["backend"] == "z3" {
        let mut converter = TritonToZ3::new(arg["eval"].as_bool().ok_or("invalid request")?);
        let reverse = Z3ToTriton::new(context);
        for node in &nodes {
            match converter.convert(node) {
                Ok(term) => {
                    outputs.push(term.to_string());
                    reversed.push(
                        reverse
                            .convert(&term)
                            .and_then(|node| print_node(&node))
                            .unwrap_or_else(|e| format!("error:{e}")),
                    );
                }
                Err(e) => {
                    outputs.push(format!("error:{e}"));
                    reversed.push("skipped".into());
                }
            }
        }
        for (name, variable) in &converter.variables {
            variables.push(format!(
                "{name}:{}:{}",
                variable.borrow().get_id(),
                variable.borrow()
            ));
        }
    } else {
        let manager = TermManager::new();
        let mut converter =
            TritonToBitwuzla::new(&manager, arg["eval"].as_bool().ok_or("invalid request")?);
        for node in &nodes {
            outputs.push(match converter.convert(node) {
                Ok(Some(term)) => term.to_string(),
                Ok(None) => "null".into(),
                Err(e) => format!("error:{e}"),
            });
        }
        for (term, variable) in converter.variables() {
            variables.push(format!(
                "{}:{}:{}",
                term.symbol().unwrap_or_default(),
                variable.borrow().get_id(),
                variable.borrow()
            ));
        }
        sorts.extend(converter.bitvector_sorts().keys().copied());
    }
    variables.sort();
    Ok(json!({"outputs":outputs,"reverse":reversed,"sorts":sorts,"variables":variables}))
}

/// Return recorded direct converter observations for one validated fixture request.
pub fn scenario(request: String) -> Result<String, String> {
    let Ok(arg) = serde_json::from_str::<Value>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let valid = arg.as_object().is_some_and(|obj| {
        obj.len() == 5
            && ["backend", "eval", "width", "value", "op"]
                .iter()
                .all(|key| obj.contains_key(*key))
    }) && ["z3", "bitwuzla"].contains(&arg["backend"].as_str().unwrap_or_default())
        && arg["eval"].is_boolean()
        && arg["width"]
            .as_u64()
            .is_some_and(|w| (1..=512).contains(&w))
        && ["arith", "predicate", "array", "errors", "reuse"]
            .contains(&arg["op"].as_str().unwrap_or_default())
        && arg["value"].as_str().is_some_and(|s| {
            !s.is_empty()
                && s.len() <= 155
                && s.bytes().all(|b| b.is_ascii_digit())
                && BigUint::parse_bytes(s.as_bytes(), 10).is_some_and(|v| {
                    v < (BigUint::from(1u8) << arg["width"].as_u64().unwrap_or(0) as usize)
                })
        });
    if !valid {
        return Ok("\"invalid request\"".into());
    }
    serde_json::to_string(&observe(&arg).unwrap_or_else(|e| json!(format!("error:{e}"))))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_transport_inputs_without_touching_backend_state() {
        for input in ["null", "{}", "[]", "42", "\"text\""] {
            assert_eq!(scenario(input.into()).unwrap(), "\"invalid request\"");
        }
    }
}
