//! Verification transport for identity-preserving native DOT export.
#![forbid(unsafe_code)]

use ferriton_arm_context_core::{Architecture, ArmContext};
use ferriton_ast_foundation_core::AstContext;
use ferriton_ast_foundation_core::{ExpressionHandle, extract_nodes};
use ferriton_numeric_core::BinaryOp;
use ferriton_symbolic_variable_core::VariableKind;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

#[path = "../../symbolic-export-unit/src/port.rs"]
#[expect(
    dead_code,
    reason = "Reuse the existing fixture builder; sibling entrypoints remain independent"
)]
mod export_fixture;

const INVALID: &str = "\"invalid request\"";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    case: usize,
    representation: u32,
    sequence: usize,
}

fn map_id(id: &str, identities: &HashMap<usize, String>) -> Result<String, String> {
    let id = id.parse::<usize>().map_err(|error| error.to_string())?;
    identities
        .get(&id)
        .cloned()
        .or_else(|| (id < 100000).then(|| format!("v{id}")))
        .ok_or_else(|| "DOT output contains an unobserved AST identity".into())
}

fn canonical(text: &str, identities: &HashMap<usize, String>) -> Result<Vec<String>, String> {
    let lines = text.split_inclusive('\n').collect::<Vec<_>>();
    let mut records = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if line.starts_with("legend [") {
            let mut block = String::from(line);
            index += 1;
            while index < lines.len() && lines[index] != "\"];\n" {
                block.push_str(lines[index]);
                index += 1;
            }
            if index < lines.len() {
                block.push_str(lines[index]);
            }
            records.push(block);
            index += 1;
            continue;
        }
        if let Some(id) = line
            .strip_prefix("subgraph cluster_")
            .and_then(|line| line.strip_suffix(" {\n"))
        {
            let mut block = format!("subgraph cluster_{} {{\n", map_id(id, identities)?);
            index += 1;
            while index < lines.len() && lines[index] != "}\n" {
                let line = lines[index];
                if let Some(id) = line
                    .strip_prefix("  ")
                    .and_then(|line| line.strip_suffix(";\n"))
                    && id.bytes().all(|c| c.is_ascii_digit())
                {
                    block.push_str(&format!("  {};\n", map_id(id, identities)?));
                } else {
                    block.push_str(line);
                }
                index += 1;
            }
            block.push_str("}\n");
            records.push(block);
        } else if let Some(rest) = line.strip_prefix("legend -> ") {
            if let Some((id, suffix)) = rest.split_once(' ') {
                records.push(format!("legend -> {} {suffix}", map_id(id, identities)?));
            } else {
                records.push(line.into());
            }
        } else if line.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            if let Some((id, suffix)) = line.split_once(" -> ") {
                let child = suffix.trim_end_matches('\n');
                records.push(format!(
                    "{} -> {}\n",
                    map_id(id, identities)?,
                    map_id(child, identities)?
                ));
            } else if let Some((id, suffix)) = line.split_once(' ') {
                let mut block = format!("{} {suffix}", map_id(id, identities)?);
                while !block.ends_with("];\n") && index + 1 < lines.len() {
                    index += 1;
                    block.push_str(lines[index]);
                }
                records.push(block);
            } else {
                records.push(line.into());
            }
        } else {
            records.push(line.into());
        }
        index += 1;
    }
    records.sort();
    Ok(records)
}

fn extra(case: usize) -> Result<(ArmContext, ExpressionHandle), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    let ast = ctx.ast_context();
    let variable = ctx.symbolic_registry_mut()?.new_variable(
        VariableKind::Undefined,
        0,
        8,
        "資料🙂".into(),
    )?;
    let x = AstContext::variable(&ast, variable)?;
    let one = AstContext::bitvector(&ast, 1u32.into(), 8)?;
    let predicate = AstContext::equal(&ast, &x, &one)?;
    if case == 8 || case == 9 {
        let first = ctx.new_expression(Some(&one), "shared-first".into())?;
        let second = ctx.new_expression(Some(&one), "shared-second".into())?;
        first.set_disassembly("FIRST".into());
        second.set_disassembly("SECOND".into());
        let first = AstContext::reference(&ast, first)?;
        let second = AstContext::reference(&ast, second)?;
        let root = if case == 8 {
            AstContext::binary(&ast, BinaryOp::Add, &first, &second)?
        } else {
            AstContext::binary(&ast, BinaryOp::Add, &second, &first)?
        };
        let expression = ctx.new_expression(Some(&root), "shared-root".into())?;
        return Ok((ctx, expression));
    }
    if case >= 10 {
        let (size, stride) = [(2, 8), (4, 8), (72, 1), (300, 1), (16, 8), (72, 1)][(case - 10) / 2];
        let values = [
            AstContext::bitvector(&ast, 0u32.into(), 1)?,
            AstContext::bitvector(&ast, 1u32.into(), 1)?,
        ];
        let mut expressions = Vec::new();
        for index in 0..((size - 1) * stride + 1) {
            let value = &values[if case >= 20 { index % 2 } else { 0 }];
            let owner = ctx.new_expression(Some(value), String::new())?;
            owner.set_disassembly(format!("SOURCE{index}"));
            expressions.push(owner);
        }
        let mut ids: Vec<_> = (0..expressions.len()).step_by(stride).collect();
        if case % 2 == 1 {
            ids.reverse();
        }
        let references: Vec<_> = ids
            .into_iter()
            .map(|index| AstContext::reference(&ast, expressions[index].clone()))
            .collect::<Result<_, _>>()?;
        let root = AstContext::concat_many(&ast, &references)?;
        let target = ctx.new_expression(Some(&root), "bucket-collision".into())?;
        return Ok((ctx, target));
    }
    let root = match case {
        0 => x.clone(),
        1 => AstContext::integer(&ast, 1u32.into()),
        2 => AstContext::string(&ast, "alias\"\\raw\nnext".into()),
        3 => AstContext::assert_(&ast, &predicate)?,
        4 => AstContext::declare(&ast, &x)?,
        5 => AstContext::compound(
            &ast,
            &[
                AstContext::declare(&ast, &x)?,
                AstContext::assert_(&ast, &predicate)?,
            ],
        )?,
        6 => AstContext::let_(&ast, "binding".into(), &one, &x)?,
        _ => AstContext::binary(&ast, BinaryOp::Add, &x, &one)?,
    };
    let expression = ctx.new_expression(Some(&root), "extra".into())?;
    expression.set_comment("comment\0尾".into());
    expression.set_disassembly("0x4000: custom \"資料\"\nnext\0tail".into());
    Ok((ctx, expression))
}

