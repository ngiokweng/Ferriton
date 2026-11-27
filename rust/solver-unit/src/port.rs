//! Characterization transport for the complete Solver module.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext, Model, SolverKind, SolverStatus};
use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, LogicalOp, NodeHandle, VariableHandle,
};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use num_bigint::BigUint;
use serde_json::{Value, json};
use std::collections::HashMap;

fn number(v: &Value) -> Result<u32, String> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| "invalid expression".into())
}
fn decimal(v: &Value) -> Result<BigUint, String> {
    let text = v
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| v.to_string());
    let modulus = BigUint::from(1u8) << 512usize;
    if let Some(digits) = text.strip_prefix('-') {
        let value = BigUint::parse_bytes(digits.as_bytes(), 10).ok_or("invalid expression")?;
        return Ok((&modulus - (value % &modulus)) % modulus);
    }
    BigUint::parse_bytes(text.as_bytes(), 10).ok_or_else(|| "invalid expression".into())
}

fn build(
    spec: &Value,
    ctx: &mut ArmContext,
    arg: &Value,
    variables: &mut HashMap<u32, (VariableHandle, NodeHandle)>,
) -> Result<Option<NodeHandle>, String> {
    let args = spec
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("invalid expression")?;
    let name = args[0].as_str().ok_or("invalid expression")?;
    let args = &args[1..];
    let ast = ctx.ast_context();
    let get = |i: usize| args.get(i).ok_or_else(|| "invalid expression".to_string());
    if name == "null" {
        return Ok(None);
    }
    if name == "integer" {
        return Err("'AstContext' object has no attribute 'integer'".into());
    }
    if name == "var" {
        let index = number(get(0)?)?;
        if index >= 3 {
            return Err("invalid variable".into());
        }
        if let Some((_, node)) = variables.get(&index) {
            return Ok(Some(node.clone()));
        }
        let variable =
            ctx.new_symbolic_variable(number(&arg["width"])?, format!("input{index}"))?;
        let node = AstContext::variable(&ast, variable.clone())?;
        ctx.set_concrete_variable_value(&variable, decimal(&arg["values"][index as usize])?)?;
        variables.insert(index, (variable, node.clone()));
        return Ok(Some(node));
    }
    match name {
        "bv" => {
            return Ok(Some(AstContext::bitvector(
                &ast,
                decimal(get(0)?)?,
                number(get(1)?)?,
            )?));
        }
        "string" => {
            return Ok(Some(AstContext::string(
                &ast,
                get(0)?.as_str().ok_or("invalid expression")?.to_string(),
            )));
        }
        "array" => return Ok(Some(AstContext::array(&ast, number(get(0)?)?))),
        _ => (),
    }
    let mut child = |i: usize| {
        build(get(i)?, ctx, arg, variables)?.ok_or_else(|| "invalid expression".to_string())
    };
    let node = match name {
        "reference" => {
            let node = child(0)?;
            let expression = ctx.new_expression(Some(&node), "solver reference".into())?;
            AstContext::reference(&ast, expression)?
        }
        "let" => {
            let bound = child(1)?;
            let body = child(2)?;
            AstContext::let_(
                &ast,
                get(0)?.as_str().ok_or("invalid expression")?.into(),
                &bound,
                &body,
            )?
        }
        "forall" => {
            let mut nodes = Vec::new();
            for i in 0..args.len() {
                nodes.push(child(i)?);
            }
            let body = nodes.pop().ok_or("invalid expression")?;
            AstContext::forall(&ast, &nodes, &body)?
        }
        "extract" => {
            let node = child(2)?;
            AstContext::extract(&ast, number(get(0)?)?, number(get(1)?)?, &node)?
        }
        "sx" | "zx" => {
            let node = child(1)?;
            if name == "sx" {
                AstContext::sx(&ast, number(get(0)?)?, &node)?
            } else {
                AstContext::zx(&ast, number(get(0)?)?, &node)?
            }
        }
        "bvrol" | "bvror" => {
            let node = child(0)?;
            let rotation = AstContext::bitvector(&ast, decimal(get(1)?)?, number(&arg["width"])?)?;
            if name == "bvrol" {
                AstContext::bvrol_node(&ast, &node, &rotation)?
            } else {
                AstContext::bvror_node(&ast, &node, &rotation)?
            }
        }
        "land" | "lor" | "lxor" | "concat" => {
            let nodes = (0..args.len())
                .map(&mut child)
                .collect::<Result<Vec<_>, _>>()?;
            if name == "concat" {
                AstContext::concat_many(&ast, &nodes)?
            } else {
                AstContext::logical_many(
                    &ast,
                    match name {
                        "land" => LogicalOp::And,
                        "lor" => LogicalOp::Or,
                        _ => LogicalOp::Xor,
                    },
                    &nodes,
                )?
            }
        }
        "assert" => AstContext::assert_(&ast, &child(0)?)?,
        "lnot" => AstContext::lnot(&ast, &child(0)?)?,
        "bswap" => AstContext::bswap(&ast, &child(0)?)?,
        "bvneg" | "bvnot" => AstContext::unary(
            &ast,
            if name == "bvneg" {
                UnaryOp::Neg
            } else {
                UnaryOp::Not
            },
            &child(0)?,
        )?,
        "iff" => AstContext::iff(&ast, &child(0)?, &child(1)?)?,
        "ite" => AstContext::ite(&ast, &child(0)?, &child(1)?, &child(2)?)?,
        "select" => AstContext::select_node(&ast, &child(0)?, &child(1)?)?,
        "store" => AstContext::store_node(&ast, &child(0)?, &child(1)?, &child(2)?)?,
        _ => {
            let left = child(0)?;
            let right = child(1)?;
            let comparison = match name {
                "eq" => Some(ComparisonOp::Equal),
                "distinct" => Some(ComparisonOp::Distinct),
                "bvuge" => Some(ComparisonOp::Uge),
                "bvugt" => Some(ComparisonOp::Ugt),
                "bvule" => Some(ComparisonOp::Ule),
                "bvult" => Some(ComparisonOp::Ult),
                "bvsge" => Some(ComparisonOp::Sge),
                "bvsgt" => Some(ComparisonOp::Sgt),
                "bvsle" => Some(ComparisonOp::Sle),
                "bvslt" => Some(ComparisonOp::Slt),
                _ => None,
            };
            if let Some(op) = comparison {
                AstContext::comparison(&ast, op, &left, &right)?
            } else {
                let op = match name {
                    "bvadd" => BinaryOp::Add,
                    "bvsub" => BinaryOp::Sub,
                    "bvmul" => BinaryOp::Mul,
                    "bvand" => BinaryOp::And,
                    "bvor" => BinaryOp::Or,
                    "bvxor" => BinaryOp::Xor,
                    "bvnand" => BinaryOp::Nand,
                    "bvnor" => BinaryOp::Nor,
                    "bvxnor" => BinaryOp::Xnor,
                    "bvshl" => BinaryOp::Shl,
                    "bvlshr" => BinaryOp::Lshr,
                    "bvashr" => BinaryOp::Ashr,
                    "bvudiv" => BinaryOp::Udiv,
                    "bvurem" => BinaryOp::Urem,
                    "bvsdiv" => BinaryOp::Sdiv,
                    "bvsrem" => BinaryOp::Srem,
                    "bvsmod" => BinaryOp::Smod,
                    _ => return Err("invalid expression".into()),
                };
                AstContext::binary(&ast, op, &left, &right)?
            }
        }
    };
    Ok(Some(node))
}

