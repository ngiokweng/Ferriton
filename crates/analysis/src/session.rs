//! Output-first coordination over the shared replay and dependency representation.

use crate::{MemoryRange, RunSettings, SliceLimits, TraceSource, wire};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Cursor, Read, Write},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// A register or memory selection immediately after one dynamic execution.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    /// Register alias and optional bit selection.
    Register {
        execution: String,
        register: String,
        offset: u32,
        width: Option<u32>,
    },
    /// Contiguous address-ordered bytes.
    Memory {
        execution: String,
        range: MemoryRange,
    },
}

/// Optional lower bound and a single cumulative budget for preparation and replay.
#[derive(Clone, Debug, Default)]
pub struct ExplainOptions {
    pub start_execution: Option<String>,
    pub limits: SliceLimits,
}

/// Immutable result with a compact explanation and expandable original evidence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnalysisArtifact {
    pub schema_version: u32,
    pub rows: Vec<Value>,
}

/// A synchronous, storage-independent analysis owner. Each request owns its replay context.
pub struct AnalysisSession<S: TraceSource> {
    source: S,
}

impl<S: TraceSource> AnalysisSession<S> {
    /// Bind immutable trace storage without creating an engine or choosing sources.
    pub fn new(source: S) -> Self {
        Self { source }
    }

    /// Explain an output by replaying its bounded producer interval and selecting dependencies.
    pub fn explain(
        &self,
        target: Target,
        options: ExplainOptions,
    ) -> Result<AnalysisArtifact, String> {
        self.explain_controlled(target, options, &AtomicBool::new(false))
    }

    /// Explain with cooperative cancellation under the same cumulative preparation deadline.
    pub fn explain_controlled(
        &self,
        target: Target,
        options: ExplainOptions,
        cancelled: &AtomicBool,
    ) -> Result<AnalysisArtifact, String> {
        options.limits.validate()?;
        let deadline = Instant::now() + Duration::from_millis(options.limits.millis);
        let execution = match &target {
            Target::Register { execution, .. } | Target::Memory { execution, .. } => execution,
        };
        let end = self.source.execution_position(execution)?;
        let start = match &options.start_execution {
            Some(id) => self.source.execution_position(id)?,
            None => end
                .saturating_add(1)
                .saturating_sub(options.limits.executions as usize),
        };
        let mut settings = RunSettings {
            end_execution_id: execution.clone(),
            target_id: Some(format!("output:{execution}")),
            limits: Some(options.limits.clone()),
            ..Default::default()
        };
        match target {
            Target::Register {
                register,
                offset,
                width,
                ..
            } => {
                settings.analysis_kind = Some("pathFormula".into());
                settings.target_register = Some(register);
                settings.target_bit_offset = Some(offset);
                settings.target_bit_width = width;
            }
            Target::Memory { range, .. } => {
                range.bounds()?;
                settings.analysis_kind = Some("pathFormula".into());
                settings.target_memory = Some(range);
            }
        }
        if options.start_execution.is_some() {
            return self.interval(start, end, &mut settings, cancelled, deadline);
        }
        let mut planner = crate::scope::ScopePlanner::new(
            end + 1,
            options.limits.executions as usize,
            options.limits.executions,
        )?;
        let mut retained = None;
        loop {
            let begin = end + 1 - planner.span();
            let first = self
                .source
                .read_records(begin, 1, options.limits.scratch_bytes as usize)?
                .pop()
                .ok_or("empty_interval")?;
            let interval = json!({"startExecutionId":first["executionId"],"endExecutionId":settings.end_execution_id,"count":planner.span()});
            settings.scope_context = Some(
                planner.context(
                    interval,
                    deadline
                        .saturating_duration_since(Instant::now())
                        .as_millis() as u64,
                    0,
                ),
            );
            let result = match self.interval(begin, end, &mut settings, cancelled, deadline) {
                Ok(result) => result,
                Err(error) => {
                    return match retained {
                        Some(mut prior) => {
                            let prior: &mut AnalysisArtifact = &mut prior;
                            prior.rows.last_mut().unwrap()["searchStop"] = json!(error);
                            Ok(prior.clone())
                        }
                        None => Err(error),
                    };
                }
            };
            if !planner.advance(result.summary(), result.summary()["inputVerified"] == true) {
                return Ok(result);
            }
            retained = Some(result);
        }
    }

