//! Exact Synthesis transport; synthesis itself runs in the binding-free production core.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext, SolverKind};
use ferriton_ast_foundation_core::{
    AstContext, ExpressionHandle, NodeHandle, NodeType, VariableHandle, print_node, search,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use num_bigint::BigUint;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

fn integer(value: &Value) -> Result<u32, String> {
    value
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| "invalid expression".into())
}
fn decimal(value: &Value) -> Result<BigUint, String> {
    let text = value.as_str().ok_or("invalid expression")?;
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
    values: Vec<Value>,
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
                let index = integer(get(0)?)?;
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
            "bv" => return AstContext::bitvector(&ast, decimal(get(0)?)?, integer(get(1)?)?),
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
                    .new_expression(Some(&child), "synthesis reference".into())?;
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
            _ => {}
        }
        let children = args
            .iter()
            .map(|v| self.build(v))
            .collect::<Result<Vec<_>, _>>()?;
        let child = |i: usize| {
            children
                .get(i)
                .ok_or_else(|| "invalid expression".to_string())
        };
        match name {
            "bvneg" | "bvnot" => AstContext::unary(
                &ast,
                if name == "bvneg" {
                    UnaryOp::Neg
                } else {
                    UnaryOp::Not
                },
                child(0)?,
            ),
            "bswap" => AstContext::bswap(&ast, child(0)?),
            "bvrol" => AstContext::bvrol_node(&ast, child(0)?, child(1)?),
            "bvror" => AstContext::bvror_node(&ast, child(0)?, child(1)?),
            "concat" => AstContext::concat_many(&ast, &children),
            _ => {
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
    output: Option<Snapshot>,
    values_after: Vec<String>,
    live_ids: Vec<usize>,
    next_id: usize,
    updated_values: Vec<(String, Option<String>)>,
}
fn run(arg: &Value) -> Result<String, String> {
    let mut ctx = ArmContext::new();
    match integer(&arg["arch"])? {
        1 => ctx.set_architecture(Architecture::Aarch64),
        2 | 3 => ctx.set_architecture(Architecture::Arm32),
        _ => {}
    }
    if arg["arch"] == 3 {
        ctx.set_thumb(true);
    }
    ctx.set_ast_representation_mode(integer(&arg["representation"])?)?;
    ctx.set_mode(
        Mode::AstOptimizations,
        arg["optimize"].as_bool().ok_or("invalid expression")?,
    );
    if arg["solver"] == "bitwuzla" && arg["arch"] != 0 {
        ctx.set_solver(SolverKind::Bitwuzla)?;
    }
    let mut session = Session {
        ctx,
        variables: BTreeMap::new(),
        shared: HashMap::new(),
        retained: Vec::new(),
        values: arg["values"]
            .as_array()
            .ok_or("invalid expression")?
            .clone(),
    };
    let node = session.build(&arg["expr"])?;
    let input_before = snapshot(&node)?;
    let flags = &arg["flags"];
    let output = session
        .ctx
        .synthesize(
            &node,
            flags[0].as_bool().ok_or("invalid expression")?,
            flags[1].as_bool().ok_or("invalid expression")?,
            flags[2].as_bool().ok_or("invalid expression")?,
        )?
        .output();
    let mut observation = Observation {
        input_before,
        input_after: snapshot(&node)?,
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
    for value in arg["updates"].as_array().ok_or("invalid expression")? {
        for (index, (variable, _)) in &session.variables {
            let mask = (BigUint::from(1u8) << variable.borrow().get_size()) - BigUint::from(1u8);
            let value = (BigUint::from(integer(value)?) + BigUint::from(*index)) & mask;
            session.ctx.set_concrete_variable_value(variable, value)?;
        }
        observation.updated_values.push((
            node.evaluate().to_string(),
            output.as_ref().map(|v| v.evaluate().to_string()),
        ));
    }
    serde_json::to_string(&observation).map_err(|e| e.to_string())
}

/// Return exact module observations for `request`, or the original invalid-transport sentinel.
pub fn scenario(request: String) -> Result<String, String> {
    let arg: Value = match serde_json::from_str(&request) {
        Ok(v) => v,
        Err(_) => return Ok("\"invalid request\"".into()),
    };
    let keys = [
        "arch",
        "expr",
        "flags",
        "representation",
        "values",
        "updates",
        "optimize",
        "solver",
    ];
    let valid = arg
        .as_object()
        .is_some_and(|v| v.len() == keys.len() && keys.iter().all(|k| v.contains_key(*k)))
        && arg["arch"].as_u64().is_some_and(|v| v <= 3)
        && arg["representation"].as_u64().is_some_and(|v| v <= 2)
        && arg["flags"]
            .as_array()
            .is_some_and(|v| v.len() == 3 && v.iter().all(Value::is_boolean))
        && arg["optimize"].is_boolean()
        && arg["solver"]
            .as_str()
            .is_some_and(|v| ["default", "bitwuzla"].contains(&v))
        && arg["values"].as_array().is_some_and(|v| {
            v.len() == 8
                && v.iter().all(|v| {
                    v.as_str().is_some_and(|s| {
                        !s.is_empty() && s.len() <= 155 && s.bytes().all(|b| b.is_ascii_digit())
                    })
                })
        })
        && arg["updates"].as_array().is_some_and(|v| {
            v.len() <= 8 && v.iter().all(|v| v.as_u64().is_some_and(|n| n <= 255))
        });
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
    fn invalid_transport_preserves_the_original_sentinel() {
        assert_eq!(scenario("null".into()).unwrap(), "\"invalid request\"");
        assert_eq!(scenario("{}".into()).unwrap(), "\"invalid request\"");
    }

    #[test]
    fn synthesis_preserves_input_values_and_reevaluates_the_shared_variable() {
        let request = json!({"arch":1,"expr":["bvneg",["bvadd",["var",0,8,"x"],["bv","0",8]]],"flags":[false,false,false],"representation":0,"values":["18","0","0","0","0","0","0","0"],"updates":[0,1,255],"optimize":false,"solver":"default"});
        let observed: Value =
            serde_json::from_str(&scenario(request.to_string()).unwrap()).unwrap();
        assert_eq!(observed["input_before"], observed["input_after"]);
        assert_eq!(observed["output"]["type"], 31);
        assert_eq!(observed["values_after"], json!(["18"]));
        assert_eq!(observed["next_id"], 1);
        assert_eq!(
            observed["updated_values"],
            json!([["0", "0"], ["255", "255"], ["1", "1"]])
        );
    }
}