fn models(items: Vec<Model>) -> Value {
    Value::Array(
        items
            .into_iter()
            .map(|model| {
                Value::Array(
                    model
                        .into_iter()
                        .map(|(id, entry)| {
                            json!([
                                id,
                                entry.value().to_string(),
                                entry.size().ok(),
                                entry.to_string(),
                                entry.variable().map(|v| v.borrow().to_string())
                            ])
                        })
                        .collect(),
                )
            })
            .collect(),
    )
}

fn run(arg: &Value) -> Result<Value, String> {
    let mut ctx = ArmContext::new();
    match arg["arch"].as_u64() {
        Some(1) => ctx.set_architecture(Architecture::Aarch64),
        Some(2) => ctx.set_architecture(Architecture::Arm32),
        _ => (),
    }
    ctx.set_solver(if arg["backend"] == "z3" {
        SolverKind::Z3
    } else {
        SolverKind::Bitwuzla
    })?;
    ctx.set_solver_timeout(number(&arg["timeout"])?)?;
    ctx.set_solver_memory_limit(number(&arg["memory"])?)?;
    let op = arg["op"].as_str().ok_or("invalid request")?;
    if op == "selection" {
        let before = ctx.get_solver()? as u32;
        let mut errors = Vec::new();
        for kind in [0, 1, 99] {
            if let Err(error) = ctx.set_solver_id(kind) {
                errors.push(error);
            }
        }
        return Ok(json!([before, ctx.get_solver()? as u32, errors]));
    }
    if op == "lifecycle" {
        let before = ctx.get_solver()? as u32;
        ctx.reset();
        return Ok(json!([before, ctx.get_solver()? as u32]));
    }
    let node = build(&arg["expr"], &mut ctx, arg, &mut HashMap::new())?;
    if node.is_none() {
        return Err(match op {
            "model" => "TritonContext::getModel(): Expects a AstNode as node argument.",
            "models" => "TritonContext::getModels(): Expects a AstNode as node argument.",
            "sat" => "TritonContext::isSat(): Expects a AstNode as argument.",
            "evaluate" => "TritonContext::evaluateAstViaSolver(): Expects a AstNode as argument.",
            _ => "TritonContext::simplify(): Expects a AstNode or a BasicBlock as obj argument.",
        }
        .into());
    }
    match op {
        "evaluate" => Ok(json!(
            ctx.evaluate_ast_via_solver(node.as_ref())?.to_string()
        )),
        "simplify" => {
            let n = ctx.simplify_with_solver(node.as_ref(), true)?;
            Ok(json!([
                ferriton_ast_foundation_core::print_node(&n)?,
                n.evaluate().to_string(),
                n.bitvector_size(),
                n.is_symbolized(),
                n.is_logical(),
                n.node_type() as u32
            ]))
        }
        "sat" => Ok(json!([ctx.is_sat(node.as_ref(), None, 0, None)?])),
        _ => {
            let mut status = SolverStatus::Unknown;
            let models = if op == "model" {
                vec![ctx.get_model(node.as_ref(), Some(&mut status), 0, None)?]
            } else {
                ctx.get_models(
                    node.as_ref(),
                    number(&arg["limit"])?,
                    Some(&mut status),
                    0,
                    None,
                )?
            };
            Ok(json!([self::models(models), status as u32]))
        }
    }
}

