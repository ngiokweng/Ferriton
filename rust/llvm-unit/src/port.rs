//! Exact LLVM characterization transport; conversion runs in the production core.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, ExpressionHandle, LogicalOp, NodeHandle, NodeType, VariableHandle,
    print_node, search,
};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

fn integer(value: &Value) -> Result<u32, String> {
    value
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| "invalid expression".into())
}
fn decimal(text: &str) -> Result<BigUint, String> {
    if let Some(negative) = text.strip_prefix('-') {
        let modulus = BigUint::from(1u8) << 512;
        let value = BigUint::parse_bytes(negative.as_bytes(), 10).ok_or("invalid expression")?;
        return Ok((&modulus - value % &modulus) % modulus);
    }
    BigUint::parse_bytes(text.as_bytes(), 10).ok_or_else(|| "invalid expression".into())
}
struct Session {
    ctx: ArmContext,
    variables: BTreeMap<u32, (VariableHandle, NodeHandle)>,
    shared: HashMap<String, NodeHandle>,
    retained: Vec<ExpressionHandle>,
    values: [String; 8],
}
impl Session {
    fn build(&mut self, spec: &Value) -> Result<NodeHandle, String> {
        let list = spec.as_array().ok_or("invalid expression")?;
        let name = list
            .first()
            .and_then(Value::as_str)
            .ok_or("invalid expression")?;
        let args = &list[1..];
        let get = |i: usize| args.get(i).ok_or_else(|| "invalid expression".to_string());
        let ast = self.ctx.ast_context();
        match name {
            "var" => {
                let index = get(0)?
                    .as_u64()
                    .filter(|v| *v < 8)
                    .ok_or("invalid variable")? as u32;
                if let Some((_, node)) = self.variables.get(&index) {
                    return Ok(node.clone());
                }
                let width = integer(get(1)?)?;
                let variable = self.ctx.new_symbolic_variable(
                    width,
                    get(2)?.as_str().ok_or("invalid expression")?.into(),
                )?;
                let node = AstContext::variable(&ast, variable.clone())?;
                let mask = (BigUint::from(1u8) << width) - BigUint::from(1u8);
                let value = decimal(
                    self.values
                        .get(index as usize)
                        .ok_or("invalid expression")?,
                )? & mask;
                self.ctx.set_concrete_variable_value(&variable, value)?;
                self.variables.insert(index, (variable, node.clone()));
                return Ok(node);
            }
            "bv" => {
                return AstContext::bitvector(
                    &ast,
                    decimal(get(0)?.as_str().ok_or("invalid expression")?)?,
                    integer(get(1)?)?,
                );
            }
            "array" => return Ok(AstContext::array(&ast, integer(get(0)?)?)),
            "integer" => return Err("'AstContext' object has no attribute 'integer'".into()),
            "string" => {
                return Ok(AstContext::string(
                    &ast,
                    get(0)?.as_str().ok_or("invalid expression")?.into(),
                ));
            }
            "shared" => {
                let key = get(0)?.as_str().ok_or("invalid expression")?.to_string();
                if let Some(node) = self.shared.get(&key) {
                    return Ok(node.clone());
                }
                let node = self.build(get(1)?)?;
                self.shared.insert(key, node.clone());
                return Ok(node);
            }
            "ref" => {
                let child = self.build(get(0)?)?;
                let expression = self
                    .ctx
                    .new_expression(Some(&child), "llvm reference".into())?;
                self.retained.push(expression.clone());
                return AstContext::reference(&ast, expression);
            }
            "zx" | "sx" => {
                let child = self.build(get(1)?)?;
                return if name == "zx" {
                    AstContext::zx(&ast, integer(get(0)?)?, &child)
                } else {
                    AstContext::sx(&ast, integer(get(0)?)?, &child)
                };
            }
            "extract" => {
                let child = self.build(get(2)?)?;
                return AstContext::extract(&ast, integer(get(0)?)?, integer(get(1)?)?, &child);
            }
            "bvrol" | "bvror" => {
                self.build(get(0)?)?;
                return Err(format!("{name}(): expected a AstNode as second argument"));
            }
            "let" => {
                let bound = self.build(get(1)?)?;
                let body = self.build(get(2)?)?;
                return AstContext::let_(
                    &ast,
                    get(0)?.as_str().ok_or("invalid expression")?.into(),
                    &bound,
                    &body,
                );
            }
            _ => {}
        }
        let children = args
            .iter()
            .map(|v| self.build(v))
            .collect::<Result<Vec<_>, _>>()?;
        let child = |i: usize| children.get(i).ok_or("invalid expression");
        match name {
            "bvneg" => AstContext::unary(&ast, UnaryOp::Neg, child(0)?),
            "bvnot" => AstContext::unary(&ast, UnaryOp::Not, child(0)?),
            "bvrol_node" => AstContext::bvrol_node(&ast, child(0)?, child(1)?),
            "bvror_node" => AstContext::bvror_node(&ast, child(0)?, child(1)?),
            "bswap" => AstContext::bswap(&ast, child(0)?),
            "ite" => AstContext::ite(&ast, child(0)?, child(1)?, child(2)?),
            "lnot" => AstContext::lnot(&ast, child(0)?),
            "iff" => AstContext::iff(&ast, child(0)?, child(1)?),
            "assert" => AstContext::assert_(&ast, child(0)?),
            "declare" => AstContext::declare(&ast, child(0)?),
            "select" => AstContext::select_node(&ast, child(0)?, child(1)?),
            "store" => AstContext::store_node(&ast, child(0)?, child(1)?, child(2)?),
            "land" => AstContext::logical_many(&ast, LogicalOp::And, &children),
            "lor" => AstContext::logical_many(&ast, LogicalOp::Or, &children),
            "lxor" => AstContext::logical_many(&ast, LogicalOp::Xor, &children),
            "concat" => AstContext::concat_many(&ast, &children),
            "forall" => {
                let (body, binders) = children.split_last().ok_or("list index out of range")?;
                AstContext::forall(&ast, binders, body)
            }
            _ => {
                let comparison = match name {
                    "equal" => Some(ComparisonOp::Equal),
                    "distinct" => Some(ComparisonOp::Distinct),
                    "bvsge" => Some(ComparisonOp::Sge),
                    "bvsgt" => Some(ComparisonOp::Sgt),
                    "bvsle" => Some(ComparisonOp::Sle),
                    "bvslt" => Some(ComparisonOp::Slt),
                    "bvuge" => Some(ComparisonOp::Uge),
                    "bvugt" => Some(ComparisonOp::Ugt),
                    "bvule" => Some(ComparisonOp::Ule),
                    "bvult" => Some(ComparisonOp::Ult),
                    _ => None,
                };
                if let Some(op) = comparison {
                    return AstContext::comparison(&ast, op, child(0)?, child(1)?);
                }
                let op = match name {
                    "bvadd" => BinaryOp::Add,
                    "bvand" => BinaryOp::And,
                    "bvmul" => BinaryOp::Mul,
                    "bvnand" => BinaryOp::Nand,
                    "bvnor" => BinaryOp::Nor,
                    "bvor" => BinaryOp::Or,
                    "bvsdiv" => BinaryOp::Sdiv,
                    "bvsmod" => BinaryOp::Smod,
                    "bvsrem" => BinaryOp::Srem,
                    "bvsub" => BinaryOp::Sub,
                    "bvudiv" => BinaryOp::Udiv,
                    "bvurem" => BinaryOp::Urem,
                    "bvxnor" => BinaryOp::Xnor,
                    "bvxor" => BinaryOp::Xor,
                    "bvshl" => BinaryOp::Shl,
                    "bvlshr" => BinaryOp::Lshr,
                    "bvashr" => BinaryOp::Ashr,
                    _ => return Err("invalid expression".into()),
                };
                AstContext::binary(&ast, op, child(0)?, child(1)?)
            }
        }
    }
}

