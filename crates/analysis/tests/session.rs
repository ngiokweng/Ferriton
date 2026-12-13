//! Public analysis workflows checked against independent fixed-width arithmetic.
use ferriton_analysis::{AnalysisArtifact, AnalysisSession, ExplainOptions, Target, TraceSource};
use serde_json::{Value, json};

struct Trace {
    header: Value,
    rows: Vec<Value>,
    reads: std::rc::Rc<std::cell::Cell<usize>>,
}
impl TraceSource for Trace {
    fn header(&self) -> Result<Value, String> {
        Ok(self.header.clone())
    }
    fn record_count(&self) -> usize {
        self.rows.len()
    }
    fn execution_position(&self, id: &str) -> Result<usize, String> {
        self.rows
            .iter()
            .position(|r| r["executionId"] == id)
            .ok_or("execution_missing".into())
    }
    fn read_records(&self, start: usize, count: usize, bytes: usize) -> Result<Vec<Value>, String> {
        self.reads.set(self.reads.get() + 1);
        let rows = self
            .rows
            .get(start..start + count)
            .ok_or("invalid_interval")?
            .to_vec();
        if serde_json::to_vec(&rows).unwrap().len() > bytes {
            return Err("trace_read_budget".into());
        }
        Ok(rows)
    }
}
fn instruction(index: usize, code: u32, register: &str, before: u64, after: u64) -> Value {
    let pc = 0x1000 + index as u64 * 4;
    json!({"type":"instruction","sequence":index,"executionId":(index+1).to_string(),"sourceLine":index+2,
        "absoluteAddress":format!("0x{pc:x}"),"traceOffset":format!("0x{pc:x}"),"instructionBytes":code.to_le_bytes().iter().map(|b|format!("{b:02x}")).collect::<String>(),
        "disassembly":"recorded instruction","registerTransitions":[{"register":register,"before":format!("0x{before:x}"),"after":format!("0x{after:x}")},{"register":"pc","before":format!("0x{pc:x}"),"after":format!("0x{:x}",pc+4)}],
        "memoryEvents":[],"diagnostics":[],"nextRecordedPc":format!("0x{:x}",pc+4)})
}
fn trace(value: Option<u64>, rows: Vec<Value>) -> Trace {
    let mut entry = json!({"x1":"0x0","x2":"0x0","pc":"0x1000"});
    if let Some(value) = value {
        entry["x0"] = json!(format!("0x{value:x}"));
    }
    Trace {
        reads: Default::default(),
        header: json!({"type":"header","format":"nggtui2-analysis-input","schemaVersion":1,"architecture":"aarch64","byteOrder":"little","traceId":"test","scopeId":"test","entryExecutionId":"1","endExecutionId":rows.len().to_string(),"entryRegisters":entry}),
        rows,
    }
}
fn target(execution: usize, register: &str) -> Target {
    Target::Register {
        execution: execution.to_string(),
        register: register.into(),
        offset: 0,
        width: None,
    }
}

#[test]
#[ignore = "release benchmark, run with --ignored --nocapture --test-threads=1"]
fn large_trace_benchmark() {
    use ferriton_analysis::{FormulaControl, FormulaOperation, graph};
    use std::{
        hint::black_box,
        sync::atomic::AtomicBool,
        time::{Duration, Instant},
    };

    fn measure(name: &str, mut run: impl FnMut()) {
        run();
        let mut samples = [Duration::ZERO; 5];
        for sample in &mut samples {
            let start = Instant::now();
            run();
            *sample = start.elapsed();
        }
        samples.sort();
        println!("{name} median {:?}", samples[2]);
    }

    let mut nodes =
        vec![json!({"id":"0","kind":"entryRegister","register":"x0","bitWidth":64,"inputs":[]})];
    for i in 1..=1024 {
        nodes.push(json!({"id":i.to_string(),"kind":"producer","executionId":i.to_string(),"register":"x1","bitWidth":64,"inputs":[(i-1).to_string()]}));
    }
    let sources = ["x0".to_owned()];
    measure("influence 1024 outputs", || {
        let result = graph::influence(
            &nodes,
            &sources,
            &[],
            Instant::now() + Duration::from_secs(60),
        )
        .unwrap();
        assert_eq!(result["outputs"][1023]["influence"], "definite");
        black_box(result);
    });

    let rows = (0..512)
        .map(|i| instruction(i, 0x91000401, "x1", if i == 0 { 0 } else { 3 }, 3))
        .collect();
    let source = trace(Some(2), rows);
    let reads = source.reads.clone();
    let session = AnalysisSession::new(source);
    let replay = || {
        session
            .explain(
                target(512, "x1"),
                ExplainOptions {
                    start_execution: Some("1".into()),
                    ..Default::default()
                },
            )
            .unwrap()
    };
    measure("replay 512 instructions", || {
        let artifact = replay();
        assert_eq!(
            artifact.summary()["status"],
            "completed",
            "{}",
            artifact.summary()
        );
        black_box(artifact);
    });
    reads.set(0);
    let artifact = replay();
    println!(
        "reads {} nodes {} digest {}",
        reads.get(),
        artifact.nodes().len(),
        artifact.summary()["inputSha256"]
    );
    let cancel = AtomicBool::new(false);
    let control = FormulaControl::new(&cancel, Instant::now() + Duration::from_secs(60));
    let formula = artifact.formula(control).unwrap();
    measure("16 batched evaluations", || {
        let results = formula
            .derive_many(
                (0..16).map(|_| FormulaOperation::Evaluate(Default::default())),
                control,
            )
            .unwrap();
        assert!(results.iter().all(|r| r["output"] == "0x3"));
        black_box(results);
    });
    measure("16 evaluations", || {
        for _ in 0..16 {
            let result = formula
                .derive(FormulaOperation::Evaluate(Default::default()), control)
                .unwrap();
            assert_eq!(result["output"], "0x3");
            black_box(result);
        }
    });
}

#[test]
fn output_only_workflow_preserves_width_wrap_and_reopens_independently() {
    for input in [0, 1, 0x7fff_ffff, u64::MAX] {
        let result = AnalysisSession::new(trace(
            Some(input),
            vec![instruction(0, 0x91000401, "x1", 0, input.wrapping_add(1))],
        ))
        .explain(target(1, "x1"), ExplainOptions::default())
        .unwrap();
        assert_eq!(
            result.summary()["status"],
            "completed",
            "{}",
            result.summary()
        );
        assert_eq!(
            result.summary()["formula"]["value"],
            format!("0x{:016x}", input.wrapping_add(1))
        );
        assert_eq!(result.summary()["formula"]["closure"], "closed");
        assert!(
            result.explanation()["expression"]
                .as_str()
                .unwrap()
                .contains("entry:x0")
        );
        let mut saved = Vec::new();
        result.save(&mut saved).unwrap();
        let reopened = AnalysisArtifact::open(&mut saved.as_slice()).unwrap();
        assert_eq!(reopened.explanation(), result.explanation());
        saved.pop();
        assert!(AnalysisArtifact::open(&mut saved.as_slice()).is_err());
    }
}

