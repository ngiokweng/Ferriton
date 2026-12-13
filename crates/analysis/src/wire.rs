//! Wire validation and canonical frozen-settings identity.

use crate::request::RunSettings;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

struct UniqueJson(Value);

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UniqueVisitor;
        impl<'de> Visitor<'de> for UniqueVisitor {
            type Value = UniqueJson;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("JSON without duplicate keys")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut result = serde_json::Map::new();
                while let Some((key, value)) = map.next_entry::<String, UniqueJson>()? {
                    if result.insert(key.clone(), value.0).is_some() {
                        return Err(de::Error::custom(format!("duplicate JSON key: {key}")));
                    }
                }
                Ok(UniqueJson(Value::Object(result)))
            }
            fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Self::Value, S::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<UniqueJson>()? {
                    items.push(item.0);
                }
                Ok(UniqueJson(Value::Array(items)))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(UniqueJson(Value::String(value.into())))
            }
            fn visit_bool<E: de::Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(UniqueJson(Value::Bool(value)))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(UniqueJson(value.into()))
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(UniqueJson(value.into()))
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
                serde_json::Number::from_f64(value)
                    .map(|v| UniqueJson(Value::Number(v)))
                    .ok_or_else(|| de::Error::custom("invalid JSON number"))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(UniqueJson(Value::Null))
            }
        }
        deserializer.deserialize_any(UniqueVisitor)
    }
}

/// Decode one object and reject duplicate keys at every nesting level.
pub fn decode(bytes: &[u8]) -> Result<Value, String> {
    let value = serde_json::from_slice::<UniqueJson>(bytes)
        .map_err(|error| format!("invalid result JSON: {error}"))?
        .0;
    if !value.is_object() {
        return Err("result NDJSON rows must be objects".into());
    }
    Ok(value)
}

/// Parse a canonical unsigned decimal execution identity without precision loss.
pub fn canonical_id(value: &Value) -> Result<u64, String> {
    let text = value
        .as_str()
        .ok_or("execution ID must be canonical decimal text")?;
    let id = text
        .parse::<u64>()
        .map_err(|_| "execution ID must be canonical decimal text")?;
    if text != id.to_string() {
        return Err("execution ID must be canonical decimal text".into());
    }
    Ok(id)
}

/// Parse a hexadecimal u64 address while rejecting numeric JSON addresses.
pub fn address(value: &Value) -> Result<u64, String> {
    let text = value.as_str().ok_or("address must be lossless hex text")?;
    u64::from_str_radix(
        text.strip_prefix("0x")
            .ok_or("address must be lossless hex text")?,
        16,
    )
    .map_err(|_| "address must fit u64".into())
}

