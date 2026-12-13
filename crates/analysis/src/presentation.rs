//! Compact, deterministic output explanations; detailed evidence remains expandable.
use serde_json::{Value, json};
use std::collections::HashMap;
/// Render selected dependencies as computation steps with original execution locations.
pub fn explain(nodes: &[Value], graph: &Value) -> Value {
    explain_nodes(nodes, graph)
}

pub(crate) fn explain_nodes<'a>(
    nodes: impl IntoIterator<Item = &'a Value>,
    graph: &Value,
) -> Value {
    let selected = graph["nodeIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<std::collections::HashSet<_>>();
    let mut names = HashMap::<String, String>::new();
    let mut steps = Vec::new();
    let mut sources = Vec::new();
    for node in nodes {
        let Some(id) = node["id"].as_str() else {
            continue;
        };
        if !selected.contains(id) {
            continue;
        }
        let inputs = node["inputs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|id| names.get(id).cloned().unwrap_or_else(|| id.into()))
            .collect::<Vec<_>>();
        let expression = match node["kind"].as_str().unwrap_or("") {
            "constant" => node["value"].as_str().unwrap_or("?").into(),
            "entryRegister" | "entryMemory" | "unknownSource" => {
                sources.push(node.clone());
                let boundary = &node["provenance"]["boundary"];
                if node["provenance"]["kind"] == "OpaqueCall" {
                    format!(
                        "{} {} (event {})",
                        boundary["category"].as_str().unwrap_or("External"),
                        boundary["name"].as_str().unwrap_or("call"),
                        boundary["occurrenceId"].as_str().unwrap_or("?")
                    )
                } else {
                    node["sourceId"]
                        .as_str()
                        .or(node["register"].as_str())
                        .unwrap_or(id)
                        .into()
                }
            }
            "memoryFrontier" => format!(
                "missing byte at {}",
                node["address"].as_str().unwrap_or("?")
            ),
            "operation" => format!(
                "{}({})",
                node["op"].as_str().unwrap_or("?"),
                inputs.join(", ")
            ),
            _ => inputs.first().cloned().unwrap_or_else(|| id.into()),
        };
        // Refer to shared intermediates by name so DAG fan-out cannot expand exponentially.
        if node["kind"] == "producer" || expression.len() > 160 {
            let name = format!("step{}", steps.len() + 1);
            steps.push(json!({"name":name,"expression":expression,"nodeId":id,"executionId":node["executionId"],"sourceLine":node["sourceLine"]}));
            names.insert(id.into(), name);
        } else {
            names.insert(id.into(), expression);
        }
    }
    let expression = graph["root"]
        .as_str()
        .and_then(|id| names.get(id))
        .map(|name| {
            steps.iter().find(|step| step["name"] == *name).map_or_else(
                || name.clone(),
                |step| step["expression"].as_str().unwrap().to_owned(),
            )
        });
    let mut gaps = graph["unknownSources"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    // Closure also depends on missing bytes and bounded scope, even when every
    // instruction in the replayed interval was modeled successfully.
    for field in ["frontier", "scopeFrontier"] {
        for node in graph[field].as_array().into_iter().flatten() {
            let mut gap = node.clone();
            if !gap["sourceId"].is_string() {
                gap["sourceId"] = node["id"].clone();
            }
            gap["provenance"] = if field == "frontier" {
                json!({"kind":"observationGap","reason":node["reason"]})
            } else {
                json!({"kind":"scopeBoundary","reason":graph["scope"]["stopReason"]})
            };
            gaps.push(gap);
        }
    }
    json!({"value":graph["value"],"expression":expression,"steps":steps,"sources":sources,"gaps":gaps,"conditions":graph["conditions"],"addressConditions":graph["addressGuards"],"completeness":graph["closure"]})
}

/// Bound a graph/source presentation page independently of its storage adapter.
pub fn bounded_rows(
    rows: Vec<Value>,
    offset: usize,
    limit: usize,
    key: &str,
) -> Result<Value, String> {
    let mut result = Vec::new();
    let mut bytes = 0;
    for row in rows.iter().skip(offset).take(limit) {
        let size = serde_json::to_vec(row).map_err(|e| e.to_string())?.len();
        if bytes + size > 240 * 1024 - 4096 {
            if result.is_empty() {
                return Err(
                    "query_limit: artifact row exceeds page budget; read record chunks".into(),
                );
            }
            break;
        }
        result.push(row);
        bytes += size;
    }
    let next = offset + result.len();
    Ok(
        serde_json::json!({key:result,"total":rows.len(),"nextOffset":(next<rows.len()).then_some(next)}),
    )
}
