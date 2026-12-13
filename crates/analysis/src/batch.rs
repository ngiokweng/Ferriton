//! Output projections over a single native replay.
use crate::AnalysisArtifact;
use serde_json::{Value, json};
use std::collections::HashSet;

/// One immutable dependency graph with target-local projections in request order.
#[derive(Debug)]
pub struct BatchArtifact {
    replay: AnalysisArtifact,
}

impl BatchArtifact {
    pub(crate) fn from_replay(replay: AnalysisArtifact) -> Result<Self, String> {
        let summary = replay.summary();
        if !summary["outputs"].is_array() || summary["inputVerified"] != true {
            let diagnostic = &summary["diagnostic"];
            return Err(format!(
                "{}: {}",
                diagnostic["code"].as_str().unwrap_or("invalid_batch"),
                diagnostic["message"]
                    .as_str()
                    .unwrap_or("incomplete replay")
            ));
        }
        Ok(Self { replay })
    }

    /// Replay-wide diagnostics and shared graph accounting.
    pub fn summary(&self) -> &Value {
        self.replay.summary()
    }

    /// Frozen request and target order, including register selections and memory ranges.
    pub fn settings(&self) -> &Value {
        &self.replay.rows[0]["settings"]
    }

    /// Original evidence, including instruction observations and the shared node definitions.
    pub fn evidence(&self) -> impl Iterator<Item = &Value> {
        self.replay
            .rows
            .iter()
            .filter(|row| row["type"] == "sliceEvidence")
    }

    /// Each output includes a guarded formula and a bit-precise value slice.
    pub fn outputs(&self) -> &[Value] {
        self.summary()["outputs"].as_array().unwrap()
    }

    /// Shared definitions in producer order, including original provenance.
    pub fn nodes(&self) -> impl Iterator<Item = &Value> {
        self.evidence()
            .flat_map(|row| row["nodes"].as_array().into_iter().flatten())
    }

    /// Guarded formula summary for one output in request order.
    pub fn formula(&self, index: usize) -> Result<&Value, String> {
        self.outputs()
            .get(index)
            .map(|output| &output["formula"])
            .ok_or_else(|| "invalid_target: output index outside batch".into())
    }

    /// Bit-precise value and address dependencies without the additional path guards.
    pub fn slice(&self, index: usize) -> Result<&Value, String> {
        self.outputs()
            .get(index)
            .map(|output| &output["slice"])
            .ok_or_else(|| "invalid_target: output index outside batch".into())
    }

    /// All branch and address guards in the successful prefix ending at this output.
    pub fn guards(&self, index: usize) -> Result<Vec<&Value>, String> {
        let formula = self.formula(index)?;
        let mut guards = Vec::new();
        for (field, count) in [
            ("conditions", "conditionCount"),
            ("addressGuards", "addressGuardCount"),
        ] {
            guards.extend(
                self.evidence()
                    .flat_map(|row| row[field].as_array().into_iter().flatten())
                    .take(formula[count].as_u64().unwrap() as usize),
            );
        }
        Ok(guards)
    }

    /// Borrow the selected producers without copying the shared graph.
    pub fn dependencies(&self, index: usize) -> Result<impl Iterator<Item = &Value>, String> {
        let formula = self.formula(index)?;
        let selected = formula["nodeIds"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect::<HashSet<_>>();
        Ok(self
            .nodes()
            .filter(move |node| selected.contains(node["id"].as_str().unwrap())))
    }

    /// All unresolved sources and bytes for this output, including gaps beyond the preview.
    pub fn gaps(&self, index: usize) -> Result<impl Iterator<Item = &Value>, String> {
        Ok(self.dependencies(index)?.filter(|node| {
            node["kind"] == "memoryFrontier"
                || node["kind"] == "unknownSource"
                    && !crate::symbolic::provenance_kind_is_external(node)
        }))
    }

    /// Expand only the requested projection, retaining guards beyond the summary preview.
    pub fn model(&self, index: usize) -> Result<Value, String> {
        let formula = self.formula(index)?;
        let nodes = self.dependencies(index)?.collect::<Vec<_>>();
        let guards = self.guards(index)?;
        Ok(
            json!({"schemaVersion":2,"modelId":crate::wire::settings_digest(&json!([self.summary()["graph"]["graphSha256"],formula["root"],guards])),
            "formulaStatus":formula["formulaStatus"],"observationStatus":formula["observationStatus"],"closure":formula["closure"],"proofStatus":"notProven",
            "root":formula["root"],"value":formula["value"],"nodes":nodes,"guards":guards}),
        )
    }

    /// Render the requested formula without another native execution.
    pub fn explanation(&self, index: usize) -> Result<Value, String> {
        let formula = self.formula(index)?;
        Ok(crate::presentation::explain_nodes(self.nodes(), formula))
    }
}