/// Replay repeated public DOT exports with separately observed allocation correspondence.
/// Return all labels, edges, clusters and legend text, ignoring process-local address order.
pub fn scenario(request: String) -> Result<String, String> {
    let arg: Request = match serde_json::from_str(&request) {
        Ok(arg) => arg,
        Err(_) => return Ok(INVALID.into()),
    };
    let fixtures: Vec<Value> =
        serde_json::from_str(include_str!("../../symbolic-export-fixtures/programs.json"))
            .map_err(|error| error.to_string())?;
    if arg.case >= fixtures.len() + 24 || arg.representation >= 3 || arg.sequence >= 3 {
        return Ok(INVALID.into());
    }
    let (ctx, expression) = if arg.case < fixtures.len() {
        let (ctx, expression) = export_fixture::build_fixture(&fixtures[arg.case])?;
        (ctx, Some(expression))
    } else if arg.case >= fixtures.len() + 2 {
        let (ctx, expression) = extra(arg.case - fixtures.len() - 2)?;
        (ctx, Some(expression))
    } else {
        let mut ctx = ArmContext::new();
        if arg.case == fixtures.len() {
            ctx.set_architecture(Architecture::Aarch64);
        }
        (ctx, None)
    };
    let root = expression
        .as_ref()
        .map(ExpressionHandle::root)
        .transpose()?;
    let identities: HashMap<_, _> = if let Some(root) = &root {
        extract_nodes(root, true, false)?
            .into_iter()
            .enumerate()
            .map(|(index, node)| (node.identity(), format!("n{index}")))
            .collect()
    } else {
        HashMap::new()
    };
    ctx.ast_context()
        .borrow_mut()
        .set_representation(arg.representation)?;
    let entries: &[&str] = match arg.sequence {
        0 => &["ast", "expression", "ast", "expression"],
        1 => &["expression", "ast", "expression"],
        _ => &["null-ast", "null-expression", "ast"],
    };
    let mut result = Vec::new();
    for entry in entries {
        let exported = match *entry {
            "null-ast" => ctx.lift_to_dot(None),
            "null-expression" => ctx.lift_expression_to_dot(None),
            "ast" => ctx.lift_to_dot(root.as_ref()),
            _ => ctx.lift_expression_to_dot(expression.as_ref()),
        };
        let mut row = match exported {
            Ok(text) => json!({"dot": canonical(&text, &identities)?}),
            Err(error) => json!({"error": error}),
        };
        row["mode"] = ctx.ast_context().borrow().representation().into();
        result.push(row);
    }
    serde_json::to_string(&result).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_keeps_native_null_guards_and_mode() {
        assert_eq!(scenario("null".into()).unwrap(), INVALID);
        let output = scenario(r#"{"case":0,"representation":2,"sequence":2}"#.into()).unwrap();
        let rows: Vec<Value> = serde_json::from_str(&output).unwrap();
        assert_eq!(
            rows[0]["error"],
            "triton::ast::nodesExtraction(): Node cannot be null."
        );
        assert_eq!(
            rows[1]["error"],
            "SymbolicEngine::sliceExpressions(): expr cannot be null."
        );
        assert_eq!(rows[2]["mode"], 2);
        assert!(rows[2]["dot"].as_array().is_some_and(|items| {
            items
                .iter()
                .any(|line| line.as_str().is_some_and(|s| s.contains("BVADD")))
        }));
    }
}
