//! Storage-independent decisions for cumulative automatic producer search.
use serde_json::{Value, json};

/// Expands a producer interval while charging every attempt to one execution allowance.
pub struct ScopePlanner {
    maximum: usize,
    trace_count: usize,
    span: usize,
    allowance: u64,
    replayed: u64,
    exported: u64,
    attempt: u64,
    attempts: Vec<Value>,
}
impl ScopePlanner {
    /// Bound search by the original trace prefix, caller lookback and total replay budget.
    pub fn new(trace_count: usize, lookback: usize, allowance: u64) -> Result<Self, String> {
        let maximum = lookback.min(trace_count).min(allowance as usize);
        if maximum == 0 {
            return Err("analysis_budget: empty producer search allowance".into());
        }
        Ok(Self {
            maximum,
            trace_count,
            span: 16.min(maximum),
            allowance,
            replayed: 0,
            exported: 0,
            attempt: 0,
            attempts: vec![],
        })
    }
    /// Number of records requested for the next bounded storage read.
    pub fn span(&self) -> usize {
        self.span
    }
    fn limit(&self) -> Option<&'static str> {
        if self.span == self.maximum {
            Some("lookback")
        } else if self.replayed
            + self.span as u64
            + self.span.saturating_mul(2).min(self.maximum) as u64
            > self.allowance
        {
            Some("executions")
        } else {
            None
        }
    }
    /// Freeze interval provenance before storage preparation; deadlines never restart here.
    pub fn context(&mut self, interval: Value, remaining_millis: u64, scratch_bytes: u64) -> Value {
        self.attempt += 1;
        json!({"mode":"automatic","attempt":self.attempt,"boundary":if self.span==self.trace_count{"traceEntry"}else{"scopeExecutionLimit"},"scanned":interval,"exported":interval,"previousReplayed":self.replayed,"previousExported":self.exported,"expansionLimit":self.limit(),"attempts":self.attempts,"remainingMillis":remaining_millis.max(1),"previousScratchBytes":scratch_bytes})
    }
    /// Expand only a verified complete attempt whose selected dependencies need earlier storage.
    pub fn advance(&mut self, summary: &Value, verified: bool) -> bool {
        let graph = if summary["formula"].is_object() {
            &summary["formula"]
        } else {
            &summary["slice"]
        };
        let missing_start = graph["closure"] == "unresolved"
            && summary["gaps"].as_array().is_some_and(|gaps| {
                gaps.iter().any(|gap| {
                    gap["reason"].as_str().is_some_and(|reason| {
                        reason.starts_with("missing_register:")
                            || reason.starts_with("missing_memory:")
                    })
                })
            });
        let can_expand = verified
            && summary["status"] == "completed"
            && self.limit().is_none()
            && (missing_start
                || graph["scopeFrontierCount"].as_u64().unwrap_or(0) > 0
                || graph["frontierCount"].as_u64().unwrap_or(0) > 0);
        self.replayed += summary["replayedInstructions"].as_u64().unwrap_or(0);
        self.exported += self.span as u64;
        self.attempts = graph["scope"]["attempts"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if can_expand {
            self.span = self.span.saturating_mul(2).min(self.maximum);
        }
        can_expand
    }
}
