//! Verification transport for complete native-equivalent symbolic program exports.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::{
    AstContext, ComparisonOp, ExpressionHandle, Instruction, LogicalOp, NodeHandle,
};
use ferriton_modes_core::Mode;
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use ferriton_symbolic_variable_core::VariableKind;
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::OnceLock};

const INVALID: &str = "\"invalid request\"";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    case: usize,
    representation: u32,
    comments: bool,
    assertions: bool,
}

#[derive(Serialize)]
struct ExportRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    mode: u32,
}

#[derive(Serialize)]
struct Output {
    exports: Vec<ExportRow>,
}

fn fixtures() -> Result<&'static Vec<Value>, String> {
    static DATA: OnceLock<Result<Vec<Value>, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../symbolic-export-fixtures/programs.json"))
            .map_err(|error| error.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn text(value: &Value) -> Result<&str, String> {
    value
        .as_str()
        .ok_or_else(|| "invalid fixture string".into())
}

fn number(value: &Value) -> Result<u32, String> {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| "invalid fixture number".into())
}

fn binary(op: &str) -> Option<BinaryOp> {
    Some(match op {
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
        _ => return None,
    })
}

fn comparison(op: &str) -> Option<ComparisonOp> {
    Some(match op {
        "equal" => ComparisonOp::Equal,
        "distinct" => ComparisonOp::Distinct,
        "bvsge" => ComparisonOp::Sge,
        "bvsgt" => ComparisonOp::Sgt,
        "bvsle" => ComparisonOp::Sle,
        "bvslt" => ComparisonOp::Slt,
        "bvuge" => ComparisonOp::Uge,
        "bvugt" => ComparisonOp::Ugt,
        "bvule" => ComparisonOp::Ule,
        "bvult" => ComparisonOp::Ult,
        _ => return None,
    })
}

/// Build one immutable native graph/program fixture for sibling verification transports.
/// Return its independent ARM context and retained target expression, or a fixture/native error.
pub fn build_fixture(fixture: &Value) -> Result<(ArmContext, ExpressionHandle), String> {
    let mut ctx = ArmContext::new();
    let arm32 = fixture["arch"] == "arm32";
    ctx.set_architecture(if arm32 {
        Architecture::Arm32
    } else {
        Architecture::Aarch64
    });
    let ast = ctx.ast_context();
    let mut nodes = HashMap::<String, NodeHandle>::new();
    let mut expressions = HashMap::<String, ExpressionHandle>::new();
    if let Some(code) = fixture["code"].as_array() {
        ctx.set_thumb(fixture["thumb"].as_bool().unwrap_or(false));
        match fixture["mode"].as_u64() {
            Some(1) => ctx.set_mode(Mode::AstOptimizations, true),
            Some(2) => ctx.set_mode(Mode::ConstantFolding, true),
            _ => (),
        }
        for name in if arm32 { ["r0", "r1"] } else { ["x0", "x1"] } {
            let register = ctx.register(name)?;
            ctx.write_register(&register, &37u32.into(), false)?;
            ctx.symbolize_register(&register, format!("{name}_input"))?;
        }
        for word in code {
            let word = text(word)?;
            let bytes = (0..word.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&word[i..i + 2], 16).map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            let mut inst = Instruction::default();
            inst.set_opcode(&bytes)?;
            inst.set_address(0x4000 + expressions.len() as u64 * 4);
            let inst = Rc::new(RefCell::new(inst));
            ctx.processing(&inst)?;
            let inst = inst.borrow();
            expressions.extend(
                inst.expressions()
                    .iter()
                    .map(|e| (e.id().to_string(), e.clone())),
            );
        }
        let register = ctx.register(text(&fixture["register"])?)?;
        let expression = ctx
            .symbolic_register(&register)?
            .ok_or("missing program result")?;
        return Ok((ctx, expression));
    }
    for row in fixture["ops"]
        .as_array()
        .ok_or("invalid fixture operations")?
    {
        let row = row.as_array().ok_or("invalid fixture operation")?;
        let op = text(&row[0])?;
        let name = text(&row[1])?;
        let args = &row[2..];
        let node = |i: usize| -> Result<&NodeHandle, String> {
            nodes
                .get(text(&args[i])?)
                .ok_or_else(|| "missing fixture node".into())
        };
        let get_expr = |name: &str| {
            expressions
                .get(name)
                .cloned()
                .ok_or_else(|| "missing fixture expression".to_owned())
        };
        let value = match op {
            "expr" => {
                expressions.insert(
                    name.into(),
                    ctx.new_expression(Some(node(0)?), native_string(text(&args[1])?).into())?,
                );
                continue;
            }
            "replace" => {
                get_expr(name)?.set_root(node(0)?)?;
                continue;
            }
            "var" => {
                let var = ctx.symbolic_registry_mut()?.new_variable(
                    VariableKind::Undefined,
                    0,
                    number(&args[0])?,
                    native_string(text(&args[1])?).into(),
                )?;
                AstContext::variable(&ast, var)?
            }
            "bv" => AstContext::bitvector(
                &ast,
                text(&args[0])?
                    .parse::<BigUint>()
                    .map_err(|e| e.to_string())?,
                number(&args[1])?,
            )?,
            "ref" => AstContext::reference(&ast, get_expr(text(&args[0])?)?)?,
            "bvneg" | "bvnot" => AstContext::unary(
                &ast,
                if op == "bvneg" {
                    UnaryOp::Neg
                } else {
                    UnaryOp::Not
                },
                node(0)?,
            )?,
            "bswap" => AstContext::bswap(&ast, node(0)?)?,
            "array" => AstContext::array(&ast, number(&args[0])?),
            "select" => AstContext::select(&ast, node(0)?, number(&args[1])?.into())?,
            "store" => AstContext::store(&ast, node(0)?, number(&args[1])?.into(), node(2)?)?,
            "extract" => AstContext::extract(&ast, number(&args[0])?, number(&args[1])?, node(2)?)?,
            "sx" => AstContext::sx(&ast, number(&args[0])?, node(1)?)?,
            "zx" => AstContext::zx(&ast, number(&args[0])?, node(1)?)?,
            "bvrol" => AstContext::bvrol(&ast, node(1)?, number(&args[0])?)?,
            "bvror" => AstContext::bvror(&ast, node(1)?, number(&args[0])?)?,
            "concat" => AstContext::concat(&ast, node(0)?, node(1)?)?,
            "forall" => AstContext::forall(&ast, &[node(0)?.clone()], node(1)?)?,
            "ite" => AstContext::ite(&ast, node(0)?, node(1)?, node(2)?)?,
            "iff" => AstContext::iff(&ast, node(0)?, node(1)?)?,
            "lnot" => AstContext::lnot(&ast, node(0)?)?,
            "land" | "lor" | "lxor" => AstContext::logical_many(
                &ast,
                match op {
                    "land" => LogicalOp::And,
                    "lor" => LogicalOp::Or,
                    _ => LogicalOp::Xor,
                },
                &[node(0)?.clone(), node(1)?.clone()],
            )?,
            _ => {
                if let Some(operation) = binary(op) {
                    AstContext::binary(&ast, operation, node(0)?, node(1)?)?
                } else if let Some(operation) = comparison(op) {
                    AstContext::comparison(&ast, operation, node(0)?, node(1)?)?
                } else {
                    return Err(format!("unknown fixture operation: {op}"));
                }
            }
        };
        nodes.insert(name.into(), value);
    }
    let expression = expressions
        .get(text(&fixture["target"])?)
        .cloned()
        .ok_or("missing target")?;
    if fixture["unconfigured"] == true {
        ctx = ArmContext::new();
    }
    Ok((ctx, expression))
}