    /// Compute source influence over an inclusive execution interval using the same replay effects.
    pub fn influence(
        &self,
        registers: Vec<String>,
        memory: Vec<String>,
        interval: (&str, &str),
        options: ExplainOptions,
    ) -> Result<AnalysisArtifact, String> {
        options.limits.validate()?;
        let deadline = Instant::now() + Duration::from_millis(options.limits.millis);
        let start = self.source.execution_position(interval.0)?;
        let end = self.source.execution_position(interval.1)?;
        let mut settings = RunSettings {
            analysis_kind: Some("influence".into()),
            source_execution_id: interval.0.into(),
            end_execution_id: interval.1.into(),
            registers,
            memory,
            limits: Some(options.limits),
            ..Default::default()
        };
        let mut artifact =
            self.interval(start, end, &mut settings, &AtomicBool::new(false), deadline)?;
        let influence = crate::graph::influence(
            &artifact.nodes(),
            &settings.registers,
            &settings.memory,
            deadline,
        )?;
        if let Some(summary) = artifact.rows.last_mut() {
            summary["influence"] = influence;
        }
        Ok(artifact)
    }

    fn interval(
        &self,
        mut start: usize,
        end: usize,
        settings: &mut RunSettings,
        cancelled: &AtomicBool,
        deadline: Instant,
    ) -> Result<AnalysisArtifact, String> {
        let limits = settings.limits.clone().unwrap_or_default();
        if start > end || end - start + 1 > limits.executions as usize {
            return Err("analysis_budget: interval exceeds execution allowance".into());
        }
        let mut header = self.source.header()?;
        let mut rows =
            self.source
                .read_records(start, end - start + 1, limits.scratch_bytes as usize)?;
        while rows.first().is_some_and(|row| row["type"] != "instruction") {
            rows.remove(0);
            start += 1;
        }
        let first = rows.first().ok_or("empty_interval")?;
        settings.source_execution_id = first["executionId"]
            .as_str()
            .ok_or("invalid_execution")?
            .into();
        // A restricted interval retains only actual before observations. Unobserved
        // entry cells remain absent and become local gaps when an instruction needs them.
        if start > 0 {
            let original_entry = header["startingState"]["originalEntryExecutionId"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    header["entryExecutionId"]
                        .as_str()
                        .unwrap_or_default()
                        .into()
                });
            let global_position = header["startingState"]["globalPosition"]
                .as_u64()
                .unwrap_or(0)
                .checked_add(start as u64)
                .ok_or("starting_state: global position overflow")?;
            header["entryRegisters"] = json!({});
            for transition in first["registerTransitions"]
                .as_array()
                .into_iter()
                .flatten()
            {
                if let Some(name) = transition["register"].as_str() {
                    header["entryRegisters"][name] = transition["before"].clone();
                }
            }
            header["startingState"] = json!({
                "mode":"recorded-pre-state", "memory":"recorded-reads",
                "exclusiveMonitor":"unknown", "flags":"native-from-interval",
                "globalPosition":global_position, "originalEntryExecutionId":original_entry,
                "unknownFlags":[]
            });
        }
        header["entryRegisters"]["pc"] = first["absoluteAddress"].clone();
        header["entryExecutionId"] = json!(settings.source_execution_id);
        header["endExecutionId"] = json!(settings.end_execution_id);
        let mut input = Vec::new();
        write_row(&mut input, &header)?;
        let mut instructions = 0;
        let mut last = Value::Null;
        for (sequence, row) in rows.iter_mut().enumerate() {
            control(cancelled, deadline)?;
            row["sequence"] = json!(sequence);
            if row["type"] == "instruction" {
                instructions += 1;
                last = row["executionId"].clone();
            }
            write_row(&mut input, row)?;
            if input.len() > limits.scratch_bytes as usize / 2 {
                return Err("analysis_budget: prepared input exceeds scratch allowance".into());
            }
        }
        let seal = json!({"type":"summary","recordCount":rows.len(),"instructionCount":instructions,"lastExecutionId":last,"sha256":format!("{:x}",Sha256::digest(&input))});
        write_row(&mut input, &seal)?;
        let mut output = Vec::new();
        crate::replay::run_stream(
            &mut Cursor::new(input),
            &mut output,
            settings,
            cancelled,
            deadline,
            &identity(),
            &|_| {},
        )?;
        let rows = output
            .split(|b| *b == b'\n')
            .filter(|line| !line.is_empty())
            .map(wire::decode)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(AnalysisArtifact {
            schema_version: 2,
            rows,
        })
    }
}