#[test]
fn immutable_formula_reuses_a_sealed_graph_with_independent_controls() {
    use ferriton_analysis::{FormulaControl, FormulaFormat, FormulaOperation as Op};
    use std::{
        sync::atomic::AtomicBool,
        time::{Duration, Instant},
    };
    let result = AnalysisSession::new(trace(Some(2), vec![instruction(0, 0x91000401, "x1", 0, 3)]))
        .explain(target(1, "x1"), ExplainOptions::default())
        .unwrap();
    let cancelled = AtomicBool::new(false);
    let budget = FormulaControl::new(&cancelled, Instant::now() + Duration::from_secs(30));
    let formula = result.formula(budget).unwrap();
    let before = result.summary().clone();
    let evaluate = || Op::Evaluate(Default::default());
    assert_eq!(formula.derive(evaluate(), budget).unwrap()["output"], "0x3");
    let source = before["formula"]["sources"][0]["sourceId"]
        .as_str()
        .unwrap();
    let input = [(source.to_owned(), "0x9".to_owned())].into();
    assert_eq!(
        formula.derive(Op::Evaluate(input), budget).unwrap()["output"],
        "0xa"
    );
    let overrides = [(source.to_owned(), "0x9".to_owned())].into();
    let many = formula
        .derive_many(
            [
                Op::Evaluate(overrides),
                evaluate(),
                Op::Export(FormulaFormat::Python),
                evaluate(),
            ],
            budget,
        )
        .unwrap();
    assert_eq!(many[0]["output"], "0xa");
    assert_eq!(many[1]["output"], "0x3");
    assert_eq!(
        many[2],
        formula
            .derive(Op::Export(FormulaFormat::Python), budget)
            .unwrap()
    );
    assert_eq!(many[3], many[1]);
    let mut tiny = budget;
    tiny.output_bytes = serde_json::to_vec(&many[1]).unwrap().len();
    assert!(formula.derive_many([evaluate()], tiny).is_ok());
    assert!(
        formula
            .derive_many([evaluate(), evaluate()], tiny)
            .unwrap_err()
            .contains("budget")
    );
    tiny.output_bytes = 1;
    assert!(
        formula
            .derive(Op::Export(FormulaFormat::Python), tiny)
            .unwrap_err()
            .contains("budget")
    );
    tiny = budget;
    tiny.environment_bytes = 8;
    assert!(
        formula
            .derive(evaluate(), tiny)
            .unwrap_err()
            .contains("budget")
    );
    let mut expired = budget;
    expired.deadline = Instant::now();
    assert!(
        formula
            .derive(evaluate(), expired)
            .unwrap_err()
            .contains("time_limit")
    );
    cancelled.store(true, std::sync::atomic::Ordering::Release);
    assert!(
        formula
            .derive(evaluate(), budget)
            .unwrap_err()
            .contains("cancelled")
    );
    cancelled.store(false, std::sync::atomic::Ordering::Release);
    assert_eq!(
        formula.derive(Op::Explain, budget).unwrap(),
        result.explanation()
    );
    for format in [
        FormulaFormat::Python,
        FormulaFormat::Smt,
        FormulaFormat::Dot,
    ] {
        let exported = formula.derive(Op::Export(format), budget).unwrap();
        assert!(!exported["text"].as_str().unwrap().is_empty());
        assert!(exported["guards"].is_array());
    }
    #[cfg(feature = "z3")]
    {
        let results = formula
            .derive_many(
                [
                    Op::VerifyEquivalent(ferriton_analysis::SimplificationOptions {
                        candidate_value: Some("4".into()),
                        ..Default::default()
                    }),
                    evaluate(),
                ],
                budget,
            )
            .unwrap();
        assert_eq!(results[0]["proofStatus"], "counterexample");
        assert_eq!(results[1]["output"], "0x3");
    }
    assert_eq!(formula.derive(evaluate(), budget).unwrap()["output"], "0x3");
    assert_eq!(result.summary(), &before);
}

#[test]
fn llvm_simplification_requires_both_optimizer_and_solver() {
    use ferriton_analysis::{SimplificationBackend, SimplificationOptions};
    let result = AnalysisSession::new(trace(Some(2), vec![instruction(0, 0x91000401, "x1", 0, 3)]))
        .explain(target(1, "x1"), ExplainOptions::default())
        .unwrap();
    let default = serde_json::to_value(SimplificationOptions::default()).unwrap();
    assert!(default.get("backend").is_none());
    let options: SimplificationOptions =
        serde_json::from_value(serde_json::json!({"backend":"llvm"})).unwrap();
    assert_eq!(options.backend, SimplificationBackend::Llvm);
    let proof = result.simplify(options);
    if cfg!(all(
        feature = "llvm",
        any(feature = "z3", feature = "bitwuzla")
    )) {
        let proof = proof.unwrap();
        assert_eq!(proof["candidate"]["origin"], "llvmOptimizer");
        assert_eq!(proof["observationStatus"], "matched");
        assert_eq!(proof["proofStatus"], "provenEquivalent");
    } else {
        assert!(proof.unwrap_err().starts_with("capability_not_enabled"));
    }
}

#[test]
fn missing_input_preserves_a_local_gap_and_later_arithmetic() {
    let result = AnalysisSession::new(trace(
        None,
        vec![
            instruction(0, 0x91000401, "x1", 0, 0x11),
            instruction(1, 0x91000422, "x2", 0, 0x12),
        ],
    ))
    .explain(target(2, "x2"), ExplainOptions::default())
    .unwrap();
    assert_eq!(
        result.summary()["status"],
        "completed",
        "{}",
        result.summary()
    );
    assert_eq!(result.summary()["formula"]["value"], "0x0000000000000012");
    assert!(
        result.summary()["formula"]["unknownSourceCount"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(result.summary()["gaps"].as_array().unwrap().len(), 1);
    assert_eq!(
        result.solve(Default::default()).unwrap()["solverState"],
        "UNKNOWN"
    );
}

#[test]
fn failed_native_effect_is_discarded_and_unrelated_output_remains_complete() {
    let result = AnalysisSession::new(trace(
        Some(7),
        vec![
            instruction(0, 0x91000401, "x1", 0, 0x99),
            instruction(1, 0x91000802, "x2", 0, 9),
        ],
    ))
    .explain(target(2, "x2"), ExplainOptions::default())
    .unwrap();
    assert_eq!(
        result.summary()["status"],
        "completed",
        "{}",
        result.summary()
    );
    assert_eq!(
        result.summary()["formula"]["closure"],
        "closed",
        "{}",
        result.summary()
    );
    assert_eq!(result.summary()["formula"]["value"], "0x0000000000000009");
    assert_eq!(result.summary()["gaps"].as_array().unwrap().len(), 1);
}

#[test]
fn w_alias_overwrite_zero_extends_and_does_not_reuse_equal_value_provenance() {
    let input = 0xffff_ffff_ffff_ffff;
    let result = AnalysisSession::new(trace(
        Some(input),
        vec![
            instruction(0, 0x11000401, "w1", 0, 0),
            instruction(1, 0x91000422, "x2", 0, 1),
        ],
    ))
    .explain(target(2, "x2"), ExplainOptions::default())
    .unwrap();
    assert_eq!(result.summary()["formula"]["value"], "0x0000000000000001");
    assert_eq!(
        result.summary()["formula"]["closure"],
        "closed",
        "{}",
        result.summary()
    );
}

#[test]
fn obsolete_saved_format_is_rejected() {
    assert!(
        AnalysisArtifact::open(
            &mut br#"{"schemaVersion":1,"format":"nggtui2-analysis-result"}"#.as_slice()
        )
        .unwrap_err()
        .contains("schema_version")
    );
}

#[test]
fn every_external_category_replaces_equal_value_provenance_once() {
    for category in ["ExternalFunction", "Jni", "Svc"] {
        let mut call = instruction(0, 0xd4000001, "x1", 0, 0);
        call["nextRecordedPc"] = json!("0x1004");
        let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,"category":category,"name":"memcpy","result":"0x11","effectsComplete":true,"registerTransitions":[],"nextExecutionId":"2"});
        let mut next = instruction(1, 0x91000401, "x1", 0, 0x12);
        next["sourceLine"] = json!(4);
        let result = AnalysisSession::new(trace(Some(0x11), vec![call, boundary, next]))
            .explain(target(2, "x1"), ExplainOptions::default())
            .unwrap();
        assert_eq!(
            result.summary()["status"],
            "completed",
            "{}",
            result.summary()
        );
        assert_eq!(result.summary()["formula"]["value"], "0x0000000000000012");
        assert_eq!(result.summary()["opaqueCalls"].as_array().unwrap().len(), 1);
        assert_eq!(
            result.summary()["unknownInstructions"],
            0,
            "SVC is folded into its event"
        );
        assert_eq!(
            result.summary()["formula"]["closure"],
            "closed",
            "{}",
            result.summary()
        );
        let selected = result.summary()["formula"]["sources"]
            .as_array()
            .unwrap()
            .clone();
        assert!(
            selected.iter().any(
                |node| node["provenance"]["kind"] == "OpaqueCall" && node["policy"] == "frozen"
            )
        );
        assert!(!selected.iter().any(|node| node["sourceId"] == "entry:x0"));
    }
}

