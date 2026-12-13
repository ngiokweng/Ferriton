//! Compare independently observed path models under explicit source equalities.
use super::*;
use crate::{FormulaControl, PathModel};

impl PathModel {
    /// Compare one output pair. Source keys refer to each model's original sourceId.
    /// Explicit one-to-one mappings take precedence over identical entry locations.
    /// Only a satisfiable joint environment and an UNSAT difference prove equality.
    pub fn compare(
        &self,
        other: &Self,
        mapping: &BTreeMap<String, String>,
        control: FormulaControl<'_>,
    ) -> Result<Value, String> {
        control.check()?;
        let left = self.document();
        let right = other.document();
        let used = control.measure(left, control.environment_bytes)?;
        control.measure(right, control.environment_bytes - used)?;
        let mut ctx = crate::new_context();
        ctx.set_mode(Mode::PcTrackingSymbolic, false);
        let (a_check, a) = checked_model(&mut ctx, left, control.cancelled, control.deadline)?;
        let (b_check, b) = checked_model(&mut ctx, right, control.cancelled, control.deadline)?;
        let mut result = json!({"left":side(left,a_check),"right":side(right,b_check),
            "proofStatus":"inconclusive","assumptionState":"NOT_RUN","differenceState":"NOT_RUN",
            "withoutGuardsState":"NOT_RUN","observedEqual":null,"sameNormalizedExpression":null,
            "limitations":["recordedPathOnly","sourceCorrespondenceAssumed","unobservedPathsNotValidated"]});
        if let (Some(a), Some(b)) = (a, b) {
            compare(&mut ctx, &a, &b, mapping, control, &mut result)?;
        } else {
            result["reason"] = json!("modelCheckFailed");
        }
        control.check()?;
        control.measure(&result, control.output_bytes)?;
        Ok(result)
    }
}

fn side(doc: &Value, check: Value) -> Value {
    let guards = doc["guards"].as_array().unwrap();
    json!({"runId":doc["parentRunId"],"modelId":doc["modelId"],"targetId":doc["targetId"],
        "root":doc["root"],"value":doc["value"],"check":check,
        "guardCount":guards.len(),"guards":guards.iter().take(32).collect::<Vec<_>>()})
}

fn corresponding(a: &Value, b: &Value) -> bool {
    a["bitWidth"] == b["bitWidth"]
        && a["kind"] == b["kind"]
        && match a["kind"].as_str() {
            Some("entryRegister") => {
                a["register"].is_string()
                    && a["register"] == b["register"]
                    && a["bitOffset"] == b["bitOffset"]
            }
            Some("entryMemory") => {
                a["address"].is_string()
                    && a["address"] == b["address"]
                    && a["provenance"]["kind"] == b["provenance"]["kind"]
            }
            _ => false,
        }
}

fn align(
    a: &[Value],
    b: &[Value],
    mapping: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut pairs = BTreeMap::new();
    let mut used = HashSet::new();
    for (l, r) in mapping {
        let left = a
            .iter()
            .find(|v| v["sourceId"] == *l)
            .ok_or("invalid_argument: unknown left source")?;
        let right = b
            .iter()
            .find(|v| v["sourceId"] == *r)
            .ok_or("invalid_argument: unknown right source")?;
        if !used.insert(r.as_str())
            || left["bitWidth"] != right["bitWidth"]
            || left["kind"] != right["kind"]
            || left["kind"] == "unknownSource"
        {
            return Err(
                "invalid_argument: source mapping requires unique compatible entry sources".into(),
            );
        }
        pairs.insert(l.clone(), r.clone());
    }
    for left in a {
        let id = text(left, "sourceId")?;
        if !mapping.contains_key(id)
            && !used.contains(id)
            && b.iter()
                .any(|right| right["sourceId"] == id && corresponding(left, right))
        {
            pairs.insert(id.into(), id.into());
        }
    }
    Ok(pairs)
}

fn location(node: &Value) -> Value {
    let mut row = json!({"nodeId":node["id"]});
    for field in [
        "executionId",
        "sourceLine",
        "instanceId",
        "sourceId",
        "bitWidth",
        "policy",
        "value",
        "kind",
        "op",
        "register",
        "address",
        "eventIndex",
    ] {
        if let Some(item) = node.get(field) {
            row[field] = item.clone();
        }
    }
    row
}

