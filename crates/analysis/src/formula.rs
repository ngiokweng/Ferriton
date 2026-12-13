//! Immutable formula data with native contexts scoped to one derivation or batch.
use crate::{AnalysisArtifact, SimplificationOptions, SolvingOptions, SynthesisOptions};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::Write, sync::atomic::AtomicBool, time::Instant};

/// Component budgets for one operation, including reconstruction. The solver limit is in MiB.
#[derive(Clone, Copy)]
pub struct FormulaControl<'a> {
    pub cancelled: &'a AtomicBool,
    pub deadline: Instant,
    pub environment_bytes: usize,
    pub solver_memory_mib: u32,
    pub output_bytes: usize,
}

impl<'a> FormulaControl<'a> {
    pub fn new(cancelled: &'a AtomicBool, deadline: Instant) -> Self {
        Self {
            cancelled,
            deadline,
            environment_bytes: 16 * 1024 * 1024,
            solver_memory_mib: 256,
            output_bytes: 4 * 1024 * 1024,
        }
    }
    pub(crate) fn check(self) -> Result<(), String> {
        crate::symbolic::check_control(self.cancelled, self.deadline)?;
        if self.solver_memory_mib == 0 {
            return Err("formula_budget: zero solver memory".into());
        }
        Ok(())
    }
    pub(crate) fn measure(self, value: &Value, limit: usize) -> Result<usize, String> {
        struct Meter<'a>(FormulaControl<'a>, usize);
        impl Write for Meter<'_> {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.check().map_err(std::io::Error::other)?;
                self.1 = self
                    .1
                    .checked_sub(bytes.len())
                    .ok_or_else(|| std::io::Error::other("formula_budget: byte limit"))?;
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut meter = Meter(self, limit);
        serde_json::to_writer(&mut meter, value).map_err(|e| e.to_string())?;
        Ok(limit - meter.1)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum FormulaFormat {
    Python,
    Smt,
    Dot,
    Llvm,
}

/// Evaluation overrides are keyed by original parameter source ID. Omitted values stay recorded.
pub enum FormulaOperation {
    Explain,
    Solve(SolvingOptions),
    Simplify(SimplificationOptions),
    Synthesize(SynthesisOptions),
    Evaluate(BTreeMap<String, String>),
    /// Check an exact-width constant proposal under the recorded path and source equalities.
    VerifyEquivalent(SimplificationOptions),
    Export(FormulaFormat),
}

pub struct ImmutableFormula {
    document: Value,
    bytes: usize,
}

impl AnalysisArtifact {
    /// Freeze a complete formula without retaining instructions or the replay context.
    pub fn formula(&self, control: FormulaControl<'_>) -> Result<ImmutableFormula, String> {
        control.check()?;
        let formula = &self.summary()["formula"];
        if self.schema_version != 2
            || formula["formulaStatus"] != "complete"
            || formula["closure"] != "closed"
        {
            return Err("incomplete_formula: complete closed formula required".into());
        }
        let limit = control.environment_bytes.min(16 * 1024 * 1024);
        let mut remaining = limit - control.measure(formula, limit)?;
        let mut document = json!({"schemaVersion":1,"formula":formula});
        for field in ["nodes", "conditions", "addressGuards"] {
            let mut values = Vec::new();
            for row in &self.rows {
                control.check()?;
                if row["type"] != "sliceEvidence" {
                    continue;
                }
                for item in row[field].as_array().into_iter().flatten() {
                    remaining -= control.measure(item, remaining)?;
                    if values.len() >= 8192 {
                        return Err("formula_budget: too many records".into());
                    }
                    values.push(item.clone());
                }
            }
            document[field] = Value::Array(values);
        }
        let bytes = control.measure(&document, limit)?;
        let nodes = document["nodes"].as_array().unwrap();
        let conditions = document["conditions"].as_array().unwrap();
        let addresses = document["addressGuards"].as_array().unwrap();
        self.validate_graph(nodes, conditions, addresses)?;
        control.check()?;
        Ok(ImmutableFormula { document, bytes })
    }

    pub fn derive(
        &self,
        operation: FormulaOperation,
        control: FormulaControl<'_>,
    ) -> Result<Value, String> {
        control.check()?;
        if self.summary()["formula"]["unknownSourceCount"]
            .as_u64()
            .unwrap_or(0)
            > 0
            && matches!(operation, FormulaOperation::Solve(_))
        {
            return Ok(
                json!({"solverState":"UNKNOWN","reason":"necessary unknown effects lack a complete model"}),
            );
        }
        self.formula(control)?.derive(operation, control)
    }
}

impl ImmutableFormula {
    /// Rebuild a fresh context from the same selected nodes and all guards for each call.
    pub fn derive(
        &self,
        operation: FormulaOperation,
        control: FormulaControl<'_>,
    ) -> Result<Value, String> {
        control.check()?;
        if self.bytes > control.environment_bytes {
            return Err("formula_budget: environment byte limit".into());
        }
        let result = crate::symbolic::derive_saved(&self.document, operation, control)?;
        control.check()?;
        control.measure(&result, control.output_bytes)?;
        Ok(result)
    }

    /// Run ordered operations under one deadline and cumulative result byte allowance.
    /// Overrides and solver models apply to one operation. Errors discard the batch.
    pub fn derive_many(
        &self,
        operations: impl IntoIterator<Item = FormulaOperation>,
        control: FormulaControl<'_>,
    ) -> Result<Vec<Value>, String> {
        control.check()?;
        if self.bytes > control.environment_bytes {
            return Err("formula_budget: environment byte limit".into());
        }
        let mut work = crate::symbolic::FormulaWork::default();
        let mut remaining = control.output_bytes;
        let mut results = Vec::new();
        for operation in operations {
            let step = FormulaControl {
                output_bytes: remaining,
                ..control
            };
            let result = work.derive(&self.document, operation, step)?;
            step.check()?;
            remaining -= step.measure(&result, remaining)?;
            results.push(result);
        }
        Ok(results)
    }
}