/// Replay a structured export request, returning exact native text, errors and mode changes.
pub fn scenario(request: String) -> Result<String, String> {
    observe(request, true)
}

/// Replay full pinned C++ exports, including SMT flags, null inputs and length-aware metadata.
pub fn full_scenario(request: String) -> Result<String, String> {
    observe(request, false)
}

fn native_string(value: &str) -> &str {
    value.split_once('\0').map_or(value, |(prefix, _)| prefix)
}

fn observe(request: String, legacy_binding: bool) -> Result<String, String> {
    let arg: Request = match serde_json::from_str(&request) {
        Ok(arg) => arg,
        Err(_) => return Ok(INVALID.into()),
    };
    let fixtures = fixtures()?;
    if arg.case >= fixtures.len() + if legacy_binding { 0 } else { 2 } || arg.representation >= 3 {
        return Ok(INVALID.into());
    }
    let (ctx, expression) = if arg.case < fixtures.len() {
        let (ctx, expression) = build_fixture(&fixtures[arg.case])?;
        if !legacy_binding && fixtures[arg.case]["name"] == "comments" {
            let ops = fixtures[arg.case]["ops"]
                .as_array()
                .ok_or("missing comment fixture")?;
            let last = ops.last().ok_or("missing comment metadata")?;
            expression.set_comment(text(&last[3])?.into());
            expression.set_disassembly("0x4000: mov x0, #42\0尾端".into());
        }
        (ctx, Some(expression))
    } else {
        let mut ctx = ArmContext::new();
        if arg.case == fixtures.len() {
            ctx.set_architecture(Architecture::Aarch64);
        }
        (ctx, None)
    };
    ctx.ast_context()
        .borrow_mut()
        .set_representation(arg.representation)?;
    let mut exports = Vec::new();
    for python in [true, false, true] {
        let result = if python {
            ctx.lift_to_python(expression.as_ref(), arg.comments)
        } else if legacy_binding {
            // Retain the first adapter's observed three-argument Python binding error.
            Err("TritonContext::liftToSMT(): Invalid number of arguments".into())
        } else {
            ctx.lift_to_smt(expression.as_ref(), arg.assertions, arg.comments)
        };
        let (text, error) = match result {
            Ok(text) => (Some(text), None),
            Err(error) => (None, Some(error)),
        };
        let row = ExportRow {
            text,
            error,
            mode: ctx.ast_context().borrow().representation(),
        };
        exports.push(row);
    }
    serde_json::to_string(&Output { exports }).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn transport_rejects_invalid_requests_and_keeps_error_mode() {
        assert_eq!(super::scenario("null".into()).unwrap(), super::INVALID);
        let value = super::scenario(
            r#"{"case":0,"representation":2,"comments":false,"assertions":true}"#.into(),
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&value).unwrap();
        assert_eq!(value["exports"][0]["mode"], 2);
        assert_eq!(value["exports"][1]["mode"], 2);
        assert!(
            value["exports"][1]["error"]
                .as_str()
                .unwrap()
                .contains("Invalid number of arguments")
        );
        assert_eq!(value["exports"][2]["mode"], 2);
    }
}