// Intern exact DAG shapes jointly. Producer wrappers stay in the step sequence,
// while the expression ignores execution-local names and observed source values.
#[derive(Hash, Eq, PartialEq)]
struct Shape(String, u64, Vec<usize>);

struct Expression<'a> {
    root: usize,
    steps: Vec<(usize, &'a Value)>,
}

fn normalize<'a>(
    env: &'a FormulaEnvironment,
    symbols: &BTreeMap<String, String>,
    shapes: &mut HashMap<Shape, usize>,
    control: FormulaControl<'_>,
) -> Result<Expression<'a>, String> {
    let root = text(&env.formula, "root")?;
    let mut selected = HashSet::from([root]);
    for node in env.nodes.iter().rev() {
        if selected.contains(text(node, "id")?) {
            selected.extend(
                node["inputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str),
            );
        }
    }
    let mut steps = Vec::new();
    let mut keys = HashMap::new();
    for node in &env.nodes {
        control.check()?;
        let id = text(node, "id")?;
        if !selected.contains(id) {
            continue;
        }
        let width = node["bitWidth"].as_u64().unwrap();
        let mut inputs = node["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                keys.get(v.as_str().ok_or("invalid_formula: input id")?)
                    .copied()
                    .ok_or("invalid_formula: missing input")
            })
            .collect::<Result<Vec<usize>, _>>()?;
        let kind = text(node, "kind")?;
        let key = match kind {
            "entryDefinition" | "producer" | "memoryRead" | "modeledDefinition" => inputs[0],
            _ => {
                let name = match kind {
                    "constant" => format!(
                        "constant:{}",
                        number(
                            text(node, "value")?,
                            if width == 0 { 64 } else { width as u32 }
                        )?
                    ),
                    "operation" => {
                        let op = text(node, "op")?;
                        if matches!(
                            op,
                            "BVADD"
                                | "BVMUL"
                                | "BVAND"
                                | "BVOR"
                                | "BVXOR"
                                | "BVXNOR"
                                | "BVNAND"
                                | "BVNOR"
                                | "EQUAL"
                                | "DISTINCT"
                                | "LAND"
                                | "LOR"
                                | "LXOR"
                                | "IFF"
                        ) {
                            inputs.sort_unstable();
                        }
                        op.to_owned()
                    }
                    _ => format!("source:{}", symbols[text(node, "sourceId")?]),
                };
                let next = shapes.len();
                *shapes.entry(Shape(name, width, inputs)).or_insert(next)
            }
        };
        keys.insert(id, key);
        if matches!(
            kind,
            "producer" | "operation" | "memoryRead" | "modeledDefinition"
        ) {
            steps.push((key, node));
        }
    }
    Ok(Expression {
        root: keys[root],
        steps,
    })
}

fn step_diff(a: &Expression<'_>, b: &Expression<'_>) -> Value {
    let same =
        |((x, l), (y, r)): (&(usize, &Value), &(usize, &Value))| x == y && l["kind"] == r["kind"];
    let prefix = a
        .steps
        .iter()
        .zip(&b.steps)
        .take_while(|&p| same(p))
        .count();
    let suffix = a.steps[prefix..]
        .iter()
        .rev()
        .zip(b.steps[prefix..].iter().rev())
        .take_while(|&p| same(p))
        .count();
    let changed = |expr: &Expression<'_>| {
        let middle = &expr.steps[prefix..expr.steps.len() - suffix];
        json!({"count":middle.len(),"preview":middle.iter().take(32).map(|(_,n)|location(n)).collect::<Vec<_>>()})
    };
    json!({"commonPrefix":prefix,"commonSuffix":suffix,"left":changed(a),"right":changed(b),
        "same":prefix==a.steps.len() && prefix==b.steps.len()})
}