fn memory_event(direction: &str, address: u64, size: u64, observed: &str) -> Value {
    json!({"direction":direction,"address":format!("0x{address:x}"),"declaredSize":size,"observedBytes":observed,"sourceLine":2,"rawHeader":"recorded","rawDump":observed,"diagnostics":[]})
}

#[test]
fn unobserved_and_opaque_stale_outputs_never_become_known_zero_or_old_values() {
    let mut input = trace(Some(7), vec![instruction(0, 0xd503201f, "x1", 0, 0)]);
    input.header["entryRegisters"]
        .as_object_mut()
        .unwrap()
        .remove("x2");
    let result = AnalysisSession::new(input)
        .explain(target(1, "x2"), Default::default())
        .unwrap();
    assert_eq!(
        result.summary()["status"],
        "completed",
        "{}",
        result.summary()
    );
    assert!(result.summary()["formula"]["value"].is_null());
    assert_eq!(
        result.summary()["formula"]["observationStatus"],
        "unavailable"
    );
    assert_eq!(result.summary()["formula"]["formulaStatus"], "partial");
    assert_eq!(
        result.solve(Default::default()).unwrap()["solverState"],
        "UNKNOWN"
    );

    let mut call = instruction(0, 0xd4000001, "x1", 0, 0);
    call["sourceLine"] = json!(2);
    let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,"category":"Jni","name":"opaque","nextExecutionId":"2"});
    let mut next = instruction(1, 0xd503201f, "x1", 0, 0);
    next["sourceLine"] = json!(4);
    let result = AnalysisSession::new(trace(Some(7), vec![call, boundary, next]))
        .explain(target(2, "x0"), Default::default())
        .unwrap();
    assert!(
        result.summary()["formula"]["value"].is_null(),
        "{}",
        result.summary()
    );
    assert_eq!(result.summary()["formula"]["closure"], "unresolved");
}

#[test]
fn opaque_memory_writes_and_later_same_value_reads_keep_one_external_owner() {
    for category in ["ExternalFunction", "Jni", "Svc"] {
        for complete in [true, false] {
            let call = instruction(0, 0xd4000001, "x2", 0, 0);
            let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,"category":category,"name":"any_name","effectsComplete":complete,"memoryEvents":[memory_event("Write",0x2000,2,"1122")],"nextExecutionId":"2"});
            let mut load = instruction(1, 0x39400061, "x1", 0, 0x11);
            load["sourceLine"] = json!(4);
            load["registerTransitions"]
                .as_array_mut()
                .unwrap()
                .push(json!({"register":"x3","before":"0x2000","after":"0x2000"}));
            load["memoryEvents"] = json!([memory_event("Read", 0x2000, 1, "11")]);
            let mut again = instruction(2, 0x39400062, "x2", 0, 0x11);
            again["sourceLine"] = json!(5);
            again["registerTransitions"]
                .as_array_mut()
                .unwrap()
                .push(json!({"register":"x3","before":"0x2000","after":"0x2000"}));
            again["memoryEvents"] = json!([memory_event("Read", 0x2000, 1, "11")]);
            let mut input = trace(Some(7), vec![call, boundary, load, again]);
            input.header["entryRegisters"]["x3"] = json!("0x2000");
            let result = AnalysisSession::new(input)
                .explain(target(3, "x2"), Default::default())
                .unwrap();
            assert_eq!(
                result.summary()["status"],
                "completed",
                "{}",
                result.summary()
            );
            assert_eq!(result.summary()["formula"]["value"], "0x0000000000000011");
            assert_eq!(
                result.summary()["formula"]["closure"],
                "closed",
                "{}",
                result.summary()
            );
            assert_eq!(
                result
                    .nodes()
                    .iter()
                    .filter(|n| n["kind"] == "unknownSource" && n["address"] == "0x2000")
                    .count(),
                1
            );
        }
    }
}

#[test]
fn overlapping_partial_writes_preserve_byte_owners_and_missing_bytes() {
    let mut first = instruction(0, 0xb9000060, "x0", 0x2211, 0x2211);
    first["memoryEvents"] = json!([memory_event("Write", 0x2000, 4, "11220000")]);
    let mut second = instruction(1, 0x39000460, "x0", 0x2211, 0x2211);
    second["memoryEvents"] = json!([memory_event("Write", 0x2001, 1, "11")]);
    let mut input = trace(Some(0x2211), vec![first, second]);
    input.header["entryRegisters"]["x3"] = json!("0x2000");
    let result = AnalysisSession::new(input)
        .explain(
            Target::Memory {
                execution: "2".into(),
                range: ferriton_analysis::MemoryRange {
                    address: "0x2000".into(),
                    size: "2".into(),
                },
                observed_bytes: None,
            },
            Default::default(),
        )
        .unwrap();
    assert_eq!(
        result.summary()["status"],
        "completed",
        "{}",
        result.summary()
    );
    assert_eq!(result.summary()["formula"]["value"], "0x1111");
    let bytes = result.summary()["formula"]["bytes"].as_array().unwrap();
    assert_ne!(bytes[0]["root"], bytes[1]["root"]);
}

#[test]
fn graph_influence_distinguishes_dependencies_unknown_effects_and_constants() {
    let rows = vec![
        instruction(0, 0x91000401, "x1", 0, 8),
        instruction(1, 0xffffffff, "x2", 0, 9),
        instruction(2, 0xd2800142, "x2", 9, 10),
    ];
    let result = AnalysisSession::new(trace(Some(7), rows))
        .influence(vec!["x0".into()], vec![], ("1", "3"), Default::default())
        .unwrap();
    assert_eq!(
        result.summary()["status"],
        "completed",
        "{}",
        result.summary()
    );
    let outputs = result.summary()["influence"]["outputs"].as_array().unwrap();
    assert!(
        outputs
            .iter()
            .any(|n| n["executionId"] == "1" && n["influence"] == "definite")
    );
    assert!(
        outputs
            .iter()
            .any(|n| n["executionId"] == "3" && n["influence"] == "none")
    );
    // An unknown effect is possible influence even when its native read set is unavailable.
    let graph = vec![
        json!({"id":"unknown","kind":"unknownSource","bitWidth":64,"inputs":[]}),
        json!({"id":"out","kind":"producer","bitWidth":64,"inputs":["unknown"],"register":"x2"}),
    ];
    assert_eq!(
        ferriton_analysis::graph::influence(
            &graph,
            &["x0".into()],
            &[],
            std::time::Instant::now() + std::time::Duration::from_secs(1)
        )
        .unwrap()["outputs"][0]["influence"],
        "possible"
    );
}

#[test]
fn influence_matches_slice_ranges_branches_and_unknown_addresses() {
    use ferriton_analysis::graph;
    use std::time::{Duration, Instant};
    let mut nodes = vec![
        json!({"id":"r","kind":"entryRegister","register":"x0","bitWidth":64,"inputs":[]}),
        json!({"id":"u","kind":"unknownSource","bitWidth":64,"inputs":[]}),
        json!({"id":"c","kind":"constant","bitWidth":64,"value":"1","inputs":[]}),
        json!({"id":"both","kind":"operation","op":"CONCAT","bitWidth":128,"inputs":["u","r"]}),
        json!({"id":"lo","kind":"constant","bitWidth":0,"value":"0","inputs":[]}),
        json!({"id":"hi","kind":"constant","bitWidth":0,"value":"63","inputs":[]}),
        json!({"id":"low","kind":"operation","op":"EXTRACT","bitWidth":64,"inputs":["hi","lo","both"]}),
        json!({"id":"sum","kind":"operation","op":"BVADD","bitWidth":64,"inputs":["low","c"]}),
        json!({"id":"addr","kind":"memoryRead","bitWidth":64,"inputs":["c"],"addressInputs":["r"]}),
        json!({"id":"gap","kind":"memoryRead","bitWidth":64,"inputs":["c"],"addressInputs":["u"]}),
    ];
    for key in ["addr", "gap", "sum", "low", "both", "r", "c"] {
        let width = if key == "both" { 128 } else { 64 };
        nodes.push(json!({"id":format!("out-{key}"),"kind":"producer","register":"x1","bitWidth":width,"inputs":[key]}));
    }
    for branch in [false, true] {
        if branch {
            nodes.push(json!({"id":"flag","kind":"memoryFrontier","bitWidth":1,"inputs":[]}));
            nodes.push(
                json!({"id":"branch","kind":"recordedBranch","bitWidth":1,"inputs":["flag"]}),
            );
        }
        let result = graph::influence(
            &nodes,
            &["w0".into()],
            &[],
            Instant::now() + Duration::from_secs(5),
        )
        .unwrap();
        for output in result["outputs"].as_array().unwrap() {
            let selection =
                graph::select(&nodes, output["nodeId"].as_str(), &[], &[], false).unwrap();
            let definite = selection.get("r").is_some_and(|ranges| {
                ranges
                    .iter()
                    .any(|(low, width, kind)| *kind == "value" && *low < 32 && *width > 0)
            });
            let unknown = selection.contains_key("u") || selection.contains_key("flag");
            assert_eq!(
                output["influence"],
                if definite {
                    "definite"
                } else if unknown {
                    "possible"
                } else {
                    "none"
                },
                "{output}"
            );
        }
    }
}