/// Normalize frozen register/memory sources into the runner's settings object.
pub fn settings(run: &RunSettings) -> Result<Value, String> {
    let unknown = |mut value: Value| {
        value["semantics"] = json!("precise-or-observed-v2");
        if run.unknown_audit {
            value["unknownAudit"] = json!(true);
        }
        value
    };
    if matches!(
        run.analysis_kind.as_deref(),
        Some("registerSlice" | "registerFormula" | "memorySlice" | "pathFormula")
    ) {
        let limits = run.limits.clone().unwrap_or_default();
        let mut value = json!({"sourceExecutionId":run.source_execution_id,"endExecutionId":run.end_execution_id,
            "precision":"native-structural-register-bits","supportedPath":"register-output-explicit-interval",
            "kind":run.analysis_kind,"schemaVersion":1,"targetRegister":run.target_register,"targetId":run.target_id,
            "targetBitOffset":run.target_bit_offset.unwrap_or(0),"targetBitWidth":run.target_bit_width,"targetValue":run.target_value,
            "limits":{"executions":limits.executions,"nodes":limits.nodes,"millis":limits.millis,"edges":32768,"bytes":8*1024*1024,"nativeStates":limits.native_states,"astWork":limits.ast_work,"scratchBytes":limits.scratch_bytes}});
        if !run.targets.is_empty() {
            value["targets"] = json!(run.targets);
            value["supportedPath"] = json!("multi-output-explicit-interval");
        }
        if matches!(
            run.analysis_kind.as_deref(),
            Some("registerFormula" | "pathFormula")
        ) {
            value["precision"] = json!("native-bitvector-register-formula");
            value["sourcePolicies"] = json!(run.source_policies);
            if let Some(options) = &run.synthesis {
                value["synthesis"] = json!(options);
            }
            if let Some(options) = &run.simplification {
                value["simplification"] = json!(options);
            }
            if let Some(options) = &run.solving {
                value["solving"] = json!(options);
            }
        } else {
            value["branchEvidence"] = json!(run.branch_evidence.as_deref().unwrap_or("conditions"));
        }
        if let Some(range) = &run.target_memory {
            value["targetBytes"] = json!(run.target_bytes);
            value["targetObserved"] = json!(run.target_observed);
            value["targetMemory"] = serde_json::to_value(range).map_err(|e| e.to_string())?;
            value["precision"] = json!("native-structural-memory-bytes");
            value["supportedPath"] = json!("memory-output-explicit-interval");
        }
        if run.analysis_kind.as_deref() == Some("pathFormula") {
            value["precision"] = json!("native-bitvector-guarded-path-formula");
        }
        if let Some(reserved) = run.scratch_reserved {
            value["limits"]["reservedScratchBytes"] = json!(reserved);
        }
        if let Some(scope) = &run.output_scope {
            value["outputScope"] = serde_json::to_value(scope).map_err(|e| e.to_string())?;
        }
        if let Some(context) = &run.scope_context {
            value["scopeContext"] = context.clone();
        }
        return Ok(unknown(value));
    }
    let mut ranges = Vec::new();
    for source in &run.memory {
        let (start, length) = source
            .split_once(':')
            .ok_or("memory source must be ADDRESS:SIZE")?;
        let start = address(&Value::String(start.into()))?;
        let size = if let Some(hex) = length.strip_prefix("0x") {
            u64::from_str_radix(hex, 16)
        } else {
            length.parse::<u64>()
        }
        .map_err(|_| "memory source size must fit u64")?;
        let end = start as u128 + size as u128;
        if size == 0 || end > 1u128 << 64 {
            return Err("invalid memory source range".into());
        }
        ranges.push((start as u128, end));
    }
    ranges.sort_unstable();
    let mut merged: Vec<(u128, u128)> = Vec::new();
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut().filter(|last| start <= last.1) {
            last.1 = last.1.max(end);
        } else {
            merged.push((start, end));
        }
    }
    let memory: Vec<Value> = merged
        .into_iter()
        .map(|(start, end)| json!({"address":format!("0x{start:x}"),"size":end-start}))
        .collect();
    let mut registers = run.registers.clone();
    registers.sort();
    registers.dedup();
    Ok(unknown(
        json!({"sourceExecutionId":run.source_execution_id,"endExecutionId":run.end_execution_id,
        "registers":registers,"memoryRanges":memory,"TAINT_THROUGH_POINTERS":false,"ONLY_ON_SYMBOLIZED":false,"ONLY_ON_TAINTED":false,
        "precision":"native-boolean-memory-byte-parent-register","supportedPath":"memory-register-execution-source"}),
    ))
}