/// Observe a serialized Solver scenario using the production shared graph and Context.
pub fn scenario(request: String) -> Result<String, String> {
    let Ok(arg) = serde_json::from_str::<Value>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let keys = [
        "backend", "op", "arch", "width", "expr", "limit", "timeout", "memory", "values",
    ];
    let valid = arg
        .as_object()
        .is_some_and(|a| a.len() == keys.len() && keys.iter().all(|k| a.contains_key(*k)))
        && ["arch", "width", "limit", "timeout", "memory"]
            .iter()
            .all(|k| number(&arg[*k]).is_ok())
        && arg["arch"].as_u64().is_some_and(|a| a <= 2)
        && arg["width"]
            .as_u64()
            .is_some_and(|n| (1..=512).contains(&n))
        && arg["limit"].as_u64().is_some_and(|n| n <= 32)
        && arg["backend"]
            .as_str()
            .is_some_and(|b| ["z3", "bitwuzla"].contains(&b))
        && arg["op"].as_str().is_some_and(|op| {
            [
                "sat",
                "model",
                "models",
                "evaluate",
                "simplify",
                "lifecycle",
                "selection",
            ]
            .contains(&op)
        })
        && arg["values"].as_array().is_some_and(|v| {
            v.len() == 3
                && v.iter().all(|s| {
                    s.as_str().is_some_and(|s| {
                        !s.is_empty() && s.len() <= 155 && s.bytes().all(|b| b.is_ascii_digit())
                    })
                })
        });
    if !valid {
        return Ok("\"invalid request\"".into());
    }
    Ok(match run(&arg) {
        Ok(value) => value,
        Err(error) => json!({"error":error}),
    }
    .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_transport_does_not_construct_solver_state() {
        assert_eq!(scenario("null".into()).unwrap(), "\"invalid request\"");
        assert_eq!(scenario("{}".into()).unwrap(), "\"invalid request\"");
    }

    #[test]
    fn both_backends_solve_the_characterized_xor_constraint() {
        for backend in ["z3", "bitwuzla"] {
            let request = json!({"backend":backend,"op":"model","arch":1,"width":16,"expr":["eq",["bvxor",["var",0],["bv","4660",16]],["bv","57005",16]],"limit":3,"timeout":0,"memory":0,"values":["0","0","0"]});
            let result: Value =
                serde_json::from_str(&scenario(request.to_string()).unwrap()).unwrap();
            assert_eq!(result[1], 1);
            assert_eq!(result[0][0][0][1], "52377");
            assert_eq!(result[0][0][0][3], "input0:16 = 0xcc99");
        }
    }
}
