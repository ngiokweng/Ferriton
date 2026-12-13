use super::*;
use ferriton::{ExecutionFault, Instruction};
use std::{cell::RefCell, rc::Rc};

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(15)
}

fn identity() -> Value {
    json!({"runtime":{"engine":"ferriton","execution":"rustCore","ferritonVersion":"0.1.0","sourceRevision":"test","memoryModel":crate::MEMORY_MODEL,"coreSha256":"core","hostPid":1}})
}

fn saved() -> Value {
    let nodes = json!([
        {"id":"s0","kind":"entryRegister","register":"x0","bitWidth":64,"value":"0x7","sourceId":"entry:x0","policy":"parameter","inputs":[]},
        {"id":"n0","kind":"constant","bitWidth":64,"value":"3","inputs":[]},
        {"id":"sum","kind":"operation","op":"BVADD","bitWidth":64,"inputs":["s0","n0"]},
        {"id":"out","kind":"producer","register":"x0","bitWidth":64,"value":"0xa","inputs":["sum"],"executionId":"1","sourceLine":8,"absoluteAddress":"0x1000"}
    ]);
    let mut document = json!({"schemaVersion":1,"runtime":identity()["runtime"],"nodes":nodes,"conditions":[],"addressGuards":[],
        "formula":{"root":"out","value":"0xa","formulaStatus":"complete","closure":"closed","conditions":[],"conditionCount":0,"addressGuardCount":0},
        "options":{"parentRunId":"parent","solverMillis":2000,"conditions":[{"subject":{"kind":"formula"},"bitWidth":64,"relation":"eq","value":"0x14"}]}});
    refresh(&mut document);
    document
}