#[test]
fn interval_can_exceed_the_input_buffer_without_exceeding_evidence_budget() {
    let rows = (0..8)
        .map(|i| {
            let mut row = instruction(i, 0x91000401, "x1", if i == 0 { 0 } else { 3 }, 3);
            row["disassembly"] = json!("x".repeat(6000));
            row
        })
        .collect();
    let mut options = ExplainOptions {
        start_execution: Some("1".into()),
        ..Default::default()
    };
    options.limits.scratch_bytes = 32768;
    let input = trace(Some(2), rows);
    let reads = input.reads.clone();
    let artifact = AnalysisSession::new(input)
        .explain(target(8, "x1"), options)
        .unwrap();
    assert_eq!(
        artifact.summary()["status"],
        "completed",
        "{}",
        artifact.summary()
    );
    assert_eq!(artifact.summary()["inputVerified"], true);
    assert!(reads.get() > 1);
}

#[test]
fn replay_reads_bounded_batches_and_propagates_storage_errors() {
    struct Paged(Trace, bool);
    impl TraceSource for Paged {
        fn header(&self) -> Result<Value, String> {
            self.0.header()
        }
        fn record_count(&self) -> usize {
            self.0.record_count()
        }
        fn execution_position(&self, id: &str) -> Result<usize, String> {
            self.0.execution_position(id)
        }
        fn read_records(
            &self,
            start: usize,
            count: usize,
            bytes: usize,
        ) -> Result<Vec<Value>, String> {
            assert!(count <= 128);
            if self.1 && start > 0 {
                return Err("storage unavailable".into());
            }
            self.0.read_records(start, count.min(17), bytes)
        }
    }
    let input = || {
        trace(
            Some(2),
            (0..130)
                .map(|i| instruction(i, 0x91000401, "x1", if i == 0 { 0 } else { 3 }, 3))
                .collect(),
        )
    };
    let options = ExplainOptions {
        start_execution: Some("1".into()),
        ..Default::default()
    };
    let plain = AnalysisSession::new(input())
        .explain(target(130, "x1"), options.clone())
        .unwrap();
    let paged = AnalysisSession::new(Paged(input(), false))
        .explain(target(130, "x1"), options.clone())
        .unwrap();
    assert_eq!(plain.summary()["inputVerified"], true);
    assert_eq!(plain.rows, paged.rows);
    let error = AnalysisSession::new(Paged(input(), true))
        .explain(target(130, "x1"), options)
        .unwrap_err();
    assert_eq!(error, "storage unavailable");
}

#[test]
fn malformed_graphs_fail_without_panicking_and_cancelled_preparation_stops() {
    for graph in [
        vec![json!({"id":"bad","kind":"constant","bitWidth":64,"value":"-1","inputs":[]})],
        vec![
            json!({"id":"bad","kind":"operation","op":"BVADD","bitWidth":64,"inputs":["missing"]}),
        ],
    ] {
        assert!(ferriton_analysis::graph::select(&graph, Some("bad"), &[], &[], true).is_err());
    }
    let session =
        AnalysisSession::new(trace(Some(1), vec![instruction(0, 0x91000401, "x1", 0, 2)]));
    assert!(
        session
            .explain_controlled(
                target(1, "x1"),
                Default::default(),
                &std::sync::atomic::AtomicBool::new(true)
            )
            .unwrap_err()
            .contains("cancelled")
    );
}

#[test]
fn speculative_context_discard_preserves_committed_memory_registers_and_taint() {
    let mut context = ferriton_analysis::new_context();
    let reg = context.register("x0").unwrap();
    context.write_register(&reg, &7u8.into(), false).unwrap();
    let original = context.symbolize_register(&reg, "original".into()).unwrap();
    context.write_byte(0x2000, 0x11, false).unwrap();
    context.set_register_taint(&reg, true).unwrap();
    let expression = context.symbolic_register(&reg).unwrap().unwrap();
    let rollback = context.execution_rollback().unwrap();
    let mut candidate = context.fork_execution().unwrap();
    candidate.write_register(&reg, &9u8.into(), false).unwrap();
    candidate.write_byte(0x2000, 0x22, false).unwrap();
    candidate.set_register_taint(&reg, false).unwrap();
    candidate
        .set_concrete_variable_value(&original, 42u8.into())
        .unwrap();
    expression.set_tainted(false);
    drop(candidate);
    rollback().unwrap();
    assert_eq!(context.read_register(&reg, false).unwrap(), 7u8.into());
    assert_eq!(context.register_ast(&reg).unwrap().evaluate(), 7u8.into());
    assert_eq!(context.read_byte(0x2000, false).unwrap(), 0x11);
    assert!(context.is_register_tainted(&reg).unwrap());
    assert_eq!(original.borrow().get_id(), 0);
}

#[test]
fn a_narrow_before_observation_never_establishes_the_missing_parent_bits() {
    let mut row = instruction(0, 0x91000402, "w0", 7, 7);
    row["registerTransitions"] = json!([{"register":"w0","before":"0x7","after":"0x7"},{"register":"x2","before":"0x0","after":"0x8"},{"register":"pc","before":"0x1000","after":"0x1004"}]);
    let result = AnalysisSession::new(trace(None, vec![row]))
        .explain(target(1, "x2"), Default::default())
        .unwrap();
    assert_eq!(
        result.summary()["status"],
        "completed",
        "{}",
        result.summary()
    );
    assert_eq!(result.summary()["gaps"][0]["executionId"], "1");
    assert_eq!(result.summary()["formula"]["closure"], "unresolved");
}

#[cfg(feature = "z3")]
#[test]
fn opaque_buffer_solving_freezes_observed_external_values_and_reopens() {
    for category in ["ExternalFunction", "Jni", "Svc"] {
        let call = instruction(0, 0xd4000001, "x2", 0, 0);
        let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,"category":category,"name":"opaque","result":"0x11","effectsComplete":true,"nextExecutionId":"2"});
        let mut add = instruction(1, 0x91000401, "x1", 0, 0x12);
        add["sourceLine"] = json!(4);
        let mut store = instruction(2, 0x39000061, "x1", 0x12, 0x12);
        store["sourceLine"] = json!(5);
        store["memoryEvents"] = json!([memory_event("Write", 0x2000, 1, "12")]);
        let mut input = trace(Some(7), vec![call, boundary, add, store]);
        input.header["entryRegisters"]["x3"] = json!("0x2000");
        let artifact = AnalysisSession::new(input)
            .explain(
                Target::Memory {
                    execution: "3".into(),
                    range: ferriton_analysis::MemoryRange {
                        address: "0x2000".into(),
                        size: "1".into(),
                    },
                    observed_bytes: None,
                },
                Default::default(),
            )
            .unwrap();
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            "closed",
            "{}",
            artifact.summary()
        );
        assert_eq!(artifact.check().unwrap()["observationStatus"], "matched");
        let mut bytes = vec![];
        artifact.save(&mut bytes).unwrap();
        let artifact = AnalysisArtifact::open(&mut bytes.as_slice()).unwrap();
        for (value, state) in [("0x12", "SAT"), ("0x13", "UNSAT")] {
            let options=serde_json::from_value(json!({"conditions":[{"subject":{"kind":"formula"},"bitWidth":8,"relation":"eq","value":value}]})).unwrap();
            let solved = artifact.solve(options).unwrap();
            assert_eq!(solved["solverState"], state, "{solved}");
            if state == "SAT" {
                assert_eq!(solved["model"]["outputValue"], "0x12");
                assert_eq!(solved["proofStatus"], "modelValidated");
            }
        }
    }
}

