//! Semantic verification shared by streaming hosts and standalone artifacts.
use crate::{bitvector, wire::canonical_id};
use serde_json::{Value, json};
use std::collections::HashMap;
const ORIGINAL_SOURCE_LIMIT: usize = 256;
fn unsigned(text: &str) -> Result<u128, String> {
    u128::try_from(bitvector::number(&json!(text), 128)?).map_err(|e| e.to_string())
}
/// An immutable, validated graph and its original request and guards.
pub struct ValidationContext<'a> {
    graph: &'a [Value],
    graph_ids: HashMap<String, usize>,
    formula_conditions: &'a [Value],
    address_guards: &'a [Value],
    settings: &'a Value,
}
impl<'a> ValidationContext<'a> {
    /// Check topology and widths before accepting derived solver/model claims.
    pub fn new(
        graph: &'a [Value],
        conditions: &'a [Value],
        addresses: &'a [Value],
        settings: &'a Value,
    ) -> Result<Self, String> {
        crate::graph::validate(graph)?;
        Ok(Self {
            graph,
            graph_ids: graph
                .iter()
                .enumerate()
                .map(|(i, n)| (n["id"].as_str().unwrap().to_owned(), i))
                .collect(),
            formula_conditions: conditions,
            address_guards: addresses,
            settings,
        })
    }
    fn branch_condition(&self, id: &str) -> Result<Value, String> {
        canonical_id(&json!(id))?;
        self.formula_conditions
            .iter()
            .find(|c| c["executionId"] == id && c["conditional"] == true)
            .cloned()
            .ok_or("invalid branch selection".into())
    }
    /// Validate recorded observations and claims against the immutable typed environment.
    pub fn validate_observed_computation(&self, formula: &Value) -> Result<(), String> {
        let mut known = std::collections::HashSet::new();
        let nodes = self
            .graph
            .iter()
            .filter(|n| {
                // Unknown dependencies exclude only their descendants; partial artifacts still
                // validate every computable producer without inventing a value for the frontier.
                let computable = (matches!(
                    n["kind"].as_str(),
                    Some(
                        "entryRegister"
                            | "entryMemory"
                            | "constant"
                            | "operation"
                            | "producer"
                            | "entryDefinition"
                            | "memoryRead"
                            | "modeledDefinition"
                    )
                ) || n["kind"] == "unknownSource"
                    && n["provenance"]["kind"] == "OpaqueCall"
                    && n["policy"] == "frozen"
                    && n["value"].is_string())
                    && n["inputs"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|input| known.contains(input.as_str().unwrap()));
                if computable {
                    known.insert(n["id"].as_str().unwrap());
                }
                computable
            })
            .cloned()
            .collect::<Vec<_>>();
        let observed = nodes
            .iter()
            .filter_map(|n| {
                n["sourceId"]
                    .as_str()
                    .map(|key| (key.to_owned(), n["value"].clone()))
            })
            .collect::<serde_json::Map<_, _>>();
        let values = bitvector::evaluate(&nodes, &observed)?;
        for node in &nodes {
            if matches!(
                node["kind"].as_str(),
                Some("producer" | "entryDefinition" | "memoryRead" | "modeledDefinition")
            ) && node["value"].is_string()
                && values[node["id"].as_str().unwrap()]
                    != bitvector::number(&node["value"], node["bitWidth"].as_u64().unwrap())?
            {
                return Err(format!(
                    "observed computation mismatch at {} execution {}: expected {}, actual 0x{:x}",
                    node["id"],
                    node["executionId"],
                    node["value"],
                    values[node["id"].as_str().unwrap()]
                ));
            }
        }
        if let Some(actual) = formula["root"].as_str().and_then(|key| values.get(key))
            && formula["value"].is_string()
            && *actual
                != bitvector::number(
                    &formula["value"],
                    self.graph[self.graph_ids[formula["root"].as_str().unwrap()]]["bitWidth"]
                        .as_u64()
                        .unwrap(),
                )?
        {
            return Err("observed computation differs from target".into());
        }
        if self
            .formula_conditions
            .iter()
            .chain(self.address_guards.iter())
            .any(|guard| {
                values
                    .get(guard["root"].as_str().unwrap())
                    .is_some_and(|value| *value != num_bigint::BigUint::from(1u8))
            })
        {
            return Err("observed computation violates recorded guard".into());
        }
        Ok(())
    }