fn refresh(document: &mut Value) {
    document["formula"]["graphSha256"] = json!(crate::wire::settings_digest(&document["nodes"]));
    document["formula"]["nodeIds"] = json!(
        document["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| node["id"].clone())
            .collect::<Vec<_>>()
    );
    document["options"]["parentGraphSha256"] = document["formula"]["graphSha256"].clone();
}

#[test]
fn automatic_formula_defers_unseen_policies_only_while_target_scope_is_unresolved() {
    for (boundary, opcode, dependent) in [
        (Some("scopeExecutionLimit"), [0x00, 0x0c, 0x00, 0x91], true),
        (Some("traceEntry"), [0x00, 0x0c, 0x00, 0x91], false),
        (None, [0x00, 0x0c, 0x00, 0x91], false),
        (Some("scopeExecutionLimit"), [0x40, 0x01, 0x80, 0xd2], false),
    ] {
        let mut ctx = crate::new_context();
        let register = ctx.register("x0").unwrap();
        ctx.write_register(&register, &7u8.into(), false).unwrap();
        let pc = ctx.register("pc").unwrap();
        ctx.write_register(&pc, &0x1000u32.into(), false).unwrap();
        let settings = RunSettings {
            source_execution_id: "16".into(),
            end_execution_id: "16".into(),
            analysis_kind: Some("pathFormula".into()),
            target_register: Some("x0".into()),
            target_bit_width: Some(64),
            target_value: Some("0xa".into()),
            source_policies: std::collections::BTreeMap::from([(
                "memory:0x2000".into(),
                "frozen".into(),
            )]),
            scope_context: boundary
                .map(|boundary| json!({"mode":"automatic","boundary":boundary,"attempt":1})),
            ..Default::default()
        };
        let mut observer = SymbolicObserver::new(&settings);
        let row = json!({"executionId":"16","sourceLine":8,"absoluteAddress":"0x1000","registerTransitions":[{"register":"x0","before":"0x7","after":"0xa"}],"memoryEvents":[]});
        observer
            .prepare(&mut ctx, &row, &HashSet::from([register.get_id().0]))
            .unwrap();
        let instruction = Rc::new(RefCell::new(Instruction::at(0x1000, &opcode).unwrap()));
        assert_eq!(
            ctx.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        let recorded = observer.record(&mut ctx, &instruction, &row);
        if dependent {
            recorded.unwrap();
            let summary = observer
                .finish(&mut ctx, &AtomicBool::new(false), deadline())
                .unwrap();
            assert_eq!(summary["formula"]["closure"], "unresolved");
            assert_eq!(summary["formula"]["scopeFrontierCount"], 1);
            assert_eq!(summary["formula"]["proofStatus"], "notProven");
        } else {
            assert_eq!(
                recorded.unwrap_err(),
                "invalid_source_policy: unobserved source"
            );
        }
    }
}

#[test]
fn native_instruction_builds_a_complete_register_formula() {
    let mut ctx = crate::new_context();
    let register = ctx.register("x0").unwrap();
    ctx.write_register(&register, &7u8.into(), false).unwrap();
    let pc = ctx.register("pc").unwrap();
    ctx.write_register(&pc, &0x1000u32.into(), false).unwrap();
    let settings = RunSettings {
        source_execution_id: "0".into(),
        end_execution_id: "0".into(),
        analysis_kind: Some("registerFormula".into()),
        target_id: Some("target".into()),
        target_register: Some("x0".into()),
        target_bit_width: Some(64),
        target_value: Some("0xa".into()),
        ..Default::default()
    };
    let mut observer = SymbolicObserver::new(&settings);
    let row = json!({"executionId":"0","sourceLine":8,"absoluteAddress":"0x1000","registerTransitions":[{"register":"x0","before":"0x7","after":"0xa"}],"memoryEvents":[]});
    observer
        .prepare(&mut ctx, &row, &HashSet::from([register.get_id().0]))
        .unwrap();
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x1000, &[0x00, 0x0c, 0x00, 0x91]).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap(),
        ExecutionFault::NoFault
    );
    let evidence = observer.record(&mut ctx, &instruction, &row).unwrap();
    assert!(
        evidence["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["op"] == "BVADD")
    );
    let summary = observer
        .finish(&mut ctx, &AtomicBool::new(false), deadline())
        .unwrap();
    assert_eq!(summary["formula"]["formulaStatus"], "complete", "{summary}");
    assert_eq!(summary["formula"]["value"], "0x000000000000000a");
    assert_eq!(summary["formula"]["sources"][0]["sourceId"], "entry:x0");
    assert_eq!(summary["formula"]["proofStatus"], "notProven");
}

#[test]
fn byte_store_target_uses_the_canonical_last_memory_definition() {
    let mut ctx = crate::new_context();
    let pointer = ctx.register("x0").unwrap();
    let source = ctx.register("x1").unwrap();
    ctx.write_register(&pointer, &0x2000u32.into(), false)
        .unwrap();
    ctx.write_register(&source, &0x63u8.into(), false).unwrap();
    let settings = RunSettings {
        source_execution_id: "0".into(),
        end_execution_id: "0".into(),
        analysis_kind: Some("pathFormula".into()),
        target_memory: Some(crate::MemoryRange {
            address: "0x2000".into(),
            size: "1".into(),
        }),
        ..Default::default()
    };
    let row = json!({"executionId":"0","sourceLine":8,"absoluteAddress":"0x1000","registerTransitions":[],
        "memoryEvents":[{"direction":"Write","address":"0x2000","declaredSize":1,"observedBytes":"63"}]});
    let mut observer = SymbolicObserver::new(&settings);
    observer
        .prepare(
            &mut ctx,
            &row,
            &HashSet::from([pointer.get_id().0, source.get_id().0]),
        )
        .unwrap();
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x1000, &[0x01, 0x00, 0x00, 0x39]).unwrap(),
    ));
    assert_eq!(
        ctx.processing(&instruction).unwrap(),
        ExecutionFault::NoFault
    );
    let evidence = observer.record(&mut ctx, &instruction, &row).unwrap();
    let summary = observer.summary().unwrap();
    let latest = evidence["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|node| node["kind"] == "producer" && node["address"] == "0x2000")
        .unwrap();
    assert_eq!(summary["bytes"][0]["root"], latest["id"]);
    assert_eq!(summary["value"], "0x63");
}