fn control(cancelled: &AtomicBool, deadline: Instant) -> Result<(), String> {
    if cancelled.load(Ordering::Acquire) {
        Err("cancelled: analysis cancelled".into())
    } else if Instant::now() >= deadline {
        Err("deadline: cumulative analysis allowance exhausted".into())
    } else {
        Ok(())
    }
}
fn write_row(output: &mut impl Write, row: &Value) -> Result<(), String> {
    serde_json::to_writer(&mut *output, row).map_err(|e| e.to_string())?;
    output.write_all(b"\n").map_err(|e| e.to_string())
}
fn identity() -> Value {
    json!({"runtime":{"execution":"rustCore","engine":"ferriton","ferritonVersion":env!("CARGO_PKG_VERSION"),"sourceRevision":"ferriton-analysis-v2","memoryModel":crate::MEMORY_MODEL,"coreSha256":"ferriton-analysis-v2"},"runnerSha256":"ferriton-analysis-v2"})
}

impl AnalysisArtifact {
    /// Return completion, observations and semantic limits separately.
    pub fn summary(&self) -> &Value {
        self.rows.last().unwrap_or(&Value::Null)
    }
    /// Return the shared dependency graph in stable producer order.
    pub fn nodes(&self) -> Vec<Value> {
        self.rows
            .iter()
            .flat_map(|row| row["nodes"].as_array().into_iter().flatten().cloned())
            .collect()
    }
    /// Present a compact deterministic expression with execution-linked intermediate steps.
    pub fn explanation(&self) -> Value {
        let graph = if self.summary()["formula"].is_object() {
            &self.summary()["formula"]
        } else {
            &self.summary()["slice"]
        };
        crate::presentation::explain(&self.nodes(), graph)
    }
    fn guards(&self, field: &str) -> Vec<Value> {
        self.rows
            .iter()
            .filter(|row| row["type"] != "summary")
            .flat_map(|row| row[field].as_array().into_iter().flatten().cloned())
            .collect()
    }
    /// Export the selected graph, observations and all guards for independent model checks.
    pub fn model(&self) -> Value {
        let formula = &self.summary()["formula"];
        let selected = formula["nodeIds"].as_array().cloned().unwrap_or_default();
        let nodes = self
            .nodes()
            .into_iter()
            .filter(|node| selected.contains(&node["id"]) && node["kind"] != "recordedBranch")
            .collect::<Vec<_>>();
        let guards = self
            .guards("conditions")
            .into_iter()
            .chain(self.guards("addressGuards"))
            .collect::<Vec<_>>();
        json!({"schemaVersion":2,"modelId":formula["graphSha256"],"formulaStatus":formula["formulaStatus"],"closure":formula["closure"],"proofStatus":"notProven","root":formula["root"],"value":formula["value"],"nodes":nodes,"guards":guards})
    }
    /// Check observations using Ferriton's typed evaluator without executing exported code.
    pub fn check(&self) -> Result<Value, String> {
        crate::check_model(
            &self.model(),
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(30),
        )
    }
    /// Solve immutable conditions while retaining branch and address guards.
    pub fn solve(&self, options: crate::SolvingOptions) -> Result<Value, String> {
        self.derive(
            "solve",
            serde_json::to_value(options).map_err(|e| e.to_string())?,
        )
    }
    /// Prove a deterministic simplification in the original guarded environment.
    pub fn simplify(&self, options: crate::SimplificationOptions) -> Result<Value, String> {
        self.derive(
            "simplify",
            serde_json::to_value(options).map_err(|e| e.to_string())?,
        )
    }
    /// Search for and validate an equivalent expression in the original environment.
    pub fn synthesize(&self, options: crate::SynthesisOptions) -> Result<Value, String> {
        self.derive(
            "synthesize",
            serde_json::to_value(options).map_err(|e| e.to_string())?,
        )
    }
    fn derive(&self, operation: &str, mut options: Value) -> Result<Value, String> {
        if self.summary()["formula"]["unknownSourceCount"]
            .as_u64()
            .unwrap_or(0)
            > 0
        {
            return Ok(
                json!({"solverState":"UNKNOWN","reason":"necessary unknown effects lack a complete model"}),
            );
        }
        options["parentGraphSha256"] = self.summary()["formula"]["graphSha256"].clone();
        let doc = json!({"schemaVersion":1,"formula":self.summary()["formula"],"nodes":self.nodes(),"conditions":self.guards("conditions"),"addressGuards":self.guards("addressGuards"),"options":options});
        crate::symbolic::derive_saved(
            &doc,
            operation,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(30),
        )
    }
    /// Save a sealed artifact. Persisted results are independent of trace storage lifetimes.
    pub fn save(&self, output: &mut impl Write) -> Result<(), String> {
        let payload = serde_json::to_value(self).map_err(|e| e.to_string())?;
        serde_json::to_writer(output,&json!({"format":"ferriton-analysis-artifact","schemaVersion":2,"sha256":wire::settings_digest(&payload),"payload":payload})).map_err(|e|e.to_string())
    }
    /// Reopen a bounded sealed artifact; obsolete versions require rebuilding from the trace.
    pub fn open(input: &mut impl Read) -> Result<Self, String> {
        let mut bytes = Vec::new();
        input
            .take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("artifact_budget".into());
        }
        let doc = wire::decode(&bytes)?;
        if doc["format"] != "ferriton-analysis-artifact" || doc["schemaVersion"] != 2 {
            return Err("schema_version: rebuild obsolete analysis from the original trace".into());
        }
        if doc["sha256"] != wire::settings_digest(&doc["payload"]) {
            return Err("artifact_corrupt: digest mismatch".into());
        }
        let result: Self =
            serde_json::from_value(doc["payload"].clone()).map_err(|e| e.to_string())?;
        if result.schema_version != 2
            || result.rows.first().is_none_or(|row| {
                row["format"] != "ferriton-analysis-result" || row["schemaVersion"] != 2
            })
            || result
                .rows
                .last()
                .is_none_or(|row| row["type"] != "summary")
        {
            return Err("artifact_corrupt: incomplete result".into());
        }
        let nodes = result.nodes();
        crate::graph::validate(&nodes)?;
        let header = &result.rows[0];
        if header["settingsSha256"] != wire::settings_digest(&header["settings"]) {
            return Err("artifact_corrupt: request identity mismatch".into());
        }
        let conditions = result.guards("conditions");
        let addresses = result.guards("addressGuards");
        let summary = result.summary();
        let graph = if summary["formula"].is_object() {
            &summary["formula"]
        } else {
            &summary["slice"]
        };
        if graph.is_object() {
            if graph["graphSha256"] != wire::settings_digest(&json!(nodes))
                || graph["nodeCount"].as_u64() != Some(nodes.len() as u64)
            {
                return Err("artifact_corrupt: graph identity mismatch".into());
            }
            let selected = crate::graph::select(
                &nodes,
                graph["root"].as_str(),
                &conditions,
                &addresses,
                summary["formula"].is_object(),
            )?;
            let claimed = graph["nodeIds"]
                .as_array()
                .ok_or("artifact_corrupt: missing selection")?
                .iter()
                .map(|id| id.as_str().ok_or("artifact_corrupt: invalid selection"))
                .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
            if claimed.len() != graph["nodeIds"].as_array().unwrap().len()
                || claimed != selected.keys().map(String::as_str).collect()
            {
                return Err("artifact_corrupt: dependency selection mismatch".into());
            }
        }
        if summary["formula"].is_object() {
            let mut roots = std::collections::HashSet::new();
            for guard in conditions.iter().chain(addresses.iter()) {
                let root = guard["root"]
                    .as_str()
                    .ok_or("artifact_corrupt: invalid guard")?;
                let node = nodes
                    .iter()
                    .find(|node| node["id"] == root)
                    .ok_or("artifact_corrupt: missing guard")?;
                if !roots.insert(root)
                    || node["conditionKind"] != guard["kind"]
                    || guard["observed"] != true
                    || ["executionId", "sourceLine", "absoluteAddress"]
                        .iter()
                        .any(|field| node[*field] != guard[*field])
                {
                    return Err("artifact_corrupt: guard evidence mismatch".into());
                }
            }
            if nodes.iter().any(|node| {
                node["conditionKind"].is_string() && !roots.contains(node["id"].as_str().unwrap())
            }) {
                return Err("artifact_corrupt: omitted guard evidence".into());
            }
            for node in nodes
                .iter()
                .filter(|node| node["provenance"]["kind"] == "OpaqueCall")
            {
                if node["policy"] != "frozen"
                    || !node["value"].is_string()
                    || !summary["opaqueCalls"].as_array().is_some_and(|calls| {
                        calls
                            .iter()
                            .any(|call| call["event"] == node["provenance"]["boundary"])
                    })
                {
                    return Err(
                        "artifact_corrupt: external source differs from call receipt".into(),
                    );
                }
            }
            if graph["conditionCount"].as_u64() != Some(conditions.len() as u64)
                || graph["addressGuardCount"].as_u64().unwrap_or(0) != addresses.len() as u64
            {
                return Err("artifact_corrupt: incomplete guards".into());
            }
            let validation = crate::validation::ValidationContext::new(
                &nodes,
                &conditions,
                &addresses,
                &header["settings"],
            )?;
            validation.validate_observed_computation(graph)?;
            validation.validate_solving(summary)?;
        }
        Ok(result)
    }
}