#[derive(Serialize)]
struct Snapshot {
    text: String,
    value: String,
    hash: String,
    level: u32,
    width: u32,
    #[serde(rename = "type")]
    kind: u32,
    symbolized: bool,
    logical: bool,
    variable_ids: Vec<usize>,
}
fn snapshot(node: &NodeHandle) -> Result<Snapshot, String> {
    Ok(Snapshot {
        text: print_node(node)?,
        value: node.evaluate().to_string(),
        hash: node.get_hash().to_string(),
        level: node.level(),
        width: node.bitvector_size(),
        kind: node.node_type() as u32,
        symbolized: node.is_symbolized(),
        logical: node.is_logical(),
        variable_ids: search(node, Some(NodeType::Variable))?
            .iter()
            .filter_map(NodeHandle::symbolic_variable)
            .map(|v| v.borrow().get_id())
            .collect(),
    })
}
#[derive(Serialize)]
struct Observation {
    input_before: Snapshot,
    input_after: Snapshot,
    ir: Option<String>,
    output: Option<Snapshot>,
    values_after: Vec<String>,
    live_ids: Vec<usize>,
    next_id: usize,
    updated_values: Vec<(String, Option<String>)>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    arch: u8,
    expr: Value,
    op: String,
    optimize: bool,
    fname: String,
    representation: u8,
    values: [String; 8],
    updates: Vec<u8>,
}