#[test]
fn frozen_unknown_values_used_only_by_path_guards_keep_formulas_partial() {
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/native-symbolic-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&directory).unwrap();
    let input = directory.join("input.ndjson");
    let output = directory.join("output.ndjson");
    let fixture = include_str!("../tests/fixtures/register-only.ndjson");
    let mut header: Value = serde_json::from_str(fixture.lines().next().unwrap()).unwrap();
    header["endExecutionId"] = json!("108");
    let rows = [
        header,
        json!({"type":"instruction","sequence":0,"executionId":"101","sourceLine":4,"traceOffset":"0x1000","absoluteAddress":"0xffff800000001000","instructionBytes":"00000000","disassembly":"unmodeled x1","registerTransitions":[{"register":"x1","before":"0x0","after":"0x7"},{"register":"pc","before":"0xffff800000001000","after":"0xffff800000001004"}],"memoryEvents":[],"diagnostics":[],"nextRecordedPc":"0xffff800000001004"}),
        json!({"type":"instruction","sequence":1,"executionId":"104","sourceLine":5,"traceOffset":"0x1004","absoluteAddress":"0xffff800000001004","instructionBytes":"410000b5","disassembly":"cbnz x1, #8","registerTransitions":[{"register":"pc","before":"0xffff800000001004","after":"0xffff80000000100c"}],"memoryEvents":[],"diagnostics":[],"nextRecordedPc":"0xffff80000000100c"}),
        json!({"type":"instruction","sequence":2,"executionId":"108","sourceLine":6,"traceOffset":"0x100c","absoluteAddress":"0xffff80000000100c","instructionBytes":"220080d2","disassembly":"mov x2, #1","registerTransitions":[{"register":"x2","before":"0x0","after":"0x1"},{"register":"pc","before":"0xffff80000000100c","after":"0xffff800000001010"}],"memoryEvents":[],"diagnostics":[],"nextRecordedPc":null}),
    ];
    let mut bytes = vec![];
    for row in rows {
        serde_json::to_writer(&mut bytes, &row).unwrap();
        bytes.push(b'\n');
    }
    let footer = json!({"type":"summary","recordCount":3,"instructionCount":3,"lastExecutionId":"108","sha256":format!("{:x}",Sha256::digest(&bytes))});
    serde_json::to_writer(&mut bytes, &footer).unwrap();
    bytes.push(b'\n');
    fs::write(&input, bytes).unwrap();
    let settings = RunSettings {
        source_execution_id: "101".into(),
        end_execution_id: "108".into(),
        analysis_kind: Some("pathFormula".into()),
        target_id: Some("unknown-guard".into()),
        target_register: Some("x2".into()),
        target_bit_width: Some(64),

        ..Default::default()
    };
    crate::replay::run(
        &input,
        &output,
        &settings,
        &AtomicBool::new(false),
        deadline(),
        &identity(),
        &|_| {},
    )
    .unwrap();
    let rows = fs::read_to_string(&output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    let summary = rows.last().unwrap();
    assert_eq!(summary["status"], "completed", "{summary}");
    assert_eq!(summary["formula"]["value"], "0x0000000000000001");
    assert_eq!(summary["formula"]["conditionCount"], 1);
    assert_eq!(summary["formula"]["formulaStatus"], "partial", "{summary}");
    assert_eq!(summary["formula"]["unknownSourceCount"], 1);
    assert_eq!(summary["formula"]["proofStatus"], "notProven");
    fs::remove_file(input).unwrap();
    fs::remove_file(output).unwrap();
    fs::remove_dir(directory).unwrap();
}

#[test]
fn saved_solving_reconstructs_native_arithmetic_and_ignores_process_identity() {
    let mut document = saved();
    document["runtime"]["hostPid"] = json!(98765);
    let result = solve_saved(&document, &AtomicBool::new(false), deadline(), &identity()).unwrap();
    assert_eq!(result["replayedInstructions"], 0);
    assert_eq!(result["solving"]["assumptionState"], "SAT");
    assert_eq!(result["solving"]["queryState"], "SAT");
    assert_eq!(
        result["solving"]["model"]["assignments"]["entry:x0"],
        "0x11"
    );
    assert_eq!(result["solving"]["model"]["outputValue"], "0x14");
    document["runtime"]["coreSha256"] = json!("other");
    assert!(
        solve_saved(&document, &AtomicBool::new(false), deadline(), &identity())
            .unwrap_err()
            .starts_with("incompatible_runtime:")
    );
}

#[test]
fn saved_solving_rejects_missing_or_different_memory_models() {
    let mut current = identity();
    current["runtime"]["memoryModel"] = json!(crate::MEMORY_MODEL);
    for model in [
        None,
        Some("aarch64-flat-little-v1"),
        Some("aarch64-el0"),
        Some("aarch64-el1"),
    ] {
        let mut document = saved();
        document["runtime"]
            .as_object_mut()
            .unwrap()
            .remove("memoryModel");
        if let Some(model) = model {
            document["runtime"]["memoryModel"] = json!(model);
        }
        assert!(
            solve_saved(&document, &AtomicBool::new(false), deadline(), &current)
                .unwrap_err()
                .starts_with("incompatible_runtime:")
        );
    }
}

