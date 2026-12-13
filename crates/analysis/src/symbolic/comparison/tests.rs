use super::*;

fn model(input: u64, op: &str, reg: &str, guard: Option<&str>) -> PathModel {
    let output = match op {
        "BVADD" => input + 1,
        "BVXOR" => input ^ 1,
        _ => unreachable!(),
    };
    let mut nodes = json!([
        {"id":"src","kind":"entryRegister","bitWidth":64,"register":reg,"sourceId":reg,"value":input.to_string(),"policy":"parameter","inputs":[]},
        {"id":"one","kind":"constant","bitWidth":64,"value":"1","inputs":[]},
        {"id":"expr","kind":"operation","op":op,"bitWidth":64,"inputs":["src","one"]},
        {"id":"prod","kind":"producer","bitWidth":64,"inputs":["expr"],"executionId":"17","value":output.to_string()}
    ]);
    let mut guards = vec![];
    if let Some(kind) = guard {
        nodes.as_array_mut().unwrap().extend([
            json!({"id":"observed","kind":"constant","bitWidth":64,"value":input.to_string(),"inputs":[]}),
            json!({"id":"is","kind":"operation","op":"EQUAL","bitWidth":1,"inputs":["src","observed"]})
        ]);
        guards.push(json!({"kind":kind,"root":"is","executionId":"18"}));
    }
    PathModel::new(json!({"root":"prod","value":output.to_string(),"formulaStatus":"complete","closure":"closed","nodes":nodes,"guards":guards}),"test").unwrap()
}

fn test_control(stopped: &AtomicBool) -> FormulaControl<'_> {
    // Z3 counts allocations shared by concurrently running solver tests.
    FormulaControl {
        solver_memory_mib: 1024,
        ..FormulaControl::new(stopped, Instant::now() + Duration::from_secs(10))
    }
}

fn compare(a: &PathModel, b: &PathModel) -> Value {
    a.compare(b, &BTreeMap::new(), test_control(&AtomicBool::new(false)))
        .unwrap()
}

#[test]
fn changed_observations_and_commuted_operands_preserve_the_expression() {
    let a = model(2, "BVADD", "x0", None);
    let mut doc = model(5, "BVADD", "x0", None).document().clone();
    doc["nodes"][2]["inputs"] = json!(["one", "src"]);
    let result = compare(&a, &PathModel::new(doc, "b").unwrap());
    assert_eq!(result["proofStatus"], "provenEquivalent", "{result}");
    assert_eq!(result["sameNormalizedExpression"], true);
    assert_eq!(result["steps"]["same"], true);
    assert_eq!(result["observedEqual"], false);
    assert_eq!(result["sources"][0]["observationChanged"], true);
    assert_eq!(result["requiresPathGuards"], false);
}

#[test]
fn same_observation_can_hide_a_validated_counterexample() {
    let result = compare(
        &model(2, "BVADD", "x0", None),
        &model(2, "BVXOR", "x0", None),
    );
    assert_eq!(result["observedEqual"], true);
    assert_eq!(result["proofStatus"], "counterexample", "{result}");
    assert_eq!(result["steps"]["right"]["preview"][0]["op"], "BVXOR");
    assert_eq!(result["steps"]["left"]["preview"][1]["executionId"], "17");
    let witness = &result["counterexample"];
    assert_eq!(witness["left"], witness["right"]);
    assert_ne!(witness["leftOutput"], witness["rightOutput"]);
}

#[test]
fn both_guard_kinds_restrict_equivalence_and_empty_intersections_never_prove_it() {
    for kind in ["recordedAddress", "takenBranch"] {
        let a = model(2, "BVADD", "x0", Some(kind));
        let result = compare(&a, &model(2, "BVXOR", "x0", None));
        assert_eq!(result["proofStatus"], "provenEquivalent", "{result}");
        assert_eq!(result["sameNormalizedExpression"], false);
        assert_eq!(result["requiresPathGuards"], true);
        let disjoint = compare(&a, &model(4, "BVADD", "x0", Some(kind)));
        assert_eq!(disjoint["reason"], "disjointAssumptions");
        assert_eq!(disjoint["differenceState"], "NOT_RUN");
        assert_eq!(disjoint["proofStatus"], "inconclusive");
    }
}

#[test]
fn source_mapping_and_control_are_explicit() {
    let a = model(2, "BVADD", "x0", None);
    let b = model(2, "BVADD", "x1", None);
    assert_eq!(compare(&a, &b)["reason"], "unmatchedSources");
    let stopped = AtomicBool::new(false);
    let control = test_control(&stopped);
    let map = BTreeMap::from([("x0".into(), "x1".into())]);
    assert_eq!(
        a.compare(&b, &map, control).unwrap()["proofStatus"],
        "provenEquivalent"
    );
    assert!(a.compare(&a, &map, control).is_err());
    let mut bad = a.document().clone();
    bad["value"] = json!("0");
    assert_eq!(
        compare(&a, &PathModel::new(bad, "bad").unwrap())["reason"],
        "modelCheckFailed"
    );
    let timeout = crate::NativeHook::new(|stage, value, _, _| {
        if stage == "solver" {
            value["state"] = json!("TIMEOUT");
        }
        Ok(())
    });
    let result = crate::with_test_hook(Some(timeout), || compare(&a, &a));
    assert_eq!(result["proofStatus"], "inconclusive");
    assert_eq!(result["assumptionState"], "TIMEOUT");
    stopped.store(true, Ordering::Release);
    assert!(a.compare(&b, &map, control).is_err());
}

#[test]
fn frozen_observations_and_incomplete_models_cannot_prove_equivalence() {
    let frozen = |v| {
        let mut doc = model(v, "BVADD", "x0", None).document().clone();
        doc["nodes"][0]["policy"] = json!("frozen");
        PathModel::new(doc, "test").unwrap()
    };
    assert_eq!(
        compare(&frozen(1), &frozen(2))["reason"],
        "disjointAssumptions"
    );
    let mut doc = frozen(2).document().clone();
    doc["formulaStatus"] = json!("partial");
    let result = compare(&frozen(2), &PathModel::new(doc, "partial").unwrap());
    assert_eq!(result["proofStatus"], "inconclusive");
    assert_eq!(result["assumptionState"], "NOT_RUN");
}
