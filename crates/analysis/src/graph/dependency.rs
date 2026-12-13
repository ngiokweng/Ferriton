use super::{GraphIndex, is_source};
use crate::{
    AnalysisArtifact, FormulaControl, FormulaOperation, SolvingCondition, SolvingOptions,
    SolvingRelation, SolvingSubject, wire::settings_digest,
};
use serde_json::{Value, json};

/// One captured output and its exact recorded prefix, borrowed from a verified result.
#[derive(Clone, Copy)]
pub struct DependencyOutput<'a> {
    pub formula: &'a Value,
    pub conditions: &'a [Value],
    pub address_guards: &'a [Value],
    pub settings: &'a Value,
    pub opaque_calls: &'a Value,
}

impl<'a> DependencyOutput<'a> {
    fn target(self, byte: Option<usize>) -> &'a Value {
        match byte {
            Some(index) => &self.formula["bytes"][index],
            None => self.formula,
        }
    }

    /// A matched, closed formula and an observed scalar or byte are required for solving.
    pub fn checkable(self, byte: Option<usize>) -> bool {
        self.formula["formulaStatus"] == "complete"
            && self.formula["closure"] == "closed"
            && self.formula["observationStatus"] == "matched"
            && self.target(byte)["value"].is_string()
    }
}

impl GraphIndex<'_> {
    /// Can changing just this parameter change the observed output under its recorded guards?
    pub fn check_dependency(
        &self,
        output: DependencyOutput<'_>,
        byte: Option<usize>,
        source: &str,
        solver_millis: u64,
        control: FormulaControl<'_>,
    ) -> Result<Value, String> {
        control.check()?;
        let target = output.target(byte);
        let root = target["root"].as_str().ok_or("missing output root")?;
        let observed = target["value"].as_str().ok_or("missing observed value")?;
        if !output.checkable(byte) {
            return Err("incomplete_formula: verified complete formula required".into());
        }
        if output.formula["conditionCount"].as_u64().unwrap_or(0) != output.conditions.len() as u64
            || output.formula["addressGuardCount"].as_u64().unwrap_or(0)
                != output.address_guards.len() as u64
        {
            return Err("artifact_corrupt: incomplete guards".into());
        }
        let selected = self.select(Some(root), output.conditions, output.address_guards, true)?;
        let nodes: Vec<_> = self
            .graph
            .iter()
            .filter(|node| selected.contains_key(node["id"].as_str().unwrap()))
            .collect();
        let mut conditions = Vec::new();
        let mut original = None;
        for node in nodes.iter().copied().filter(|node| is_source(node)) {
            control.check()?;
            let key = node["sourceId"].as_str().ok_or("missing source id")?;
            let value = node["value"].as_str().ok_or("missing source observation")?;
            if node["policy"] == "frozen" {
                continue;
            }
            let changed = key == source;
            if changed && node["policy"] == "parameter" {
                original = Some(value);
            }
            conditions.push(SolvingCondition {
                subject: SolvingSubject::Source {
                    source_id: key.into(),
                },
                relation: if changed {
                    SolvingRelation::Ne
                } else {
                    SolvingRelation::Eq
                },
                bit_width: node["bitWidth"].as_u64().unwrap() as u32,
                value: value.into(),
            });
        }
        let original = original.ok_or("invalid_argument: source is absent or frozen")?;
        conditions.push(SolvingCondition {
            subject: SolvingSubject::Formula,
            relation: SolvingRelation::Ne,
            bit_width: self.graph[self.ids[root]]["bitWidth"].as_u64().unwrap() as u32,
            value: observed.into(),
        });

        // Project only this root and its guards. Parent derivations are independent queries.
        let mut settings = output.settings.clone();
        let fields = settings
            .as_object_mut()
            .ok_or("missing original settings")?;
        for key in ["solving", "simplification", "synthesis"] {
            fields.remove(key);
        }
        let graph = json!(nodes);
        let formula = json!({
            "root":root, "value":observed, "closure":output.formula["closure"],
            "formulaStatus":output.formula["formulaStatus"], "graphSha256":settings_digest(&graph),
            "nodeCount":nodes.len(), "nodeIds":selected.keys().collect::<Vec<_>>(),
            "conditions":output.formula["conditions"], "conditionCount":output.conditions.len(),
            "addressGuardCount":output.address_guards.len()
        });
        let artifact = AnalysisArtifact {
            schema_version: 2,
            rows: vec![
                json!({"settings":settings}),
                json!({"type":"sliceEvidence","nodes":graph,"conditions":output.conditions,
                    "addressGuards":output.address_guards}),
                json!({"type":"summary","formula":formula,"opaqueCalls":output.opaque_calls}),
            ],
        };
        let result = artifact.derive(
            FormulaOperation::Solve(SolvingOptions {
                conditions,
                solver_millis,
                ..Default::default()
            }),
            control,
        )?;
        let report = json!({
            "outcome":outcome(&result), "assumptionState":result["assumptionState"],
            "queryState":result["queryState"], "solvingMillis":result["solvingMillis"],
            "sourceBefore":original, "sourceAfter":result["model"]["assignments"][source],
            "outputBefore":observed, "outputAfter":result["model"]["outputValue"]
        });
        control.measure(&report, control.output_bytes)?;
        Ok(report)
    }
}