#[test]
fn frozen_sources_make_incompatible_output_queries_unsatisfiable() {
    let mut document = saved();
    document["nodes"][0]["policy"] = json!("frozen");
    refresh(&mut document);
    let result = solve_saved(&document, &AtomicBool::new(false), deadline(), &identity()).unwrap();
    assert_eq!(result["solving"]["assumptionState"], "SAT");
    assert_eq!(result["solving"]["queryState"], "UNSAT");
    assert_eq!(result["solving"]["proofStatus"], "unsatisfiableConditions");
    assert!(result["solving"]["model"].is_null());
}

#[test]
fn branch_flips_constrain_the_prefix_and_exclude_suffix_conditions() {
    let mut document = saved();
    document["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"zero","kind":"constant","bitWidth":64,"value":"0","inputs":[]}),
        json!({"id":"twenty","kind":"constant","bitWidth":64,"value":"20","inputs":[]}),
        json!({"id":"seven","kind":"constant","bitWidth":64,"value":"7","inputs":[]}),
        json!({"id":"prefix","kind":"operation","op":"BVUGT","bitWidth":1,"inputs":["s0","zero"]}),
        json!({"id":"selected","kind":"operation","op":"BVULT","bitWidth":1,"inputs":["s0","twenty"]}),
        json!({"id":"suffix","kind":"operation","op":"EQUAL","bitWidth":1,"inputs":["s0","seven"]})
    ]);
    let conditions = json!([
        {"root":"prefix","executionId":"1","conditional":true,"taken":true},
        {"root":"selected","executionId":"2","conditional":true,"taken":true},
        {"root":"suffix","executionId":"3","conditional":true,"taken":true}
    ]);
    for (root, execution) in [("prefix", "1"), ("selected", "2"), ("suffix", "3")] {
        document["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == root)
            .unwrap()["executionId"] = json!(execution);
    }
    document["conditions"] = conditions.clone();
    document["formula"]["conditions"] = conditions;
    document["formula"]["conditionCount"] = json!(3);
    document["options"]["conditions"] = json!([{"subject":{"kind":"source","sourceId":"entry:x0"},"bitWidth":64,"relation":"uge","value":"20"}]);
    document["options"]["branch"] = json!({"executionId":"2","taken":false});
    refresh(&mut document);
    let result = solve_saved(&document, &AtomicBool::new(false), deadline(), &identity()).unwrap();
    let result = &result["solving"];
    assert_eq!(result["queryState"], "SAT", "{result}");
    assert_eq!(result["prefixConditionCount"], 1);
    assert_eq!(result["excludedConditionCount"], 2);
    assert_eq!(result["model"]["recordedPredicateValue"], false);
    assert_eq!(result["newPathValidated"], false);
    document["options"]["conditions"] = json!([
        {"subject":{"kind":"source","sourceId":"entry:x0"},"bitWidth":64,"relation":"eq","value":"0"}
    ]);
    let result = solve_saved(&document, &AtomicBool::new(false), deadline(), &identity()).unwrap();
    assert_eq!(result["solving"]["proofStatus"], "unsatisfiableAssumptions");
    assert_eq!(result["solving"]["queryState"], "NOT_RUN");

    // Execution identities need not increase in recorded order.
    document["options"]["conditions"] = json!([]);
    document["options"]["branch"]["executionId"] = json!("2");
    document["nodes"][3]["executionId"] = json!("1000");
    document["conditions"][0]["executionId"] = json!("90");
    document["conditions"][2]["executionId"] = json!("1");
    for (root, execution) in [("prefix", "90"), ("selected", "2"), ("suffix", "1")] {
        document["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == root)
            .unwrap()["executionId"] = json!(execution);
    }
    refresh(&mut document);
    let result = solve_saved(&document, &AtomicBool::new(false), deadline(), &identity()).unwrap();
    assert_eq!(result["solving"]["prefixConditionCount"], 1);
    assert_eq!(result["solving"]["excludedConditionCount"], 2);
}

#[test]
fn native_simplification_and_synthesis_prove_or_refute_constant_proposals() {
    let cancelled = AtomicBool::new(false);
    let document = saved();
    let (mut ctx, environment) = reconstruct(&document, &cancelled, deadline()).unwrap();
    let options = json!({"parentRunId":"parent","parentGraphSha256":document["formula"]["graphSha256"],"solverMillis":2000,"candidateNodes":128,"assumptions":{}});
    let simplified = simplify(
        &mut ctx,
        &environment,
        &options,
        false,
        &cancelled,
        deadline(),
    )
    .unwrap();
    assert_eq!(
        simplified["proofStatus"], "provenEquivalent",
        "{simplified}"
    );
    let mut proposal = options;
    proposal["candidateValue"] = json!("10");
    proposal["searchMillis"] = json!(2000);
    let different = simplify(
        &mut ctx,
        &environment,
        &proposal,
        true,
        &cancelled,
        deadline(),
    )
    .unwrap();
    assert_eq!(different["proofStatus"], "counterexample", "{different}");
    assert_ne!(
        different["counterexample"]["originalValue"],
        different["counterexample"]["candidateValue"]
    );
    let mut xor = saved();
    xor["nodes"].as_array_mut().unwrap().insert(
        3,
        json!({"id":"opaque","kind":"operation","op":"BVXOR","bitWidth":64,"inputs":["sum","sum"]}),
    );
    xor["nodes"][4]["inputs"] = json!(["opaque"]);
    xor["nodes"][4]["value"] = json!("0x0");
    refresh(&mut xor);
    let (mut ctx, environment) = reconstruct(&xor, &cancelled, deadline()).unwrap();
    proposal.as_object_mut().unwrap().remove("candidateValue");
    proposal["parentGraphSha256"] = xor["formula"]["graphSha256"].clone();
    let synthesized = simplify(
        &mut ctx,
        &environment,
        &proposal,
        true,
        &cancelled,
        deadline(),
    )
    .unwrap();
    assert_eq!(synthesized["searchStatus"], "candidate", "{synthesized}");
    assert_eq!(
        synthesized["proofStatus"], "provenEquivalent",
        "{synthesized}"
    );
}

#[test]
fn frozen_model_checks_each_observation_and_reports_the_original_location() {
    let document = saved();
    let mut model = json!({"modelId":"model","proofStatus":"notProven","formulaStatus":"complete","closure":"closed","root":"out","value":"0xa","nodes":document["nodes"],"guards":[]});
    let checked = check_model(&model, &AtomicBool::new(false), deadline()).unwrap();
    assert_eq!(checked["observationStatus"], "matched");
    assert_eq!(checked["output"], "0xa");
    model["nodes"][3]["value"] = json!("0xb");
    let checked = check_model(&model, &AtomicBool::new(false), deadline()).unwrap();
    assert_eq!(checked["observationStatus"], "failed");
    assert_eq!(checked["error"]["nodeId"], "out");
    assert_eq!(checked["error"]["sourceLine"], 8);
    assert_eq!(checked["error"]["actual"], "0xa");
    assert_eq!(checked["proofStatus"], "notProven");
    model["formulaStatus"] = json!("partial");
    let checked = check_model(&model, &AtomicBool::new(false), deadline()).unwrap();
    assert_eq!(checked["error"]["code"], "unknown_data");
    assert_eq!(checked["proofStatus"], "notProven");
}

#[test]
#[cfg(feature = "llvm")]
fn llvm_comparison_stays_a_one_bit_vector_during_verification() {
    let mut document = saved();
    document["nodes"][2]["op"] = json!("EQUAL");
    document["nodes"][2]["bitWidth"] = json!(1);
    document["nodes"][3]["bitWidth"] = json!(1);
    document["nodes"][3]["value"] = json!("0x0");
    document["formula"]["value"] = json!("0x0");
    refresh(&mut document);
    let cancelled = AtomicBool::new(false);
    let (mut ctx, env) = reconstruct(&document, &cancelled, deadline()).unwrap();
    let options = crate::SimplificationOptions {
        backend: crate::SimplificationBackend::Llvm,
        parent_graph_sha256: document["formula"]["graphSha256"].as_str().unwrap().into(),
        ..Default::default()
    };
    let proof = simplify(
        &mut ctx,
        &env,
        &json!(options),
        false,
        &cancelled,
        deadline(),
    )
    .unwrap();
    assert_eq!(proof["observationStatus"], "matched");
    assert_eq!(proof["proofStatus"], "provenEquivalent");
}

#[test]
#[cfg(feature = "llvm")]
fn llvm_candidate_uses_recorded_guards_and_checked_origin() {
    let mut document = saved();
    document["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"observed","kind":"constant","bitWidth":64,"value":"7","inputs":[]}),
        json!({"id":"predicate","kind":"operation","op":"EQUAL","bitWidth":1,"inputs":["s0","observed"],"executionId":"2"}),
    ]);
    document["conditions"] =
        json!([{"root":"predicate","executionId":"2","conditional":true,"taken":true}]);
    document["formula"]["conditions"] = document["conditions"].clone();
    document["formula"]["conditionCount"] = json!(1);
    refresh(&mut document);
    let cancelled = AtomicBool::new(false);
    let derive = |options| {
        // Z3 accounts for memory used by other tests in this process too.
        let mut control = crate::FormulaControl::new(&cancelled, deadline());
        control.solver_memory_mib = 1024;
        derive_saved(
            &document,
            crate::FormulaOperation::Simplify(options),
            control,
        )
    };
    let mut options = crate::SimplificationOptions {
        backend: crate::SimplificationBackend::Llvm,
        parent_run_id: "parent".into(),
        parent_graph_sha256: document["formula"]["graphSha256"].as_str().unwrap().into(),
        ..Default::default()
    };
    let proof = derive(options.clone()).unwrap();
    assert_eq!(proof["candidate"]["origin"], "llvmOptimizer");
    assert_eq!(proof["observationStatus"], "matched");
    assert_eq!(proof["assumptionState"], "SAT");
    assert_eq!(proof["differenceState"], "UNSAT");
    assert_eq!(proof["proofStatus"], "provenEquivalent");
    let settings = json!({"simplification":options});
    let validator = crate::validation::ValidationContext::new(
        document["nodes"].as_array().unwrap(),
        document["conditions"].as_array().unwrap(),
        &[],
        &settings,
    )
    .unwrap();
    let mut row =
        json!({"status":"completed","formula":document["formula"],"simplification":proof});
    let validate = |row: &Value| {
        validator.validate_expression(row, "simplification", "verifiedSimplification")
    };
    validate(&row).unwrap();
    row["simplification"]["candidate"]["origin"] = json!("nativeSimplify");
    assert!(validate(&row).is_err());
    options.assumptions.insert("entry:x0".into(), "8".into());
    let conflict = derive(options.clone()).unwrap();
    assert_eq!(conflict["proofStatus"], "unsatisfiableAssumptions");
    assert_eq!(conflict["differenceState"], "NOT_RUN");
    options.assumptions.clear();
    options.candidate_nodes = 1;
    assert!(
        derive(options.clone())
            .unwrap_err()
            .contains("simplification_budget")
    );
    options.candidate_value = Some("10".into());
    assert!(derive(options).unwrap_err().contains("invalid_argument"));
}