    /// Validate recorded observations and claims against the immutable typed environment.
    pub fn validate_solving(&self, row: &Value) -> Result<(), String> {
        let options = &self.settings["solving"];
        let result = &row["solving"];
        if options.is_null() {
            return if result.is_null() {
                Ok(())
            } else {
                Err("unexpected solving result".into())
            };
        }
        if row["status"] != "completed" && result.is_null() {
            return Ok(());
        }
        if options["branch"].is_object() {
            return self.validate_branch_solving(row);
        }
        let formula = &row["formula"];
        let mut sources = self
            .graph
            .iter()
            .filter(|n| {
                formula["nodeIds"]
                    .as_array()
                    .is_some_and(|ids| ids.contains(&n["id"]))
                    && (matches!(n["kind"].as_str(), Some("entryRegister" | "entryMemory"))
                        || n["provenance"]["kind"] == "OpaqueCall")
            })
            .cloned()
            .collect::<Vec<_>>();
        sources.sort_by_key(|n| n["id"].as_str().unwrap().to_owned());
        let width = self
            .graph_ids
            .get(formula["root"].as_str().unwrap_or(""))
            .map(|i| self.graph[*i]["bitWidth"].clone())
            .unwrap_or(Value::Null);
        if result["schemaVersion"] != 1
            || result["kind"] != "outputSolving"
            || row["status"] != "completed"
            || formula["formulaStatus"] != "complete"
            || result["parentRunId"] != options["parentRunId"]
            || result["parentGraphSha256"] != options["parentGraphSha256"]
            || result["parentGraphSha256"] != formula["graphSha256"]
            || result["originalRoot"] != formula["root"]
            || result["bitWidth"] != width
            || result["sources"] != json!(sources)
            || sources.len() > ORIGINAL_SOURCE_LIMIT
            || result["conditions"] != formula["conditions"]
            || result["conditionCount"] != formula["conditionCount"]
            || result["requestedConditions"] != options["conditions"]
            || result["solverMillis"] != options["solverMillis"]
            || result["solvingMillis"].as_u64().is_none()
            || result["limitations"]
                != json!(["conditionalOnRecordedEnvironment", "recordedPathOnly"])
        {
            return Err("solving parent/environment/conditions mismatch".into());
        }
        let assumption = result["assumptionState"].as_str().unwrap_or("");
        let query = result["queryState"].as_str().unwrap_or("");
        let unknown = |s: &str| ["TIMEOUT", "UNKNOWN", "OUTOFMEM"].contains(&s);
        let proof = match (assumption, query) {
            ("SAT", "SAT") => "modelValidated",
            ("SAT", "UNSAT") => "unsatisfiableConditions",
            ("UNSAT", "NOT_RUN") => "unsatisfiableAssumptions",
            (a, "NOT_RUN") if unknown(a) => "inconclusive",
            ("SAT", q) if unknown(q) => "inconclusive",
            _ => return Err("invalid explicit solving states".into()),
        };
        if result["proofStatus"] != proof
            || result["solverState"]
                != if query == "NOT_RUN" {
                    assumption
                } else {
                    query
                }
            || (proof != "modelValidated" && !result["model"].is_null())
        {
            return Err("solving proof does not follow explicit solver states".into());
        }
        let conditions: Vec<crate::request::SolvingCondition> =
            serde_json::from_value(options["conditions"].clone()).map_err(|e| e.to_string())?;
        if proof == "modelValidated" {
            let model = &result["model"];
            let assignments = model["assignments"]
                .as_object()
                .ok_or("missing solving assignments")?;
            let number = |value: &Value, bits: u64| -> Result<u128, String> {
                let number = unsigned(value.as_str().ok_or("model values must be exact text")?)?;
                if bits < 128 && number >> bits != 0 {
                    return Err("model exceeds bit width".into());
                }
                Ok(number)
            };
            let output = number(&model["outputValue"], width.as_u64().unwrap())?;
            if assignments.len() != sources.len()
                || model["guardsSatisfied"] != true
                || model["conditionsSatisfied"] != true
            {
                return Err("model does not retain checked conditions".into());
            }
            for source in &sources {
                let key = source["sourceId"].as_str().unwrap();
                let value = number(
                    assignments.get(key).ok_or("model omits source")?,
                    source["bitWidth"].as_u64().unwrap(),
                )?;
                if source["policy"] == "frozen"
                    && value != number(&source["value"], source["bitWidth"].as_u64().unwrap())?
                {
                    return Err("model violates frozen source".into());
                }
            }
            for condition in conditions {
                let value = match &condition.subject {
                    crate::request::SolvingSubject::Formula => output,
                    crate::request::SolvingSubject::Source { source_id } => number(
                        assignments
                            .get(source_id)
                            .ok_or("condition source is absent")?,
                        condition.bit_width as u64,
                    )?,
                };
                if !condition.satisfied(value)? {
                    return Err("model violates requested condition".into());
                }
            }
            let selected = formula["nodeIds"]
                .as_array()
                .unwrap()
                .iter()
                .map(|id| id.as_str().unwrap())
                .collect::<std::collections::HashSet<_>>();
            let nodes = self
                .graph
                .iter()
                .filter(|n| selected.contains(n["id"].as_str().unwrap()))
                .cloned()
                .collect::<Vec<_>>();
            let values = bitvector::evaluate(&nodes, assignments)?;
            if values.get(formula["root"].as_str().unwrap())
                != Some(&num_bigint::BigUint::from(output))
                || self
                    .formula_conditions
                    .iter()
                    .chain(self.address_guards.iter())
                    .any(|c| {
                        values.get(c["root"].as_str().unwrap())
                            != Some(&num_bigint::BigUint::from(1u8))
                    })
            {
                return Err("SAT model does not substitute into original formula/guards".into());
            }
        }
        Ok(())
    }