#[cfg(feature = "z3")]
#[test]
fn saved_public_workflow_keeps_every_guard_beyond_the_summary_preview() {
    let mut rows = (0..70)
        .map(|index| instruction(index, 0xb4000040, "x1", 0, 0))
        .collect::<Vec<_>>();
    rows.push(instruction(70, 0x91000401, "x1", 0, 8));
    let artifact = AnalysisSession::new(trace(Some(7), rows))
        .explain(target(71, "x1"), Default::default())
        .unwrap();
    assert_eq!(
        artifact.summary()["formula"]["conditionCount"],
        70,
        "{}",
        artifact.summary()
    );
    assert_eq!(artifact.model()["guards"].as_array().unwrap().len(), 70);
    assert_eq!(artifact.check().unwrap()["observationStatus"], "matched");
    let mut bytes = vec![];
    artifact.save(&mut bytes).unwrap();
    let reopened = AnalysisArtifact::open(&mut bytes.as_slice()).unwrap();
    let options=serde_json::from_value(json!({"conditions":[{"subject":{"kind":"formula"},"bitWidth":64,"relation":"eq","value":"0x14"}]})).unwrap();
    assert_eq!(reopened.solve(options).unwrap()["solverState"], "SAT");
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let control = ferriton_analysis::FormulaControl::new(
        &cancelled,
        std::time::Instant::now() + std::time::Duration::from_secs(30),
    );
    let formula = reopened.formula(control).unwrap();
    let source = reopened.summary()["formula"]["sources"][0]["sourceId"]
        .as_str()
        .unwrap();
    let evaluate = |value: &str| {
        ferriton_analysis::FormulaOperation::Evaluate(
            [(source.to_owned(), value.to_owned())].into(),
        )
    };
    let invalid = formula.derive(evaluate("0"), control).unwrap();
    assert_eq!(invalid["guardsSatisfied"], false);
    assert_eq!(invalid["failedGuards"].as_array().unwrap().len(), 70);
    assert!(invalid["output"].is_null());
    assert!(
        formula
            .derive(evaluate("0x10000000000000000"), control)
            .is_err()
    );
    assert_eq!(
        formula.derive(evaluate("9"), control).unwrap()["output"],
        "0xa"
    );
}

#[test]
fn failed_read_does_not_erase_a_prior_byte_definition() {
    let mut store = instruction(0, 0x39000060, "x0", 0x11, 0x11);
    store["memoryEvents"] = json!([memory_event("Write", 0x2000, 1, "11")]);
    let mut read = instruction(1, 0x39400081, "x1", 0, 0x11);
    read["memoryEvents"] = json!([memory_event("Read", 0x2000, 1, "11")]);
    let mut input = trace(Some(0x11), vec![store, read]);
    input.header["entryRegisters"]["x3"] = json!("0x2000");
    let artifact = AnalysisSession::new(input)
        .explain(
            Target::Memory {
                execution: "2".into(),
                range: ferriton_analysis::MemoryRange {
                    address: "0x2000".into(),
                    size: "1".into(),
                },
                observed_bytes: None,
            },
            Default::default(),
        )
        .unwrap();
    assert_eq!(artifact.summary()["formula"]["value"], "0x11");
    assert_eq!(artifact.summary()["formula"]["closure"], "closed");
    assert_eq!(artifact.summary()["gaps"].as_array().unwrap().len(), 1);
}

#[test]
fn partial_entry_snapshots_continue_without_promoting_unobserved_parent_bits() {
    let mut input = trace(None, vec![instruction(0, 0x91000402, "x2", 0, 8)]);
    input.header["entryRegisters"]["w0"] = json!("0x7");
    let result = AnalysisSession::new(input)
        .explain(target(1, "x2"), Default::default())
        .unwrap();
    assert_eq!(result.summary()["status"], "completed");
    assert_eq!(result.summary()["formula"]["closure"], "unresolved");
    assert!(
        result.summary()["gaps"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("missing_register")
    );
}

#[test]
fn resealed_artifacts_cannot_drop_guards_or_change_the_selected_dependencies() {
    let artifact = AnalysisSession::new(trace(
        Some(7),
        vec![
            instruction(0, 0xb4000040, "x1", 0, 0),
            instruction(1, 0x91000401, "x1", 0, 8),
        ],
    ))
    .explain(target(2, "x1"), Default::default())
    .unwrap();
    let mut bytes = vec![];
    artifact.save(&mut bytes).unwrap();
    let original: Value = serde_json::from_slice(&bytes).unwrap();
    for mutation in ["guards", "selection"] {
        let mut document = original.clone();
        let rows = document["payload"]["rows"].as_array_mut().unwrap();
        if mutation == "guards" {
            for row in rows.iter_mut() {
                if let Some(conditions) = row.get_mut("conditions") {
                    *conditions = json!([]);
                }
            }
            rows.last_mut().unwrap()["formula"]["conditionCount"] = json!(0);
            rows.last_mut().unwrap()["formula"]["conditions"] = json!([]);
        } else {
            rows.last_mut().unwrap()["formula"]["nodeIds"] = json!([]);
        }
        document["sha256"] = json!(ferriton_analysis::wire::settings_digest(
            &document["payload"]
        ));
        let encoded = serde_json::to_vec(&document).unwrap();
        assert!(
            AnalysisArtifact::open(&mut encoded.as_slice()).is_err(),
            "{mutation}"
        );
    }
}

#[test]
fn observed_external_replacement_closes_an_output_after_an_earlier_unknown_effect() {
    for category in ["ExternalFunction", "Jni", "Svc"] {
        let failed = instruction(0, 0, "x0", 7, 0x11);
        let call = instruction(1, 0xd4000001, "x2", 0, 0);
        let boundary = json!({"type":"boundary","sequence":2,"occurrenceId":"50","sourceLine":4,
            "category":category,"name":"opaque","result":"0x11","effectsComplete":true,"nextExecutionId":"3"});
        let mut add = instruction(2, 0x91000401, "x1", 0, 0x12);
        add["sourceLine"] = json!(5);
        let artifact = AnalysisSession::new(trace(Some(7), vec![failed, call, boundary, add]))
            .explain(target(3, "x1"), Default::default())
            .unwrap();
        assert_eq!(artifact.summary()["status"], "completed");
        assert_eq!(artifact.summary()["gaps"].as_array().unwrap().len(), 1);
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            "closed",
            "{}",
            artifact.summary()
        );
        assert_eq!(artifact.summary()["formula"]["unknownSourceCount"], 0);
        assert_eq!(
            artifact.summary()["formula"]["targetDependsOnUnknown"],
            false
        );
        assert_eq!(artifact.check().unwrap()["observationStatus"], "matched");
        let mut encoded = vec![];
        artifact.save(&mut encoded).unwrap();
        assert_eq!(
            AnalysisArtifact::open(&mut encoded.as_slice())
                .unwrap()
                .summary()["formula"]["closure"],
            "closed"
        );
    }
}