#[test]
fn unknown_solver_states_never_promote_equivalence_in_either_phase() {
    use std::sync::{Arc, atomic::AtomicUsize};
    for backend in ["native", "llvm"] {
        if backend == "llvm" && !cfg!(feature = "llvm") {
            continue;
        }
        for state in ["UNKNOWN", "TIMEOUT", "OUTOFMEM"] {
            for phase in [0, 1] {
                let counter = Arc::new(AtomicUsize::new(0));
                let calls = counter.clone();
                let hook = crate::NativeHook::new(move |stage, row, _, _| {
                    if stage == "solver" && calls.fetch_add(1, Ordering::SeqCst) == phase {
                        row["state"] = json!(state);
                    }
                    Ok(())
                });
                let proof = crate::with_test_hook(Some(hook), || {
                    let document = saved();
                    let cancelled = AtomicBool::new(false);
                    let (mut ctx, environment) =
                        reconstruct(&document, &cancelled, deadline()).unwrap();
                    let options = json!({"backend":backend,"parentRunId":"parent","parentGraphSha256":document["formula"]["graphSha256"],"solverMillis":2000,"candidateNodes":128,"assumptions":{}});
                    simplify(
                        &mut ctx,
                        &environment,
                        &options,
                        false,
                        &cancelled,
                        deadline(),
                    )
                    .unwrap()
                });
                assert_eq!(proof["proofStatus"], "inconclusive", "{proof}");
                assert!(proof["counterexample"].is_null());
                assert_eq!(
                    proof[if phase == 0 {
                        "assumptionState"
                    } else {
                        "differenceState"
                    }],
                    state
                );
                if phase == 0 {
                    assert_eq!(proof["differenceState"], "NOT_RUN");
                }
            }
        }
    }
}

