//! Compile immutable validated formula DAGs into self-contained Python reference models.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

const TEMPLATE: &str = include_str!("path_model.py");
const MAX_DOCUMENT: usize = 8 * 1024 * 1024;

/// An exact formula environment and compiler identity, independent of any live Python context.
pub struct PathModel {
    document: Value,
}

impl PathModel {
    /// Bind a validated environment to its parent run and the exact embedded evaluator bytes.
    pub fn new(mut document: Value, run_id: &str) -> Result<Self, String> {
        document["parentRunId"] = json!(run_id);
        document["compilerSha256"] = json!(format!("{:x}", Sha256::digest(TEMPLATE.as_bytes())));
        document["schemaVersion"] = json!(1);
        document["kind"] = json!("pythonPathModel");
        document["limits"] = json!({"nodes":8192,"edges":32768,"documentBytes":MAX_DOCUMENT,
            "exportBytes":17*1024*1024,"inputBytes":65536,"outputBytes":65536,"millis":30000});
        document["limitations"] = json!([
            "recordedPathOnly",
            "observedIterationsUnrolled",
            "loopRuleNotRecovered",
            "unobservedPathsNotValidated",
            "observedAgreementIsNotAlgorithmEquivalence"
        ]);
        let bytes = serde_json::to_vec(&document).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_DOCUMENT {
            return Err("model document exceeds 8 MiB budget".into());
        }
        document["modelId"] = json!(format!("{:x}", Sha256::digest(&bytes)));
        Ok(Self { document })
    }

    /// Borrow the bounded, immutable model for native evaluation.
    pub fn document(&self) -> &Value {
        &self.document
    }

    /// Return a bounded summary; the complete DAG is delivered only in the exported file.
    pub fn summary(&self) -> Value {
        let mut result = self.document.clone();
        result.as_object_mut().unwrap().remove("nodes");
        let nodes = self.document["nodes"].as_array().unwrap();
        let sources: Vec<_> = nodes
            .iter()
            .filter(|n| {
                matches!(
                    n["kind"].as_str(),
                    Some("entryRegister" | "entryMemory" | "unknownSource")
                )
            })
            .collect();
        result["nodeCount"] = json!(nodes.len());
        result["sourceCount"] = json!(sources.len());
        result["sources"] = json!(sources.into_iter().take(64).collect::<Vec<_>>());
        result["guardCount"] = json!(self.document["guards"].as_array().unwrap().len());
        result["guards"] = json!(
            self.document["guards"]
                .as_array()
                .unwrap()
                .iter()
                .take(64)
                .collect::<Vec<_>>()
        );
        result
    }

    /// Produce executable UTF-8 Python without interpolating any recorded text as code.
    pub fn script(&self) -> Result<Vec<u8>, String> {
        let bytes = serde_json::to_vec(&self.document).map_err(|e| e.to_string())?;
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(TEMPLATE
            .replacen(
                "MODEL = {}",
                &format!("MODEL = json.loads(bytes.fromhex(\"{hex}\").decode(\"utf-8\"))"),
                1,
            )
            .into_bytes())
    }

    /// Independently bind evaluator reports to this model and its original execution evidence.
    pub fn validate_check(&self, report: &Value) -> Result<(), String> {
        if report["modelId"] != self.document["modelId"]
            || report["proofStatus"] != self.document["proofStatus"]
        {
            return Err("model check identity mismatch".into());
        }
        if let Some(error) = report.get("error") {
            if report["observationStatus"] != "failed" || !error["code"].is_string() {
                return Err("invalid model failure report".into());
            }
            if let Some(id) = error["nodeId"].as_str() {
                let node = self.document["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|n| n["id"] == id)
                    .ok_or("unknown mismatch node")?;
                for key in [
                    "executionId",
                    "sourceLine",
                    "absoluteAddress",
                    "instanceId",
                    "register",
                ] {
                    if error.get(key) != node.get(key) {
                        return Err("model mismatch evidence differs from formula".into());
                    }
                }
            }
        } else {
            let checked = self.document["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|n| {
                    matches!(
                        n["kind"].as_str(),
                        Some(
                            "producer"
                                | "entryDefinition"
                                | "entryRegister"
                                | "entryMemory"
                                | "memoryRead"
                                | "unknownSource"
                        )
                    ) && !n["value"].is_null()
                })
                .count();
            let observed = self.document["value"]
                .as_str()
                .unwrap_or("")
                .trim_start_matches("0x")
                .trim_start_matches('0');
            let output = report["output"].as_str().ok_or("model output missing")?;
            if self.document["formulaStatus"] != "complete"
                || !self.document["root"].is_string()
                || report["observationStatus"] != "matched"
                || !output.starts_with("0x")
                || report["checkedNodes"].as_u64() != Some(checked as u64)
                || output[2..].trim_start_matches('0') != observed
                || report["evaluatedNodes"].as_u64()
                    != Some(self.document["nodes"].as_array().unwrap().len() as u64)
                || report["guardCount"].as_u64()
                    != Some(self.document["guards"].as_array().unwrap().len() as u64)
            {
                return Err("model observed result/count mismatch".into());
            }
        }
        Ok(())
    }

    /// Create a new absolute destination and preserve existing user files on every failure.
    pub fn export(&self, path: &Path) -> Result<Value, String> {
        if !path.is_absolute() {
            return Err("model export requires an absolute new path".into());
        }
        let bytes = self.script()?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| format!("model export: {e}"))?;
        if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(format!("model export: {error}"));
        }
        let mut summary = self.summary();
        summary["path"] = json!(path);
        summary["bytes"] = json!(bytes.len());
        summary["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_cannot_certify_unknown_models_or_omit_observation_checks() {
        let source = json!({"id":"s","kind":"entryRegister","sourceId":"entry:x0","policy":"parameter",
            "bitWidth":8,"value":"0x1","inputs":[]});
        let model = PathModel::new(
            json!({"root":"s","value":"0x1","formulaStatus":"complete",
            "proofStatus":"notProven","nodes":[source],"guards":[]}),
            "parent",
        )
        .unwrap();
        let mut report = json!({"modelId":model.summary()["modelId"],"proofStatus":"notProven",
            "observationStatus":"matched","output":"0x1","evaluatedNodes":1,"checkedNodes":1,"guardCount":0});
        assert!(model.validate_check(&report).is_ok());
        report["checkedNodes"] = json!(0);
        assert!(
            model.validate_check(&report).is_err(),
            "every source observation must have been checked"
        );
        let unknown = PathModel::new(
            json!({"root":null,"value":null,"formulaStatus":"unavailable",
            "proofStatus":"notProven","nodes":[],"guards":[]}),
            "parent",
        )
        .unwrap();
        report["modelId"] = unknown.summary()["modelId"].clone();
        report["output"] = json!("0x");
        report["evaluatedNodes"] = json!(0);
        assert!(
            unknown.validate_check(&report).is_err(),
            "unknown target cannot certify agreement"
        );
    }
}
