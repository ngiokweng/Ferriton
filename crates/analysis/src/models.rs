//! Recorded opaque-call observations; function names never select semantics.
use super::replay::number;
use ferriton::ArmContext;
use num_bigint::BigUint;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Freeze ABI inputs before a BL/BLR can change aliases or external observations.
pub(super) struct CallState {
    pub preceding: Value,
}

impl CallState {
    /// Retain ABI inputs and known pre-state without promoting native defaults to observations.
    pub fn capture(
        _ctx: &mut ArmContext,
        row: &Value,
        _known_registers: &HashSet<u32>,
    ) -> Result<Self, String> {
        Ok(Self {
            preceding: row.clone(),
        })
    }
}

/// Parse a plain ABI return observation while rejecting display previews.
pub(super) fn return_value(value: &Value) -> Option<BigUint> {
    let text = value.as_str()?.trim();
    let text = text.strip_prefix("retval").map_or(text, |tail| {
        tail.trim().strip_prefix('=').unwrap_or(tail).trim()
    });
    if let Some(negative) = text.strip_prefix('-') {
        let value = number(&json!(negative)).ok()?;
        if value > BigUint::from(1u64 << 63) {
            return None;
        }
        return Some((BigUint::from(1u8) << 64usize) - value);
    }
    let value = number(&json!(text)).ok()?;
    (value.bits() <= 64).then_some(value)
}