#[test]
fn native_branch_and_output_queries_preserve_each_solver_phase_state() {
    use std::sync::{Arc, atomic::AtomicUsize};
    for branch in [false, true] {
        let mut document = saved();
        if branch {
            document["nodes"].as_array_mut().unwrap().extend([
                json!({"id":"observed","kind":"constant","bitWidth":64,"value":"7","inputs":[]}),
                json!({"id":"predicate","kind":"operation","op":"EQUAL","bitWidth":1,"inputs":["s0","observed"],"executionId":"2"})]);
            document["conditions"] =
                json!([{"root":"predicate","executionId":"2","conditional":true,"taken":true}]);
            document["formula"]["conditions"] = document["conditions"].clone();
            document["formula"]["conditionCount"] = json!(1);
            document["options"]["conditions"] = json!([]);
            document["options"]["branch"] = json!({"executionId":"2","taken":false});
        }
        refresh(&mut document);
        let result =
            solve_saved(&document, &AtomicBool::new(false), deadline(), &identity()).unwrap();
        assert_eq!(result["solving"]["assumptionState"], "SAT");
        assert_eq!(result["solving"]["queryState"], "SAT");
        let mut frozen = document.clone();
        frozen["nodes"][0]["policy"] = json!("frozen");
        refresh(&mut frozen);
        let result =
            solve_saved(&frozen, &AtomicBool::new(false), deadline(), &identity()).unwrap();
        assert_eq!(result["solving"]["assumptionState"], "SAT");
        assert_eq!(result["solving"]["queryState"], "UNSAT");
        assert!(result["solving"]["model"].is_null());
        let mut contradictory = document.clone();
        if branch {
            contradictory["options"]["conditions"] = json!([
                {"subject":{"kind":"source","sourceId":"entry:x0"},"bitWidth":64,"relation":"eq","value":"0"},
                {"subject":{"kind":"source","sourceId":"entry:x0"},"bitWidth":64,"relation":"eq","value":"1"}]);
        } else {
            contradictory["nodes"].as_array_mut().unwrap().extend([
                json!({"id":"false","kind":"constant","bitWidth":1,"value":"0","inputs":[]}),
            ]);
            contradictory["conditions"] =
                json!([{"root":"false","executionId":"2","conditional":true,"taken":true}]);
            contradictory["formula"]["conditionCount"] = json!(1);
        }
        refresh(&mut contradictory);
        let result = solve_saved(
            &contradictory,
            &AtomicBool::new(false),
            deadline(),
            &identity(),
        )
        .unwrap();
        assert_eq!(result["solving"]["assumptionState"], "UNSAT");
        assert_eq!(result["solving"]["queryState"], "NOT_RUN");
        assert_eq!(result["solving"]["proofStatus"], "unsatisfiableAssumptions");
        for state in ["UNKNOWN", "TIMEOUT", "OUTOFMEM"] {
            for phase in [0, 1] {
                let calls = Arc::new(AtomicUsize::new(0));
                let count = calls.clone();
                let hook = crate::NativeHook::new(move |stage, row, _, _| {
                    if stage == "solver" && count.fetch_add(1, Ordering::SeqCst) == phase {
                        row["state"] = json!(state);
                    }
                    Ok(())
                });
                let result = crate::with_test_hook(Some(hook), || {
                    solve_saved(&document, &AtomicBool::new(false), deadline(), &identity())
                        .unwrap()
                });
                assert_eq!(result["solving"]["proofStatus"], "inconclusive", "{result}");
                assert_eq!(
                    result["solving"][if phase == 0 {
                        "assumptionState"
                    } else {
                        "queryState"
                    }],
                    state
                );
                assert_eq!(calls.load(Ordering::SeqCst), phase + 1);
                if phase == 0 {
                    assert_eq!(result["solving"]["queryState"], "NOT_RUN");
                }
                assert!(result["solving"]["model"].is_null());
            }
        }
    }
}