    /// Validate recorded observations and claims against the immutable typed environment.
    pub fn validate_branch_solving(&self, row: &Value) -> Result<(), String> {
        let options = &self.settings["solving"];
        let result = &row["solving"];
        let formula = &row["formula"];
        let selected = self.branch_condition(
            options["branch"]["executionId"]
                .as_str()
                .ok_or("invalid branch identity")?,
        )?;
        // Graph insertion order follows exported global execution order, never numeric IDs.
        let position = self.graph_ids[selected["root"].as_str().unwrap()];
        let earlier = |c: &&Value| self.graph_ids[c["root"].as_str().unwrap()] < position;
        let prefix = self
            .formula_conditions
            .iter()
            .filter(earlier)
            .cloned()
            .collect::<Vec<_>>();
        let addresses = self
            .address_guards
            .iter()
            .filter(earlier)
            .cloned()
            .collect::<Vec<_>>();
        let excluded = self
            .formula_conditions
            .iter()
            .filter(|c| !earlier(c))
            .cloned()
            .collect::<Vec<_>>();
        let mut branch = selected.clone();
        branch["recordedTaken"] = selected["taken"].clone();
        branch["requestedTaken"] = options["branch"]["taken"].clone();
        let selected_ids = formula["nodeIds"]
            .as_array()
            .ok_or("missing original selection")?
            .iter()
            .filter_map(Value::as_str)
            .collect::<std::collections::HashSet<_>>();
        let mut sources = self
            .graph
            .iter()
            .filter(|n| {
                selected_ids.contains(n["id"].as_str().unwrap())
                    && (matches!(n["kind"].as_str(), Some("entryRegister" | "entryMemory"))
                        || n["provenance"]["kind"] == "OpaqueCall")
            })
            .cloned()
            .collect::<Vec<_>>();
        sources.sort_by_key(|n| n["id"].as_str().unwrap().to_owned());
        if result["schemaVersion"] != 1
            || result["kind"] != "branchSolving"
            || row["status"] != "completed"
            || formula["formulaStatus"] != "complete"
            || result["parentRunId"] != options["parentRunId"]
            || result["parentGraphSha256"] != options["parentGraphSha256"]
            || result["parentGraphSha256"] != formula["graphSha256"]
            || result["originalRoot"] != formula["root"]
            || result["bitWidth"] != 1
            || result["sources"] != json!(sources)
            || sources.len() > ORIGINAL_SOURCE_LIMIT
            || result["conditions"] != formula["conditions"]
            || result["conditionCount"] != formula["conditionCount"]
            || result["requestedConditions"] != options["conditions"]
            || result["branch"] != branch
            || result["prefixConditions"] != json!(prefix.iter().take(64).collect::<Vec<_>>())
            || result["prefixConditionCount"] != prefix.len()
            || result["prefixAddressGuards"] != json!(addresses.iter().take(64).collect::<Vec<_>>())
            || result["prefixAddressGuardCount"] != addresses.len()
            || result["excludedConditions"] != json!(excluded.iter().take(64).collect::<Vec<_>>())
            || result["excludedConditionCount"] != excluded.len()
            || result["excludedAddressGuardCount"] != self.address_guards.len() - addresses.len()
            || result["newPathValidated"] != false
            || result["solverMillis"] != options["solverMillis"]
            || result["solvingMillis"].as_u64().is_none()
            || result["limitations"]
                != json!([
                    "conditionalOnRecordedPrefix",
                    "unexecutedPathUnknown",
                    "suffixEffectsExcluded"
                ])
        {
            return Err("branch solving prefix/environment mismatch".into());
        }
        let assumption = result["assumptionState"].as_str().unwrap_or("");
        let query = result["queryState"].as_str().unwrap_or("");
        let unknown = |s: &str| ["TIMEOUT", "UNKNOWN", "OUTOFMEM"].contains(&s);
        let proof = match (assumption, query) {
            ("SAT", "SAT") => "modelValidated",
            ("SAT", "UNSAT") => "unsatisfiableConditions",
            ("UNSAT", "NOT_RUN") => "unsatisfiableAssumptions",
            (a, "NOT_RUN") if unknown(a) => "inconclusive",
            ("SAT", q) if unknown(q) => "inconclusive",
            _ => return Err("invalid branch solver states".into()),
        };
        if result["proofStatus"] != proof
            || result["solverState"]
                != if query == "NOT_RUN" {
                    assumption
                } else {
                    query
                }
            || proof != "modelValidated" && !result["model"].is_null()
        {
            return Err("branch solver proof promotion".into());
        }
        if proof == "modelValidated" {
            let model = &result["model"];
            let assignments = model["assignments"]
                .as_object()
                .ok_or("missing branch assignments")?;
            if assignments.len() != sources.len()
                || !model["outputValue"].is_null()
                || model["guardsSatisfied"] != true
                || model["conditionsSatisfied"] != true
                || model["branchSatisfied"] != true
            {
                return Err("invalid branch model claims".into());
            }
            for source in &sources {
                let value = assignments
                    .get(source["sourceId"].as_str().unwrap())
                    .and_then(Value::as_str)
                    .ok_or("missing branch source")?;
                let number = unsigned(value)?;
                let width = source["bitWidth"].as_u64().unwrap();
                if width > 128
                    || width < 128 && number >> width != 0
                    || source["policy"] == "frozen"
                        && number != unsigned(source["value"].as_str().unwrap())?
                {
                    return Err("branch assignment violates source policy/width".into());
                }
            }
            let constraints: Vec<crate::request::SolvingCondition> =
                serde_json::from_value(options["conditions"].clone()).map_err(|e| e.to_string())?;
            for condition in constraints {
                let crate::request::SolvingSubject::Source { source_id } = &condition.subject
                else {
                    return Err("branch query cannot constrain suffix output".into());
                };
                if sources
                    .iter()
                    .find(|n| n["sourceId"] == source_id.as_str())
                    .and_then(|n| n["bitWidth"].as_u64())
                    != Some(condition.bit_width as u64)
                    || !condition.satisfied(unsigned(
                        assignments
                            .get(source_id)
                            .and_then(Value::as_str)
                            .ok_or("missing prefix source")?,
                    )?)?
                {
                    return Err("branch model violates source condition".into());
                }
            }
            let mut required = std::collections::HashSet::new();
            let mut todo = prefix
                .iter()
                .chain(addresses.iter())
                .chain(std::iter::once(&selected))
                .map(|c| c["root"].as_str().unwrap())
                .collect::<Vec<_>>();
            while let Some(id) = todo.pop() {
                if required.insert(id) {
                    todo.extend(
                        self.graph[self.graph_ids[id]]["inputs"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|v| v.as_str().unwrap()),
                    );
                }
            }
            let nodes = self
                .graph
                .iter()
                .filter(|n| required.contains(n["id"].as_str().unwrap()))
                .cloned()
                .collect::<Vec<_>>();
            let values = bitvector::evaluate(&nodes, assignments)?;
            let one = num_bigint::BigUint::from(1u8);
            let zero = num_bigint::BigUint::from(0u8);
            let recorded = selected["taken"] == options["branch"]["taken"];
            if values.get(selected["root"].as_str().unwrap())
                != Some(if recorded { &one } else { &zero })
                || model["recordedPredicateValue"] != recorded
                || prefix
                    .iter()
                    .chain(addresses.iter())
                    .any(|c| values.get(c["root"].as_str().unwrap()) != Some(&one))
            {
                return Err("SAT model does not substitute into branch/prefix guards".into());
            }
        }
        Ok(())
    }