#[test]
fn opaque_alias_observations_preserve_unknown_parent_bits() {
    for category in ["ExternalFunction", "Jni", "Svc"] {
        let call = instruction(0, 0xd4000001, "x2", 0, 0);
        let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,
            "category":category,"name":"opaque","registerTransitions":[{"register":"d0","before":"0x11","after":"0x11"}],"nextExecutionId":"2"});
        let mut nop = instruction(1, 0xd503201f, "x2", 0, 0);
        nop["sourceLine"] = json!(4);
        let mut input = trace(Some(7), vec![call, boundary, nop]);
        input.header["entryRegisters"]["q0"] = json!("0x12340000000000000011");
        let session = AnalysisSession::new(input);
        let artifact = session
            .explain(
                Target::Register {
                    execution: "2".into(),
                    register: "q0".into(),
                    offset: 64,
                    width: Some(64),
                },
                Default::default(),
            )
            .unwrap();
        assert_eq!(artifact.summary()["status"], "completed");
        assert!(
            artifact.summary()["formula"]["value"].is_null(),
            "{}",
            artifact.summary()
        );
        assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
        assert_eq!(
            artifact.solve(Default::default()).unwrap()["solverState"],
            "UNKNOWN"
        );
        let low = session
            .explain(target(2, "d0"), Default::default())
            .unwrap();
        assert_eq!(low.summary()["formula"]["value"], "0x0000000000000011");
    }
}

#[test]
fn merged_opaque_calls_preserve_instruction_link_register_writes() {
    for opcode in [0x94000004, 0xd63f0020] {
        let call = instruction(0, opcode, "x30", 0, 0x1004);
        let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,
            "category":"ExternalFunction","name":"opaque","effectsComplete":true,"nextExecutionId":"2"});
        let mut nop = instruction(1, 0xd503201f, "x2", 0, 0);
        nop["sourceLine"] = json!(4);
        let mut input = trace(Some(7), vec![call, boundary, nop]);
        input.header["entryRegisters"]["x30"] = json!("0x0");
        input.header["entryRegisters"]["x1"] = json!("0x1010");
        let artifact = AnalysisSession::new(input)
            .explain(target(2, "x30"), Default::default())
            .unwrap();
        assert_eq!(artifact.summary()["formula"]["value"], "0x0000000000001004");
        assert_eq!(artifact.summary()["formula"]["closure"], "closed");
        assert_eq!(
            artifact.summary()["opaqueCalls"].as_array().unwrap().len(),
            1
        );
        assert_eq!(artifact.summary()["unknownInstructions"], 0);
        let checked = artifact.check().unwrap();
        assert_eq!(checked["observationStatus"], "matched", "{checked}");
    }
}

#[test]
fn merged_opaque_calls_record_the_callee_as_the_branch_destination() {
    for (opcode, old_link, destination) in [
        (0x94000004, 0, 0x1010),
        (0x97ffffff, 0, 0xffc),
        (0xd63f0020, 0, 0x1010),
        (0xd63f03c0, 0x1010, 0x1010),
    ] {
        let mut call = instruction(0, opcode, "x30", old_link, 0x1004);
        call["registerTransitions"][1]["after"] = json!(format!("0x{destination:x}"));
        let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,
            "category":"ExternalFunction","name":"opaque","effectsComplete":true,"nextExecutionId":"2"});
        let mut nop = instruction(1, 0xd503201f, "x2", 0, 0);
        nop["sourceLine"] = json!(4);
        let mut input = trace(Some(7), vec![call, boundary, nop]);
        input.header["entryRegisters"]["x30"] = json!(format!("0x{old_link:x}"));
        input.header["entryRegisters"]["x1"] = json!("0x1010");
        let artifact = AnalysisSession::new(input)
            .influence(vec!["x1".into()], vec![], ("1", "2"), Default::default())
            .unwrap();
        assert_eq!(
            artifact.summary()["status"],
            "completed",
            "{}",
            artifact.summary()
        );
        let nodes = artifact.nodes();
        let branch = nodes
            .iter()
            .find(|node| node["kind"] == "recordedBranch")
            .unwrap();
        assert_eq!(branch["destination"], format!("0x{destination:x}"));
    }
}