#[test]
fn slice_selection_keeps_only_requested_bits_and_separates_branch_frontiers() {
    let settings = RunSettings {
        analysis_kind: Some("registerSlice".into()),
        ..Default::default()
    };
    let mut observer = SymbolicObserver::new(&settings);
    for node in [
        json!({"id":"high","kind":"memoryFrontier","bitWidth":8,"inputs":[]}),
        json!({"id":"low","kind":"entryRegister","register":"w0","bitWidth":8,"value":"0x12","inputs":[]}),
        json!({"id":"concat","kind":"operation","op":"CONCAT","bitWidth":16,"inputs":["high","low"]}),
        json!({"id":"hi","kind":"constant","bitWidth":0,"value":"7","inputs":[]}),
        json!({"id":"lo","kind":"constant","bitWidth":0,"value":"0","inputs":[]}),
        json!({"id":"out","kind":"operation","op":"EXTRACT","bitWidth":8,"inputs":["hi","lo","concat"]}),
        json!({"id":"branch-memory","kind":"memoryFrontier","bitWidth":1,"inputs":[]}),
        json!({"id":"branch","kind":"recordedBranch","bitWidth":1,"inputs":["branch-memory"]}),
    ] {
        observer.add(node).unwrap();
    }
    observer.root = Some("out".into());
    observer.value = Some("0x12".into());
    observer.committed = observer.nodes.len();
    let summary = observer.summary().unwrap();
    assert_eq!(summary["closure"], "closed", "{summary}");
    assert_eq!(summary["frontierCount"], 0);
    assert_eq!(summary["branchFrontierCount"], 1);
    assert!(
        !summary["nodeIds"]
            .as_array()
            .unwrap()
            .contains(&json!("high"))
    );
    assert!(
        summary["nodeIds"]
            .as_array()
            .unwrap()
            .contains(&json!("branch-memory"))
    );
}