    /// Validate recorded observations and claims against the immutable typed environment.
    pub fn validate_expression(&self, row: &Value, key: &str, kind: &str) -> Result<(), String> {
        let options = &self.settings[key];
        let proof = &row[key];
        if options.is_null() {
            return if proof.is_null() {
                Ok(())
            } else {
                Err("unexpected simplification result".into())
            };
        }
        if row["status"] != "completed" && proof.is_null() {
            return Ok(());
        }
        let formula = &row["formula"];
        let mut sources = self
            .graph
            .iter()
            .filter(|n| {
                formula["nodeIds"]
                    .as_array()
                    .is_some_and(|ids| ids.contains(&n["id"]))
                    && (matches!(n["kind"].as_str(), Some("entryRegister" | "entryMemory"))
                        || n["provenance"]["kind"] == "OpaqueCall")
            })
            .cloned()
            .collect::<Vec<_>>();
        sources.sort_by_key(|n| n["id"].as_str().unwrap().to_owned());
        let width = self
            .graph_ids
            .get(formula["root"].as_str().unwrap_or(""))
            .map(|i| self.graph[*i]["bitWidth"].clone())
            .unwrap_or(Value::Null);
        if proof["schemaVersion"] != 1
            || proof["kind"] != kind
            || (key == "simplification" && row["status"] != "completed")
            || formula["formulaStatus"] != "complete"
            || proof["parentRunId"] != options["parentRunId"]
            || proof["parentGraphSha256"] != options["parentGraphSha256"]
            || proof["parentGraphSha256"] != formula["graphSha256"]
            || proof["originalRoot"] != formula["root"]
            || proof["bitWidth"] != width
            || proof["sources"] != json!(sources)
            || sources.len() > ORIGINAL_SOURCE_LIMIT
            || proof["conditions"] != formula["conditions"]
            || proof["conditionCount"] != formula["conditionCount"]
            || proof["assumptions"] != options["assumptions"]
            || proof["solverMillis"] != options["solverMillis"]
            || proof["solvingMillis"].as_u64().is_none()
            || !["matched", "different", "unavailable"]
                .contains(&proof["observationStatus"].as_str().unwrap_or(""))
        {
            return Err("simplification parent/environment/observation mismatch".into());
        }
        for (key, value) in options["assumptions"]
            .as_object()
            .ok_or("missing proof assumptions")?
        {
            let source = sources
                .iter()
                .find(|n| n["sourceId"] == key.as_str())
                .ok_or("proof assumption changes source identity")?;
            bitvector::number(value, source["bitWidth"].as_u64().unwrap())?;
        }
        if key == "synthesis" {
            if proof["searchMillis"] != options["searchMillis"]
                || proof["searchElapsedMillis"].as_u64().is_none()
            {
                return Err("synthesis search budget/time mismatch".into());
            }
            if ["candidate", "noCandidate"].contains(&proof["searchStatus"].as_str().unwrap_or(""))
                && proof["searchElapsedMillis"].as_u64().unwrap()
                    > options["searchMillis"].as_u64().unwrap_or(0)
            {
                return Err("synthesis search exceeded its budget".into());
            }
            if proof["searchStatus"] != "candidate" {
                let valid = match proof["searchStatus"].as_str() {
                    Some("noCandidate") => row["status"] == "completed",
                    Some("budget") => {
                        row["status"] == "stopped"
                            && row["diagnostic"]["code"] == "synthesis_budget"
                    }
                    Some("timeout") => {
                        row["status"] == "stopped"
                            && row["diagnostic"]["code"] == "synthesis_timeout"
                    }
                    Some("error") => row["status"] == "error",
                    _ => false,
                };
                if !valid
                    || !proof["candidate"].is_null()
                    || proof["proofStatus"] != "inconclusive"
                    || proof["assumptionState"] != "NOT_RUN"
                    || proof["differenceState"] != "NOT_RUN"
                    || proof["observationStatus"] != "unavailable"
                    || !proof["counterexample"].is_null()
                    || proof["solvingMillis"] != 0
                {
                    return Err("synthesis without candidate cannot claim a proof".into());
                }
                return Ok(());
            }
        }
        if row["status"] != "completed"
            || !["matched", "different"]
                .contains(&proof["observationStatus"].as_str().unwrap_or(""))
        {
            return Err("candidate proof requires completed replay and observation".into());
        }
        let assumption = proof["assumptionState"].as_str().unwrap_or("");
        let difference = proof["differenceState"].as_str().unwrap_or("");
        let unknown = |s: &str| ["TIMEOUT", "UNKNOWN", "OUTOFMEM"].contains(&s);
        let expected = match (assumption, difference) {
            ("SAT", "UNSAT") => "provenEquivalent",
            ("SAT", "SAT") => "counterexample",
            ("UNSAT", "NOT_RUN") => "unsatisfiableAssumptions",
            (a, "NOT_RUN") if unknown(a) => "inconclusive",
            ("SAT", d) if unknown(d) => "inconclusive",
            _ => return Err("invalid simplification solver states".into()),
        };
        if proof["proofStatus"] != expected
            || (expected != "counterexample" && !proof["counterexample"].is_null())
        {
            return Err("simplification proof does not follow explicit solver states".into());
        }
        let nodes = proof["candidate"]["nodes"]
            .as_array()
            .filter(|n| {
                !n.is_empty() && n.len() <= options["candidateNodes"].as_u64().unwrap_or(0) as usize
            })
            .ok_or("invalid bounded simplification candidate")?;
        if serde_json::to_vec(nodes).map_err(|e| e.to_string())?.len() > 65536 {
            return Err("candidate exceeds byte budget".into());
        }
        let mut ids = HashMap::new();
        for (index, node) in nodes.iter().enumerate() {
            let id = node["id"]
                .as_str()
                .filter(|id| !id.is_empty() && id.len() <= 32)
                .ok_or("invalid candidate identity")?;
            let inputs = node["inputs"]
                .as_array()
                .filter(|v| v.len() <= 128)
                .ok_or("invalid candidate inputs")?;
            let widths = inputs
                .iter()
                .map(|id| {
                    id.as_str()
                        .and_then(|id| ids.get(id))
                        .map(|i: &usize| nodes[*i]["bitWidth"].as_u64().unwrap())
                        .ok_or("dangling/forward candidate reference")
                })
                .collect::<Result<Vec<_>, _>>()?;
            if !node["bitWidth"].as_u64().is_some_and(|w| w <= 512) || ids.contains_key(id) {
                return Err("invalid candidate width/duplicate identity".into());
            }
            match node["kind"].as_str() {
                Some("entryRegister" | "entryMemory" | "unknownSource")
                    if sources.contains(node) => {}
                Some("constant")
                    if inputs.is_empty()
                        && node["value"].as_str().is_some_and(|v| {
                            !v.is_empty() && v.len() <= 155 && v.bytes().all(|d| d.is_ascii_digit())
                        }) => {}
                Some("operation") => (),
                _ => return Err("candidate changes source identity or node kind".into()),
            }
            crate::graph::validate_node(node, &widths, nodes, &ids)?;
            ids.insert(id.to_string(), index);
        }
        let root = proof["candidate"]["root"]
            .as_str()
            .and_then(|id| ids.get(id))
            .ok_or("dangling candidate root")?;
        let origin = match (
            key,
            options["backend"].as_str(),
            options["candidateValue"].is_string(),
        ) {
            ("simplification", Some("llvm"), false) => "llvmOptimizer",
            ("simplification", None | Some("native"), false) => "nativeSimplify",
            ("synthesis", None, false) => "nativeSynthesis",
            (_, None | Some("native"), true) => "constantProposal",
            _ => return Err("invalid candidate backend".into()),
        };
        if nodes[*root]["bitWidth"] != width || proof["candidate"]["origin"] != origin {
            return Err("candidate root width/origin mismatch".into());
        }
        let selected = formula["nodeIds"].as_array().unwrap();
        let original = self
            .graph
            .iter()
            .filter(|n| selected.contains(&n["id"]))
            .cloned()
            .collect::<Vec<_>>();
        let observed = original
            .iter()
            .filter_map(|n| {
                n["sourceId"]
                    .as_str()
                    .map(|key| (key.to_owned(), n["value"].clone()))
            })
            .collect::<serde_json::Map<_, _>>();
        let original_values = bitvector::evaluate(&original, &observed)?;
        let candidate_values = bitvector::evaluate(nodes, &observed)?;
        if options["candidateValue"].is_string()
            && (nodes[*root]["kind"] != "constant"
                || candidate_values.get(proof["candidate"]["root"].as_str().unwrap())
                    != Some(&bitvector::number(
                        &options["candidateValue"],
                        width.as_u64().unwrap(),
                    )?))
        {
            return Err("constant candidate differs from requested proposal".into());
        }
        let agrees = original_values.get(formula["root"].as_str().unwrap())
            == candidate_values.get(proof["candidate"]["root"].as_str().unwrap());
        let applicable = self
            .formula_conditions
            .iter()
            .chain(self.address_guards.iter())
            .all(|c| {
                original_values.get(c["root"].as_str().unwrap())
                    == Some(&num_bigint::BigUint::from(1u8))
            })
            && options["assumptions"]
                .as_object()
                .ok_or("invalid proof assumptions")?
                .iter()
                .all(|(key, value)| {
                    observed
                        .get(key)
                        .and_then(Value::as_str)
                        .and_then(|s| unsigned(s).ok())
                        == value.as_str().and_then(|s| unsigned(s).ok())
                });
        if proof["observationStatus"] != if agrees { "matched" } else { "different" }
            || expected == "provenEquivalent" && applicable && !agrees
        {
            return Err("candidate observation/equivalence contradicts typed computation".into());
        }
        if expected == "counterexample" {
            let model = &proof["counterexample"];
            let assignments = model["assignments"]
                .as_object()
                .ok_or("missing counterexample assignments")?;
            let number = bitvector::number;
            if assignments.len() != sources.len()
                || model["guardsSatisfied"] != true
                || number(&model["originalValue"], width.as_u64().unwrap())?
                    == number(&model["candidateValue"], width.as_u64().unwrap())?
            {
                return Err("counterexample does not witness a difference".into());
            }
            for source in &sources {
                let key = source["sourceId"].as_str().unwrap();
                let value = number(
                    assignments.get(key).ok_or("counterexample omits source")?,
                    source["bitWidth"].as_u64().unwrap(),
                )?;
                if source["policy"] == "frozen"
                    && value != number(&source["value"], source["bitWidth"].as_u64().unwrap())?
                    || options["assumptions"].get(key).is_some_and(|v| {
                        number(v, source["bitWidth"].as_u64().unwrap()).ok() != Some(value)
                    })
                {
                    return Err("counterexample violates source environment".into());
                }
            }
            let actual = bitvector::evaluate(&original, assignments)?;
            let candidate = bitvector::evaluate(nodes, assignments)?;
            if actual.get(formula["root"].as_str().unwrap())
                != Some(&number(&model["originalValue"], width.as_u64().unwrap())?)
                || candidate.get(proof["candidate"]["root"].as_str().unwrap())
                    != Some(&number(&model["candidateValue"], width.as_u64().unwrap())?)
                || self
                    .formula_conditions
                    .iter()
                    .chain(self.address_guards.iter())
                    .any(|c| {
                        actual.get(c["root"].as_str().unwrap())
                            != Some(&num_bigint::BigUint::from(1u8))
                    })
            {
                return Err(
                    "counterexample does not substitute into original/candidate/guards".into(),
                );
            }
        }
        Ok(())
    }
}