fn python_json(value: &Value) -> String {
    match value {
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(python_json).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(items) => format!(
            "{{{}}}",
            items
                .iter()
                .map(|(key, value)| format!(
                    "{}: {}",
                    python_json(&Value::String(key.clone())),
                    python_json(value)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => serde_json::to_string(value)
            .unwrap()
            .chars()
            .map(|ch| {
                if ch.is_ascii() {
                    ch.to_string()
                } else {
                    let mut units = [0; 2];
                    ch.encode_utf16(&mut units)
                        .iter()
                        .map(|unit| format!("\\u{unit:04x}"))
                        .collect()
                }
            })
            .collect(),
    }
}

/// Hash settings using Python's sorted-key ASCII JSON and default separators.
pub fn settings_digest(value: &Value) -> String {
    format!("{:x}", Sha256::digest(python_json(value).as_bytes()))
}

/// Validate native taint fields and ordered memory evidence without rewriting their payloads.
pub fn validate_evidence(row: &Value) -> Result<(), String> {
    if !row["nativeInstructionTainted"].is_boolean()
        || !row["taintedInputs"].is_array()
        || !row["registerWrites"].is_array()
        || !row["taintDelta"]["added"].is_array()
        || !row["taintDelta"]["cleared"].is_array()
        || !row["memoryAccesses"].is_array()
        || !row["memoryTaintDelta"]["added"].is_array()
        || !row["memoryTaintDelta"]["cleared"].is_array()
    {
        return Err("invalid evidence fields".into());
    }
    for key in ["taintedInputs", "registerWrites"] {
        for register in row[key].as_array().unwrap() {
            if !register["register"]
                .as_str()
                .is_some_and(|name| !name.is_empty())
                || !register["parent"]
                    .as_str()
                    .is_some_and(|name| !name.is_empty())
                || key == "registerWrites" && !register["postTainted"].is_boolean()
            {
                return Err("invalid evidence register".into());
            }
        }
    }
    for key in ["added", "cleared"] {
        if !row["taintDelta"][key]
            .as_array()
            .unwrap()
            .iter()
            .all(|name| name.as_str().is_some_and(|name| !name.is_empty()))
        {
            return Err("invalid register taint delta".into());
        }
        validate_ranges(&row["memoryTaintDelta"][key], true)?;
    }
    for event in row["memoryAccesses"].as_array().unwrap() {
        let start = address(&event["address"])?;
        let size = event["declaredSize"]
            .as_u64()
            .ok_or("invalid memory event size")?;
        range_end(start, size)?;
        let observed = event["observedBytes"]
            .as_str()
            .ok_or("invalid memory observation")?;
        if observed.len() as u128 != size as u128 * 2
            || !observed.bytes().all(|byte| byte.is_ascii_hexdigit())
            || !event["rawHeader"].is_string()
            || !event["rawDump"].is_string()
            || !event["sourceLine"].as_u64().is_some_and(|line| line > 0)
            || !event["diagnostics"]
                .as_array()
                .is_some_and(|items| items.is_empty())
        {
            return Err("invalid memory event evidence".into());
        }
        let taint = match event["direction"].as_str() {
            Some("Read") if event.get("postTainted").is_none() => &event["preTainted"],
            Some("Write") if event.get("preTainted").is_none() => &event["postTainted"],
            _ => return Err("invalid memory event direction".into()),
        };
        validate_ranges(taint, true)?;
        for range in taint.as_array().unwrap() {
            let at = address(&range["address"])?;
            let end = range_end(at, range["size"].as_u64().unwrap())?;
            if at < start || end > start as u128 + size as u128 {
                return Err("memory taint exceeds its event".into());
            }
        }
    }
    if row["taintedInputs"].as_array().unwrap().is_empty()
        && row["nativeInstructionTainted"] == false
        && !row["memoryAccesses"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| {
                event["preTainted"]
                    .as_array()
                    .is_some_and(|ranges| !ranges.is_empty())
            })
        && ["added", "cleared"].iter().all(|key| {
            row["taintDelta"][key].as_array().unwrap().is_empty()
                && row["memoryTaintDelta"][key].as_array().unwrap().is_empty()
        })
    {
        return Err("evidence has no relevant taint observation".into());
    }
    Ok(())
}

fn range_end(start: u64, size: u64) -> Result<u128, String> {
    let end = start as u128 + size as u128;
    if size == 0 || end > 1u128 << 64 {
        return Err("invalid taint memory range".into());
    }
    Ok(end)
}

fn validate_ranges(value: &Value, sorted: bool) -> Result<(), String> {
    let mut previous = None;
    for range in value.as_array().ok_or("missing memory taint ranges")? {
        let start = address(&range["address"])?;
        let end = range_end(
            start,
            range["size"].as_u64().ok_or("invalid taint range size")?,
        )?;
        if sorted && previous.is_some_and(|end| start as u128 <= end) {
            return Err("memory taint ranges must be sorted and coalesced".into());
        }
        previous = Some(end);
    }
    Ok(())
}