#[test]
fn native_saved_operations_honor_cancellation_and_deadlines() {
    let document = saved();
    assert!(
        solve_saved(&document, &AtomicBool::new(true), deadline(), &identity())
            .unwrap_err()
            .starts_with("cancelled:")
    );
    assert!(
        solve_saved(
            &document,
            &AtomicBool::new(false),
            Instant::now(),
            &identity()
        )
        .unwrap_err()
        .starts_with("time_limit:")
    );
}

#[test]
fn saved_variadic_logical_operators_validate_every_operand() {
    for (operation, width, values) in [("DISTINCT", 8, [1, 2, 1]), ("IFF", 1, [1, 1, 0])] {
        let mut document = saved();
        document["nodes"] = json!([
            {"id":"first","kind":"constant","bitWidth":width,"value":values[0].to_string(),"inputs":[]},
            {"id":"second","kind":"constant","bitWidth":width,"value":values[1].to_string(),"inputs":[]},
            {"id":"third","kind":"constant","bitWidth":width,"value":values[2].to_string(),"inputs":[]},
            {"id":"out","kind":"operation","op":operation,"bitWidth":1,"inputs":["first","second","third"]}]);
        document["formula"]["root"] = json!("out");
        document["options"]["conditions"] =
            json!([{"subject":{"kind":"formula"},"bitWidth":1,"relation":"eq","value":"0"}]);
        refresh(&mut document);
        let solved =
            solve_saved(&document, &AtomicBool::new(false), deadline(), &identity()).unwrap();
        assert_eq!(solved["solving"]["solverState"], "SAT", "{solved}");
        assert_eq!(solved["solving"]["model"]["outputValue"], "0x0");
    }
}

#[test]
fn derived_conditions_reject_registers_outside_the_original_source_closure() {
    let document = saved();
    let cancelled = AtomicBool::new(false);
    let (mut ctx, mut environment) = reconstruct(&document, &cancelled, deadline()).unwrap();
    let variable = ctx.new_symbolic_variable(64, "entry:x9".into()).unwrap();
    environment.variables.insert("entry:x9".into(), variable);
    let mut options = document["options"].clone();
    options["conditions"] = json!([{"subject":{"kind":"source","sourceId":"entry:x9"},"bitWidth":64,"relation":"eq","value":"0"}]);
    assert!(
        solve_output(&mut ctx, &environment, &options, &cancelled, deadline())
            .unwrap_err()
            .starts_with("invalid_condition:")
    );
    let sources = source_nodes(&environment);
    assert!(
        frozen_guards(&ctx, &environment, &sources, Some(&json!({"entry:x9":"0"})))
            .err()
            .expect("unselected assumptions must fail")
            .starts_with("invalid_assumption:")
    );
}