#[test]
fn restricted_intervals_recover_prior_memory_from_recorded_reads() {
    let mut store = instruction(0, 0x39000060, "x0", 0xaa, 0xaa);
    store["memoryEvents"] = json!([memory_event("Write", 0x2001, 1, "aa")]);
    let mut load = instruction(2, 0x39400061, "x1", 0, 0xaa);
    load["registerTransitions"]
        .as_array_mut()
        .unwrap()
        .push(json!({"register":"x3","before":"0x2001","after":"0x2001"}));
    load["memoryEvents"] = json!([memory_event("Read", 0x2001, 1, "aa")]);
    let artifact = AnalysisSession::new(trace(
        Some(0xaa),
        vec![store, instruction(1, 0xd503201f, "x2", 0, 0), load],
    ))
    .explain(
        target(3, "x1"),
        ExplainOptions {
            start_execution: Some("2".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        artifact.summary()["status"],
        "completed",
        "{}",
        artifact.summary()
    );
    assert_eq!(
        artifact.summary()["unknownInstructions"],
        0,
        "{}",
        artifact.summary()
    );
    assert_eq!(artifact.summary()["formula"]["value"], "0x00000000000000aa");
}

#[test]
fn restricted_intervals_do_not_invent_zero_for_unobserved_memory() {
    let artifact = AnalysisSession::new(trace(
        Some(0xaa),
        vec![
            instruction(0, 0x39000060, "x0", 0xaa, 0xaa),
            instruction(1, 0xd503201f, "x2", 0, 0),
        ],
    ))
    .explain(
        Target::Memory {
            execution: "2".into(),
            range: ferriton_analysis::MemoryRange {
                address: "0x2001".into(),
                size: "1".into(),
            },
            observed_bytes: None,
        },
        ExplainOptions {
            start_execution: Some("2".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        artifact.summary()["formula"]["value"].is_null(),
        "{}",
        artifact.summary()
    );
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
}

#[test]
fn recorded_start_provenance_survives_session_slicing() {
    for (start, position) in [("1", 64), ("2", 65)] {
        let mut input = trace(
            None,
            vec![
                instruction(0, 0xd503201f, "x2", 0, 0),
                instruction(1, 0xd503201f, "x2", 0, 0),
            ],
        );
        input.header["startingState"] = json!({"mode":"recorded-pre-state","memory":"recorded-reads",
            "exclusiveMonitor":"unknown","flags":"native-from-interval","unknownFlags":[],
            "globalPosition":64,"originalEntryExecutionId":"0"});
        let artifact = AnalysisSession::new(input)
            .explain(
                Target::Memory {
                    execution: "2".into(),
                    range: ferriton_analysis::MemoryRange {
                        address: "0x2001".into(),
                        size: "1".into(),
                    },
                    observed_bytes: None,
                },
                ExplainOptions {
                    start_execution: Some(start.into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            artifact.summary()["status"],
            "completed",
            "{}",
            artifact.summary()
        );
        assert!(
            artifact.summary()["formula"]["value"].is_null(),
            "{}",
            artifact.summary()
        );
        let input = artifact
            .rows
            .iter()
            .find(|row| row["type"] == "input")
            .unwrap();
        assert_eq!(input["startingState"]["globalPosition"], position);
        assert_eq!(input["startingState"]["originalEntryExecutionId"], "0");
        assert!(
            !artifact.summary()["formula"]["limitations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value == "zeroInitializedVirtualMemory")
        );
    }
}

#[test]
fn restricted_intervals_keep_stored_bytes_and_adjacent_unknown_memory() {
    let mut store = instruction(1, 0x39000060, "x0", 0xaa, 0xaa);
    store["registerTransitions"]
        .as_array_mut()
        .unwrap()
        .push(json!({"register":"x3","before":"0x2001","after":"0x2001"}));
    let artifact = AnalysisSession::new(trace(
        None,
        vec![instruction(0, 0xd503201f, "x2", 0, 0), store],
    ))
    .explain(
        Target::Memory {
            execution: "2".into(),
            range: ferriton_analysis::MemoryRange {
                address: "0x2001".into(),
                size: "2".into(),
            },
            observed_bytes: None,
        },
        ExplainOptions {
            start_execution: Some("2".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        artifact.summary()["status"],
        "completed",
        "{}",
        artifact.summary()
    );
    assert_eq!(artifact.summary()["unknownInstructions"], 0);
    assert_eq!(artifact.summary()["formula"]["bytes"][0]["value"], "0xaa");
    assert!(artifact.summary()["formula"]["bytes"][1]["value"].is_null());
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
}

#[test]
fn unmodeled_partial_write_gaps_survive_later_byte_observations() {
    let mut store = instruction(0, 0, "x0", 0x2211, 0x2211);
    store["memoryEvents"] = json!([memory_event("Write", 0x2000, 4, "11")]);
    let mut load = instruction(1, 0x39400461, "x1", 0, 0x22);
    load["memoryEvents"] = json!([memory_event("Read", 0x2001, 1, "22")]);
    let mut input = trace(Some(0x2211), vec![store, load]);
    input.header["entryRegisters"]["x3"] = json!("0x2000");
    let artifact = AnalysisSession::new(input)
        .explain(target(2, "x1"), Default::default())
        .unwrap();
    assert_eq!(artifact.summary()["status"], "completed");
    assert_eq!(artifact.summary()["formula"]["value"], "0x0000000000000022");
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
    assert!(
        !artifact.explanation()["gaps"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        artifact
            .nodes()
            .iter()
            .any(|node| node["kind"] == "unknownSource"
                && node["address"] == "0x2001"
                && node["provenance"]["executionId"] == "1")
    );
    assert_eq!(
        artifact.solve(Default::default()).unwrap()["solverState"],
        "UNKNOWN"
    );
    let mut bytes = vec![];
    artifact.save(&mut bytes).unwrap();
    assert_eq!(
        AnalysisArtifact::open(&mut bytes.as_slice())
            .unwrap()
            .explanation(),
        artifact.explanation()
    );
}

#[test]
fn influence_resolves_simd_and_case_aliases() {
    for alias in ["d0", "D0", "q0", "v0"] {
        let mut input = trace(Some(7), vec![instruction(0, 0x9e660001, "x1", 0, 17)]);
        input.header["entryRegisters"]["q0"] = json!("0x11");
        let artifact = AnalysisSession::new(input)
            .influence(vec![alias.into()], vec![], ("1", "1"), Default::default())
            .unwrap();
        let outputs = artifact.summary()["influence"]["outputs"]
            .as_array()
            .unwrap();
        let x1 = outputs
            .iter()
            .find(|node| node["register"] == "x1")
            .unwrap();
        assert_eq!(
            x1["influence"],
            "definite",
            "{alias}: {}",
            artifact.summary()
        );
    }
    let artifact =
        AnalysisSession::new(trace(Some(7), vec![instruction(0, 0x91000401, "x1", 0, 8)]))
            .influence(vec!["X0".into()], vec![], ("1", "1"), Default::default())
            .unwrap();
    assert!(
        artifact.summary()["influence"]["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["register"] == "x1" && node["influence"] == "definite")
    );
}

#[test]
fn unmodeled_partial_write_origins_survive_failed_reads_and_end_at_precise_overwrites() {
    for overwrite in [false, true] {
        let mut store = instruction(0, 0, "x0", 0x2211, 0x2211);
        store["memoryEvents"] = json!([memory_event("Write", 0x2000, 4, "11")]);
        let mut read = instruction(1, 0x39400081, "x1", 0, 0x22);
        read["memoryEvents"] = json!([memory_event("Read", 0x2001, 1, "22")]);
        let mut rows = vec![store, read];
        if overwrite {
            let mut exact = instruction(2, 0x39000462, "x2", 0, 0);
            exact["memoryEvents"] = json!([memory_event("Write", 0x2001, 1, "00")]);
            rows.push(exact);
        }
        let execution = rows.len().to_string();
        let mut input = trace(Some(0x2211), rows);
        input.header["entryRegisters"]["x3"] = json!("0x2000");
        let artifact = AnalysisSession::new(input)
            .explain(
                Target::Memory {
                    execution,
                    range: ferriton_analysis::MemoryRange {
                        address: "0x2001".into(),
                        size: "1".into(),
                    },
                    observed_bytes: None,
                },
                Default::default(),
            )
            .unwrap();
        assert_eq!(artifact.summary()["status"], "completed");
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            if overwrite { "closed" } else { "unresolved" }
        );
        if !overwrite {
            assert!(
                artifact
                    .nodes()
                    .iter()
                    .any(|node| node["kind"] == "unknownSource"
                        && node["address"] == "0x2001"
                        && node["provenance"]["executionId"] == "1")
            );
        }
        let checked = artifact.check().unwrap();
        if overwrite {
            assert_eq!(checked["observationStatus"], "matched", "{checked}");
        } else {
            assert_eq!(checked["error"]["code"], "unknown_data", "{checked}");
            assert_eq!(
                artifact.solve(Default::default()).unwrap()["solverState"],
                "UNKNOWN"
            );
        }
    }
}

#[test]
fn memory_output_explanations_include_untouched_virtual_zero_bytes() {
    let mut store = instruction(0, 0x39000060, "x0", 0x11, 0x11);
    store["memoryEvents"] = json!([memory_event("Write", 0x2000, 1, "11")]);
    let mut input = trace(Some(0x11), vec![store]);
    input.header["entryRegisters"]["x3"] = json!("0x2000");
    let artifact = AnalysisSession::new(input)
        .explain(
            Target::Memory {
                execution: "1".into(),
                range: ferriton_analysis::MemoryRange {
                    address: "0x2000".into(),
                    size: "2".into(),
                },
                observed_bytes: None,
            },
            Default::default(),
        )
        .unwrap();
    let explanation = artifact.explanation();
    assert_eq!(explanation["value"], "0x0011");
    let gaps = explanation["gaps"].as_array().unwrap();
    assert!(gaps.is_empty(), "{explanation}");
    let mut encoded = vec![];
    artifact.save(&mut encoded).unwrap();
    assert_eq!(
        AnalysisArtifact::open(&mut encoded.as_slice())
            .unwrap()
            .explanation(),
        explanation
    );
}

#[test]
fn batch_preserves_versions_order_shared_roots_and_guard_prefixes() {
    let mut first = instruction(0, 0xb9000060, "x0", 0x2211, 0x2211);
    first["memoryEvents"] = json!([memory_event("Write", 0x2000, 4, "11220000")]);
    let branch = instruction(1, 0xb4000040, "x1", 0, 0);
    let mut second = instruction(2, 0x39000460, "x0", 0x2211, 0x2211);
    second["memoryEvents"] = json!([memory_event("Write", 0x2001, 1, "11")]);
    let mut input = trace(Some(0x2211), vec![first, branch, second]);
    input.header["entryRegisters"]["x3"] = json!("0x2000");
    let memory = |execution: &str, size: &str| Target::Memory {
        execution: execution.into(),
        range: ferriton_analysis::MemoryRange {
            address: "0x2000".into(),
            size: size.into(),
        },
        observed_bytes: None,
    };
    let targets = vec![
        memory("3", "2"),
        memory("1", "2"),
        memory("3", "1"),
        target(1, "x0"),
        memory("1", "2"),
    ];
    let session = AnalysisSession::new(input);
    let result = session
        .explain_many(targets.clone(), Default::default())
        .unwrap();
    assert_eq!(
        result.summary()["status"],
        "completed",
        "{}",
        result.summary()
    );
    assert_eq!(result.summary()["replayedInstructions"], 3);
    assert_eq!(
        result.summary()["graph"]["nodeCount"],
        result.nodes().count()
    );
    let outputs = result.outputs();
    assert_eq!(outputs.len(), targets.len());
    let new = &outputs[0]["formula"];
    let old = &outputs[1]["formula"];
    assert_eq!(new["value"], "0x1111");
    assert_eq!(old["value"], "0x2211");
    assert_eq!(old["bytes"][0]["root"], new["bytes"][0]["root"]);
    assert_ne!(old["bytes"][1]["root"], new["bytes"][1]["root"]);
    assert_eq!(new["bytes"][0]["root"], outputs[2]["formula"]["root"]);
    assert_eq!(old["root"], outputs[4]["formula"]["root"]);
    assert_ne!(outputs[1]["targetId"], outputs[4]["targetId"]);
    assert_eq!(old["conditionCount"], 0);
    assert_eq!(new["conditionCount"], 1);
    assert_eq!(old["addressGuardCount"], 1);
    assert_eq!(new["addressGuardCount"], 2);
    for (index, target) in targets.into_iter().enumerate() {
        let single = session
            .explain(
                target,
                ExplainOptions {
                    start_execution: Some("1".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let formula = &outputs[index]["formula"];
        for key in [
            "value",
            "closure",
            "formulaStatus",
            "conditionCount",
            "addressGuardCount",
        ] {
            assert_eq!(
                formula[key],
                single.summary()["formula"][key],
                "output {index} {key}"
            );
        }
        assert_eq!(
            result.explanation(index).unwrap()["value"],
            formula["value"]
        );
        let model = result.model(index).unwrap();
        assert_eq!(
            model["guards"].as_array().unwrap().len(),
            single.model()["guards"].as_array().unwrap().len()
        );
        let checked = ferriton_analysis::check_model(
            &model,
            &std::sync::atomic::AtomicBool::new(false),
            std::time::Instant::now() + std::time::Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(checked["observationStatus"], "matched", "{checked}");
    }
}

#[test]
fn batch_keeps_virtual_zero_separate_from_raw_memory_observation() {
    let mut row = instruction(0, 0x39000060, "x0", 0x11, 0x11);
    row["memoryEvents"] = json!([memory_event("Write", 0x2000, 1, "11")]);
    let mut input = trace(Some(0x11), vec![row]);
    input.header["entryRegisters"]["x3"] = json!("0x2000");
    let session = AnalysisSession::new(input);
    let batch = session
        .explain_many(
            vec![Target::Memory {
                execution: "1".into(),
                range: ferriton_analysis::MemoryRange {
                    address: "0x2000".into(),
                    size: "2".into(),
                },
                observed_bytes: Some(vec![false, false]),
            }],
            Default::default(),
        )
        .unwrap();

    let formula = &batch.outputs()[0]["formula"];
    assert_eq!(
        formula["observationStatus"],
        "unavailable",
        "{}",
        batch.outputs()[0]
    );
    assert_eq!(formula["value"], Value::Null);
    assert_eq!(formula["bytes"][0]["value"], Value::Null);
    assert_eq!(formula["bytes"][1]["value"], Value::Null);
    assert_eq!(formula["bytes"][0]["virtualValue"], "0x11");
    assert_eq!(formula["bytes"][1]["virtualValue"], "0x00");
    assert_eq!(batch.model(0).unwrap()["observationStatus"], "unavailable");
    let checked = ferriton_analysis::check_model(
        &batch.model(0).unwrap(),
        &std::sync::atomic::AtomicBool::new(false),
        std::time::Instant::now() + std::time::Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(checked["observationStatus"], "failed");
    assert_eq!(checked["error"]["code"], "unknown_data");
}

#[test]
fn batch_localizes_missing_outputs_and_failed_native_effects() {
    let rows = vec![
        instruction(0, 0x91000401, "x1", 0, 0x99),
        instruction(1, 0x91000802, "x2", 0, 9),
    ];
    let session = AnalysisSession::new(trace(Some(7), rows));
    let batch = session
        .explain_many(
            vec![
                target(2, "x1"),
                target(1, "x4"),
                target(2, "x2"),
                Target::Register {
                    execution: "2".into(),
                    register: "w2".into(),
                    offset: 1,
                    width: Some(3),
                },
            ],
            Default::default(),
        )
        .unwrap();
    let out = batch.outputs();
    assert_eq!(out[0]["formula"]["closure"], "unresolved");
    assert_eq!(out[1]["formula"]["value"], Value::Null);
    assert_eq!(out[1]["formula"]["observationStatus"], "unavailable");
    assert_eq!(out[2]["formula"]["closure"], "closed");
    assert_eq!(out[2]["formula"]["unknownSourceCount"], 0);
    assert_eq!(out[3]["formula"]["value"], "0x4");
    assert_eq!(out[3]["slice"]["closure"], "closed");
    assert!(
        !batch.explanation(0).unwrap()["gaps"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        batch.explanation(2).unwrap()["gaps"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(batch.model(4).is_err());
}

#[test]
fn batch_rejects_invalid_targets_and_honors_shared_execution_and_cancellation_limits() {
    let session = AnalysisSession::new(trace(
        Some(7),
        vec![
            instruction(0, 0x91000401, "x1", 0, 8),
            instruction(1, 0x91000802, "x2", 0, 9),
        ],
    ));
    assert!(session.explain_many(vec![], Default::default()).is_err());
    assert!(
        session
            .explain_many(vec![target(1, "invalid")], Default::default())
            .is_err()
    );
    assert!(
        session
            .explain_many(vec![target(3, "x1")], Default::default())
            .is_err()
    );
    let mut opts = ExplainOptions::default();
    opts.limits.executions = 1;
    assert!(
        session
            .explain_many(vec![target(1, "x1"), target(2, "x2")], opts)
            .is_err()
    );
    assert!(
        session
            .explain_many_controlled(
                vec![target(1, "x1")],
                Default::default(),
                &std::sync::atomic::AtomicBool::new(true)
            )
            .unwrap_err()
            .starts_with("cancelled:")
    );
}

#[cfg(feature = "native-test-hooks")]
#[test]
fn batch_executes_each_instruction_once_for_many_outputs() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let count = Arc::new(AtomicUsize::new(0));
    let counter = count.clone();
    let hook = ferriton_analysis::NativeHook::new(move |stage, _, _, _| {
        if stage == "instruction" {
            counter.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    });
    let input = trace(
        Some(7),
        vec![
            instruction(0, 0x91000401, "x1", 0, 8),
            instruction(1, 0x91000802, "x2", 0, 9),
        ],
    );
    let reads = input.reads.clone();
    let session = AnalysisSession::new(input);
    let mut options = ExplainOptions::default();
    options.limits.nodes = 256;
    let result = ferriton_analysis::with_test_hook(Some(hook), || {
        session.explain_many((0..512).map(|i| target(1 + i % 2, "x1")).collect(), options)
    })
    .unwrap();
    assert_eq!(result.outputs().len(), 512);
    assert_eq!(reads.get(), 1);
    assert!(result.nodes().count() < 256);
    assert_eq!(count.load(Ordering::Relaxed), 2);
}

#[test]
fn batch_keeps_full_guard_prefixes_beyond_preview_without_replay() {
    let rows = (0..70)
        .map(|index| instruction(index, 0xb4000040, "x1", 0, 0))
        .collect();
    let batch = AnalysisSession::new(trace(Some(7), rows))
        .explain_many(vec![target(70, "x0"), target(2, "x0")], Default::default())
        .unwrap();
    assert_eq!(batch.evidence().count(), 70);
    assert_eq!(batch.settings()["targets"][0]["execution"], "70");
    assert_eq!(batch.guards(1).unwrap().len(), 2);
    assert_eq!(batch.guards(0).unwrap().len(), 70);
    assert_eq!(
        batch.model(0).unwrap()["guards"].as_array().unwrap().len(),
        70
    );
    assert_eq!(
        batch.formula(0).unwrap()["root"],
        batch.formula(1).unwrap()["root"]
    );
    assert_eq!(
        batch.slice(0).unwrap()["nodeIds"],
        batch.slice(1).unwrap()["nodeIds"]
    );
    assert_eq!(batch.gaps(0).unwrap().count(), 0);
}

#[test]
fn batch_retains_only_committed_targets_when_replay_stops() {
    let mut second = instruction(1, 0x91000802, "x2", 0, 9);
    second["diagnostics"] = json!(["incomplete evidence"]);
    let batch = AnalysisSession::new(trace(
        Some(7),
        vec![instruction(0, 0x91000401, "x1", 0, 8), second],
    ))
    .explain_many(vec![target(2, "x2"), target(1, "x1")], Default::default())
    .unwrap();
    assert_eq!(batch.summary()["diagnostic"]["code"], "input_diagnostics");
    assert_eq!(batch.formula(0).unwrap()["formulaStatus"], "unavailable");
    assert_eq!(batch.formula(1).unwrap()["closure"], "closed");
    assert_eq!(batch.formula(1).unwrap()["value"], "0x0000000000000008");
    assert_eq!(batch.evidence().count(), 1);
}