fn compare(
    ctx: &mut ArmContext,
    a: &FormulaEnvironment,
    b: &FormulaEnvironment,
    mapping: &BTreeMap<String, String>,
    control: FormulaControl<'_>,
    out: &mut Value,
) -> Result<(), String> {
    let left = source_nodes(a);
    let right = source_nodes(b);
    let pairs = align(&left, &right, mapping)?;
    let mut bindings = vec![];
    let mut matches = vec![];
    let mut symbols = BTreeMap::new();
    let mut reverse = BTreeMap::new();
    for l in &left {
        control.check()?;
        let id = text(l, "sourceId")?;
        if let Some(other) = pairs.get(id) {
            let r = right.iter().find(|r| r["sourceId"] == *other).unwrap();
            let x = &a.values[text(l, "id")?];
            let y = &b.values[text(r, "id")?];
            bindings.push(relation(ctx, "eq", x, y)?);
            symbols.insert(id.to_owned(), id.to_owned());
            reverse.insert(other.clone(), id.to_owned());
            matches.push(json!({"left":location(l),"right":location(r),"basis":if mapping.contains_key(id){"explicit"}else{"entryLocation"},
                "observationChanged":x.evaluate()!=y.evaluate(),"policyChanged":l["policy"]!=r["policy"]}));
        }
    }
    out["sources"] = json!(matches);
    for (side, src, map) in [("left", &left, &symbols), ("right", &right, &reverse)] {
        out[side]["unmatchedSources"] = json!(
            src.iter()
                .filter(|s| !map.contains_key(s["sourceId"].as_str().unwrap()))
                .map(location)
                .collect::<Vec<_>>()
        );
    }
    out["left"]["bitWidth"] = json!(a.root.bitvector_size());
    out["right"]["bitWidth"] = json!(b.root.bitvector_size());
    if a.root.bitvector_size() != b.root.bitvector_size() {
        out["reason"] = json!("differentWidths");
        return Ok(());
    }
    out["observedEqual"] = json!(a.root.evaluate() == b.root.evaluate());
    if pairs.len() != left.len() || pairs.len() != right.len() {
        out["reason"] = json!("unmatchedSources");
        return Ok(());
    }
    let mut shapes = HashMap::new();
    let l = normalize(a, &symbols, &mut shapes, control)?;
    let r = normalize(b, &reverse, &mut shapes, control)?;
    out["sameNormalizedExpression"] = json!(l.root == r.root);
    out["steps"] = step_diff(&l, &r);
    if !cfg!(any(feature = "z3", feature = "bitwuzla")) {
        out["reason"] = json!("solverUnavailable");
        return Ok(());
    }
    ctx.set_solver_memory_limit(control.solver_memory_mib)?;
    bindings.extend(frozen_guards(ctx, a, &left, None)?);
    bindings.extend(frozen_guards(ctx, b, &right, None)?);
    let mut guards = bindings.clone();
    for env in [a, b] {
        guards.extend(
            env.conditions
                .iter()
                .chain(&env.addresses)
                .map(|(_, p, _)| p.clone()),
        );
    }
    let solve = |parts: &[NodeHandle]| {
        query(
            ctx,
            &conjunction(ctx, parts)?,
            30000,
            control.cancelled,
            control.deadline,
        )
    };
    let (_, state, _) = solve(&guards)?;
    out["assumptionState"] = json!(state);
    if state != "SAT" {
        out["reason"] = json!(if state == "UNSAT" {
            "disjointAssumptions"
        } else {
            "assumptionsUnknown"
        });
        return Ok(());
    }
    let difference = relation(ctx, "ne", &a.root, &b.root)?;
    guards.push(difference.clone());
    let (model, state, _) = solve(&guards)?;
    out["differenceState"] = json!(state);
    if state == "SAT" {
        let l = substitute(ctx, a, &left, &model)?;
        let r = substitute(ctx, b, &right, &model)?;
        if guards.iter().all(|g| g.evaluate() == BigUint::one()) {
            out["proofStatus"] = json!("counterexample");
            out["counterexample"] = json!({"left":l,"right":r,"leftOutput":format!("0x{:x}",a.root.evaluate()),"rightOutput":format!("0x{:x}",b.root.evaluate())});
        } else {
            out["reason"] = json!("counterexampleValidationFailed");
        }
    } else if state == "UNSAT" {
        out["proofStatus"] = json!("provenEquivalent");
        bindings.push(difference);
        let unguarded = if guards.len() == bindings.len() {
            state
        } else {
            solve(&bindings)?.1
        };
        out["withoutGuardsState"] = json!(unguarded);
        out["requiresPathGuards"] = match unguarded {
            "SAT" => json!(true),
            "UNSAT" => json!(false),
            _ => Value::Null,
        };
    }
    Ok(())
}

#[cfg(all(test, feature = "z3"))]
mod tests;