fn outcome(result: &Value) -> &'static str {
    match (
        result["assumptionState"].as_str(),
        result["queryState"].as_str(),
    ) {
        (Some("SAT"), Some("SAT")) if result["proofStatus"] == "modelValidated" => "canChange",
        (Some("SAT"), Some("UNSAT")) => "unchanged",
        _ => "inconclusive",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::AtomicBool,
        time::{Duration, Instant},
    };

    fn control() -> FormulaControl<'static> {
        static STOP: AtomicBool = AtomicBool::new(false);
        FormulaControl::new(&STOP, Instant::now() + Duration::from_secs(30))
    }

    fn output(formula: &Value) -> DependencyOutput<'_> {
        DependencyOutput {
            formula,
            conditions: &[],
            address_guards: &[],
            settings: &Value::Null,
            opaque_calls: &Value::Null,
        }
    }

    #[test]
    fn only_validated_models_and_satisfiable_environments_are_conclusive() {
        for (assumption, query, proof) in [
            ("UNSAT", "NOT_RUN", "unsatisfiableAssumptions"),
            ("UNKNOWN", "UNSAT", "inconclusive"),
            ("SAT", "TIMEOUT", "inconclusive"),
            ("SAT", "SAT", "inconclusive"),
        ] {
            assert_eq!(
                outcome(&json!({"assumptionState":assumption,"queryState":query,
                "proofStatus":proof})),
                "inconclusive"
            );
        }
    }

    #[test]
    fn dependency_requires_a_matched_output_and_selected_parameter() {
        let graph = [
            json!({"id":"x","kind":"entryMemory","sourceId":"x","inputs":[],
            "policy":"frozen","bitWidth":8,"value":"0x07"}),
        ];
        let index = GraphIndex::new(&graph).unwrap();
        let mut formula = json!({"root":"x","value":"0x07","formulaStatus":"complete",
            "closure":"closed","observationStatus":"unavailable"});
        assert!(!output(&formula).checkable(None));
        assert!(
            index
                .check_dependency(output(&formula), None, "x", 2000, control())
                .unwrap_err()
                .contains("incomplete_formula")
        );
        formula["observationStatus"] = json!("matched");
        for source in ["x", "absent"] {
            assert!(
                index
                    .check_dependency(output(&formula), None, source, 2000, control())
                    .unwrap_err()
                    .contains("absent or frozen")
            );
        }
        let stopped = AtomicBool::new(true);
        let cancelled = FormulaControl {
            cancelled: &stopped,
            ..control()
        };
        assert!(
            index
                .check_dependency(output(&formula), None, "x", 2000, cancelled)
                .unwrap_err()
                .contains("cancel")
        );
    }
}