fn run(arg: &Request) -> Result<String, String> {
    let mut ctx = ArmContext::new();
    match arg.arch {
        1 => ctx.set_architecture(Architecture::Aarch64),
        2 | 3 => ctx.set_architecture(Architecture::Arm32),
        _ => {}
    }
    if arg.arch == 3 {
        ctx.set_thumb(true);
    }
    ctx.set_ast_representation_mode(u32::from(arg.representation))?;
    let mut session = Session {
        ctx,
        variables: BTreeMap::new(),
        shared: HashMap::new(),
        retained: Vec::new(),
        values: arg.values.clone(),
    };
    let node = session.build(&arg.expr)?;
    let input_before = snapshot(&node)?;
    let name = &arg.fname;
    let optimized = arg.optimize;
    let mut output = None;
    let mut ir = None;
    match arg.op.as_str() {
        "lift" => ir = Some(session.ctx.lift_to_llvm(Some(&node), name, optimized)?),
        "expression" => {
            let expression = session.ctx.new_expression(Some(&node), String::new())?;
            ir = Some(
                session
                    .ctx
                    .lift_expression_to_llvm(&expression, name, optimized)?,
            );
        }
        "simplify" => output = session.ctx.simplify_ast_via_llvm(Some(&node))?,
        "dispatch" => {
            output = session
                .ctx
                .simplify_with_backends(Some(&node), true, true)?;
        }
        "lifecycle" => {
            session.ctx.reset();
            ir = Some(session.ctx.lift_to_llvm(Some(&node), name, optimized)?);
        }
        _ => return Err("invalid request".into()),
    }
    let mut result = Observation {
        input_before,
        input_after: snapshot(&node)?,
        ir,
        output: output.as_ref().map(snapshot).transpose()?,
        values_after: session
            .variables
            .values()
            .map(|(v, _)| {
                session
                    .ctx
                    .concrete_variable_value(v)
                    .map(|v| v.to_string())
            })
            .collect::<Result<_, _>>()?,
        live_ids: session.ctx.symbolic_variables()?.into_keys().collect(),
        next_id: session
            .ctx
            .new_symbolic_variable(8, String::new())?
            .borrow()
            .get_id(),
        updated_values: Vec::new(),
    };
    for value in &arg.updates {
        for (index, (variable, _)) in &session.variables {
            let mask = (BigUint::from(1u8) << variable.borrow().get_size()) - BigUint::from(1u8);
            let value = (BigUint::from(*value) + BigUint::from(*index)) & mask;
            session.ctx.set_concrete_variable_value(variable, value)?;
        }
        result.updated_values.push((
            node.evaluate().to_string(),
            output.as_ref().map(|v| v.evaluate().to_string()),
        ));
    }
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

/// Return exact LLVM module observations for `request`, or the native invalid-input sentinel.
pub fn scenario(request: String) -> Result<String, String> {
    let arg: Request = match serde_json::from_str(&request) {
        Ok(v) => v,
        Err(_) => return Ok("\"invalid request\"".into()),
    };
    let valid = arg.arch <= 3
        && arg.representation <= 2
        && ["lift", "expression", "simplify", "dispatch", "lifecycle"].contains(&arg.op.as_str())
        && arg.updates.len() <= 8
        && arg
            .values
            .iter()
            .all(|s| !s.is_empty() && s.len() <= 155 && s.bytes().all(|b| b.is_ascii_digit()));
    if !valid {
        return Ok("\"invalid request\"".into());
    }
    Ok(match run(&arg) {
        Ok(value) => value,
        Err(error) => json!({"error":error}).to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_rejects_malformed_input() {
        for text in ["", "null", "[]", "{\"arch\":1}"] {
            assert_eq!(scenario(text.into()).unwrap(), "\"invalid request\"");
        }
    }

    #[test]
    fn llvm_simplification_keeps_nullable_native_results() -> Result<(), String> {
        let mut request = json!({"arch":1,"expr":["ite",["bvugt",["var",0,8,"left"],["var",1,8,"right"]],["var",0,8,"left"],["var",1,8,"right"]],"op":"simplify","optimize":true,"fname":"nullable","representation":0,"values":["0","0","0","0","0","0","0","0"],"updates":[]});
        let nullable: Value =
            serde_json::from_str(&scenario(request.to_string())?).map_err(|e| e.to_string())?;
        assert!(nullable["output"].is_null() && nullable["input_before"].is_object());
        request["expr"] = json!(["bvadd", ["var", 0, 8, "left"], ["bv", "0", 8]]);
        let identity: Value =
            serde_json::from_str(&scenario(request.to_string())?).map_err(|e| e.to_string())?;
        assert_eq!(identity["output"]["variable_ids"], json!([0]));
        Ok(())
    }
}
