//! Test-only orchestration of public typed APIs; no verification crate imports.
use ferriton_modes_core::{Mode, Modes};
use ferriton_numeric_core::{BinaryOp, BitVector, UnaryOp};
use ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind};
use num_bigint::BigUint;
use serde_json::{Value, json};

fn number(op: &Value, field: &str) -> u64 {
    op[field].as_u64().unwrap()
}

fn bv(op: &Value, field: &str, width: u32) -> Result<BitVector, String> {
    BitVector::new(
        BigUint::parse_bytes(op[field].as_str().unwrap().as_bytes(), 10).unwrap(),
        width,
    )
}

fn numeric(ops: &[Value]) -> Value {
    Value::Array(
        ops.iter()
            .map(|op| {
                let width = u32::try_from(number(op, "width")).unwrap();
                let right_width = op
                    .get("right_width")
                    .map_or(width, |v| u32::try_from(v.as_u64().unwrap()).unwrap());
                let result = bv(op, "a", width).and_then(|a| {
                    let name = op["op"].as_str().unwrap();
                    let unary = match name {
                        "bv" => Some(UnaryOp::Identity),
                        "bvneg" => Some(UnaryOp::Neg),
                        "bvnot" => Some(UnaryOp::Not),
                        _ => None,
                    };
                    if let Some(unary) = unary {
                        return Ok(a.unary(unary));
                    }
                    let binary = match name {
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
                        _ => panic!("unexpected fixture operation {name}"),
                    };
                    a.binary(binary, &bv(op, "b", right_width)?)
                });
                match result {
                    Ok(v) => json!({"value": v.value().to_string(), "width": v.width()}),
                    Err(e) => json!({"error": e}),
                }
            })
            .collect(),
    )
}

fn mode_snapshot(value: &Modes) -> [bool; 12] {
    Mode::ALL.map(|m| value.is_mode_enabled(m))
}

fn modes(ops: &[Value]) -> Value {
    let (mut value, mut saved) = (Modes::new(), Modes::new());
    let mut rows = Vec::new();
    for op in ops {
        let name = op["op"].as_str().unwrap();
        match name {
            "set" => value.set_mode(
                Mode::ALL[usize::try_from(number(op, "mode")).unwrap()],
                op["flag"].as_bool().unwrap(),
            ),
            "save" => saved = value.clone(),
            "restore" => value.clone_from(&saved),
            "reset" => value = Modes::new(),
            "clear" => value.clear_modes(),
            "snapshot" | "self_assign" | "query" => {}
            _ => panic!("unexpected fixture operation {name}"),
        }
        let mut row = json!({"state": mode_snapshot(&value), "saved": mode_snapshot(&saved)});
        if name == "query" {
            row["enabled"] = json!(
                value.is_mode_enabled(Mode::ALL[usize::try_from(number(op, "mode")).unwrap()])
            );
        }
        rows.push(row);
    }
    Value::Array(rows)
}

fn variable_snapshot(v: &SymbolicVariable) -> Value {
    json!({"kind": v.get_type() as u32, "origin": v.get_origin(), "id": v.get_id(),
        "size": v.get_size(), "name": v.get_name(), "alias": v.get_alias(), "comment": v.get_comment(),
        "text": v.to_string(), "pointer_text": v.to_string()})
}

fn variable(ops: &[Value]) -> Value {
    let seed =
        |id| SymbolicVariable::new(VariableKind::Undefined, 0, id, 1, String::new()).unwrap();
    let (mut value, mut saved) = (seed(0), seed(1));
    let mut rows = Vec::new();
    for op in ops {
        let name = op["op"].as_str().unwrap();
        let mut error = None;
        match name {
            "new" => {
                let kind = match number(op, "kind") {
                    0 => VariableKind::Memory,
                    1 => VariableKind::Register,
                    2 => VariableKind::Undefined,
                    _ => panic!("unexpected fixture kind"),
                };
                match SymbolicVariable::new(
                    kind,
                    number(op, "origin"),
                    usize::try_from(number(op, "id")).unwrap(),
                    u32::try_from(number(op, "size")).unwrap(),
                    op["alias"].as_str().unwrap().into(),
                ) {
                    Ok(new) => value = new,
                    Err(e) => error = Some(e),
                }
            }
            "alias" => value.set_alias(op["value"].as_str().unwrap().into()),
            "comment" => value.set_comment(op["value"].as_str().unwrap().into()),
            "save" => saved.clone_from(&value),
            "restore" => value.clone_from(&saved),
            "reset" => value = seed(0),
            "snapshot" | "self_assign" => {}
            _ => panic!("unexpected fixture operation {name}"),
        }
        let mut row = json!({"state": variable_snapshot(&value), "saved": variable_snapshot(&saved),
            "current_lt_saved": value.is_less_than(&saved), "saved_lt_current": saved.is_less_than(&value)});
        if let Some(error) = error {
            row["error"] = json!(error);
        }
        rows.push(row);
    }
    Value::Array(rows)
}

/// Accept only already validated, projected fixtures from the retained corpus.
pub fn replay(request: &Value) -> Value {
    let ops = request["ops"].as_array().unwrap();
    match request["unit"].as_str().unwrap() {
        "numeric" => numeric(ops),
        "modes" => modes(ops),
        "symbolic-variable" => variable(ops),
        unit => panic!("unexpected fixture unit {unit}"),
    }
}
