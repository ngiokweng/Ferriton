//! Opaque-call evidence is validated by event identity, independently of function names.
use crate::wire::canonical_id;
use serde_json::Value;
use std::collections::HashSet;

/// Bind every applied call to an exported event and its successful execution prefix.
pub fn validate_opaque_calls(
    summary: &Value,
    boundaries: &[Value],
    replayed: u64,
    completed: bool,
) -> Result<(), String> {
    let calls = summary["opaqueCalls"]
        .as_array()
        .ok_or("missing opaque call receipts")?;
    let mut seen = HashSet::new();
    for call in calls {
        let event = &call["event"];
        let id = canonical_id(&event["occurrenceId"])?;
        if call["kind"] != "OpaqueCall" || !seen.insert(id) {
            return Err("invalid or duplicate opaque call".into());
        }
        let expected = boundaries
            .iter()
            .find(|row| row["occurrenceId"] == event["occurrenceId"])
            .ok_or("opaque call was not exported")?;
        if [
            "sourceLine",
            "nextExecutionId",
            "category",
            "name",
            "result",
            "registerTransitions",
            "memoryEvents",
            "effectsComplete",
            "args",
            "traceOffset",
            "parentInstanceId",
        ]
        .iter()
        .any(|key| {
            expected.get(*key).unwrap_or(&Value::Null) != event.get(*key).unwrap_or(&Value::Null)
        }) || expected["precedingCount"]
            .as_u64()
            .is_some_and(|n| n > replayed)
            || expected["precedingExecutionId"] != call["precedingExecutionId"]
        {
            return Err("opaque call differs from recorded evidence".into());
        }
    }
    if completed
        && boundaries
            .iter()
            .any(|row| canonical_id(&row["occurrenceId"]).is_ok_and(|id| !seen.contains(&id)))
    {
        return Err("completed result omits opaque call".into());
    }
    if summary["modeledCalls"]
        .as_array()
        .is_some_and(|calls| !calls.is_empty())
    {
        return Err("name-selected external models are obsolete".into());
    }
    Ok(())
}
