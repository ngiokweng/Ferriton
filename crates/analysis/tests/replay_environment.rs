//! Replay state persists without snapshots or complete memory observations.

use ferriton_analysis::{AnalysisArtifact, AnalysisSession, MemoryRange, Target, TraceSource};
use serde_json::{Value, json};

struct Trace {
    entry: Value,
    rows: Vec<Value>,
}

impl TraceSource for Trace {
    fn header(&self) -> Result<Value, String> {
        Ok(
            json!({"type":"header","format":"nggtui2-analysis-input","schemaVersion":1,
            "architecture":"aarch64","byteOrder":"little","traceId":"environment","scopeId":"environment",
            "entryExecutionId":"1","endExecutionId":self.rows.iter().filter(|r|r["type"]=="instruction").count().to_string(),
            "entryRegisters":self.entry}),
        )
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
    fn read_records(&self, start: usize, count: usize, _: usize) -> Result<Vec<Value>, String> {
        Ok(self.rows[start..start + count].to_vec())
    }
}

fn instruction(index: usize, code: u32, changes: &[(&str, u64, u64)]) -> Value {
    let pc = 0x1000 + index as u64 * 4;
    let mut changes: Vec<_> = changes.iter().map(|(name,before,after)|
        json!({"register":name,"before":format!("0x{before:x}"),"after":format!("0x{after:x}")})).collect();
    changes
        .push(json!({"register":"pc","before":format!("0x{pc:x}"),"after":format!("0x{:x}",pc+4)}));
    json!({"type":"instruction","sequence":index,"executionId":(index+1).to_string(),"sourceLine":index+2,
        "absoluteAddress":format!("0x{pc:x}"),"traceOffset":format!("0x{pc:x}"),
        "instructionBytes":code.to_le_bytes().iter().map(|b|format!("{b:02x}")).collect::<String>(),
        "disassembly":"recorded instruction","registerTransitions":changes,"memoryEvents":[],"diagnostics":[],
        "nextRecordedPc":format!("0x{:x}",pc+4)})
}

fn trace(mut entry: Value, rows: Vec<Value>) -> Trace {
    entry["pc"] = json!("0x1000");
    Trace { entry, rows }
}

fn register(execution: usize, name: &str) -> Target {
    Target::Register {
        execution: execution.to_string(),
        register: name.into(),
        offset: 0,
        width: None,
    }
}

fn memory(execution: usize, address: u64, size: u64) -> Target {
    Target::Memory {
        execution: execution.to_string(),
        range: MemoryRange {
            address: format!("0x{address:x}"),
            size: size.to_string(),
        },
        observed_bytes: None,
    }
}

fn explain(input: Trace, target: Target) -> AnalysisArtifact {
    AnalysisSession::new(input)
        .explain(target, Default::default())
        .unwrap()
}

fn assert_native(artifact: &AnalysisArtifact) {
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
    assert_eq!(
        artifact.summary()["formula"]["closure"],
        "closed",
        "{}",
        artifact.summary()
    );
    assert_eq!(artifact.check().unwrap()["observationStatus"], "matched");
}

fn event(direction: &str, address: u64, size: u64, observed: &str) -> Value {
    json!({"direction":direction,"address":format!("0x{address:x}"),"declaredSize":size,
        "observedBytes":observed,"sourceLine":2,"rawHeader":"original memory header","rawDump":"original dump","diagnostics":[]})
}

#[test]
fn unsnapshotted_mrs_uses_defaults_and_observed_implementation_values() {
    for (encoding, observed) in [
        (0xd807, 4),
        (0xd807, 7),
        (0xd801, 0x8444c004),
        (0xde82, 0x12345678),
    ] {
        let artifact = explain(
            trace(
                json!({"x5":"0x6f21104c40"}),
                vec![instruction(
                    0,
                    0xd5200005 | (encoding << 5),
                    &[("x5", 0x6f21104c40, observed)],
                )],
            ),
            register(1, "x5"),
        );
        assert_native(&artifact);
        assert_eq!(
            artifact.summary()["formula"]["value"],
            format!("0x{observed:016x}")
        );
    }
    let artifact = explain(
        trace(json!({}), vec![instruction(0, 0xd53b00e5, &[])]),
        register(1, "x5"),
    );
    assert_native(&artifact);
    assert_eq!(artifact.summary()["formula"]["value"], "0x0000000000000004");
}

#[test]
fn dc_zva_uses_learned_block_size_without_write_events() {
    for bs in [2, 4, 7, 9] {
        let size = 4u64 << bs;
        let end = 0x2000 + size;
        for offset in [0, 1, size / 2, size, size + 1] {
            let artifact = explain(
                trace(
                    json!({"x0":"0xab","x1":"0x1fff","x2":format!("0x{end:x}"),"x3":"0x2005","x5":"0"}),
                    vec![
                        instruction(0, 0xd53b00e5, &[("x5", 0, bs)]),
                        instruction(1, 0x39000020, &[]), // STRB W0, [X1]
                        instruction(2, 0x39000040, &[]),
                        instruction(3, 0x39000060, &[]),
                        instruction(4, 0xd50b7423, &[]),
                    ],
                ),
                memory(5, 0x1fff + offset, 1),
            );
            assert_native(&artifact);
            assert_eq!(
                artifact.summary()["formula"]["value"],
                if offset == 0 || offset == size + 1 {
                    "0xab"
                } else {
                    "0x00"
                },
                "BS={bs} offset={offset}"
            );
        }
    }
}

#[test]
fn explicit_system_state_is_validated_and_drives_dc_zva() {
    let artifact = explain(
        trace(
            json!({"dczid_el0":"0x7","x3":"0x2101"}),
            vec![instruction(0, 0xd50b7423, &[])],
        ),
        memory(1, 0x21f0, 16),
    );
    assert_native(&artifact);
    let inconsistent = explain(
        trace(
            json!({"dczid_el0":"0x7","x5":"0"}),
            vec![instruction(0, 0xd53b00e5, &[("x5", 0, 4)])],
        ),
        register(1, "x5"),
    );
    assert_eq!(inconsistent.summary()["unknownInstructions"], 1);
}

#[test]
fn ordinary_stores_loads_and_partial_events_share_the_virtual_image() {
    for partial in [false, true] {
        let mut store = instruction(0, 0xb9000060, &[]);
        if partial {
            store["memoryEvents"] = json!([event("Write", 0x2000, 4, "11")]);
        }
        let artifact = explain(
            trace(
                json!({"x0":"0x2211","x3":"0x2000","x1":"0"}),
                vec![store, instruction(1, 0x39400461, &[("x1", 0, 0x22)])],
            ),
            register(2, "x1"),
        );
        assert_native(&artifact);
        assert_eq!(artifact.summary()["formula"]["value"], "0x0000000000000022");
    }
}

#[test]
fn sparse_memory_defaults_to_zero_across_the_address_space() {
    for address in [0, 0x702154cc80, u64::MAX] {
        let artifact = explain(
            trace(
                json!({"x3":format!("0x{address:x}"),"x1":"0x99"}),
                vec![instruction(0, 0x39400061, &[("x1", 0x99, 0)])],
            ),
            register(1, "x1"),
        );
        assert_native(&artifact);
        assert_eq!(artifact.summary()["formula"]["value"], "0x0000000000000000");
    }
}

#[test]
fn msr_mrs_and_encoded_register_aliases_retain_symbolic_dependencies() {
    for (name, encoding, value) in [
        ("tpidr_el0", 0xde82, 0x1234),
        ("fpcr", 0xda20, 0x400000),
        ("s3_7_c15_c15_7", 0xffff, 0xabc),
    ] {
        let artifact = explain(
            trace(
                json!({"x0":format!("0x{value:x}"),"x1":"0"}),
                vec![
                    instruction(0, 0xd5000000 | (encoding << 5), &[]),
                    instruction(1, 0xd5200001 | (encoding << 5), &[("x1", 0, value)]),
                ],
            ),
            register(2, "x1"),
        );
        assert_native(&artifact);
        assert_eq!(
            artifact.summary()["formula"]["value"],
            format!("0x{value:016x}"),
            "{name}"
        );
        assert!(artifact.nodes().iter().any(|n| n["sourceId"] == "entry:x0"));
    }
}

#[test]
fn repeated_counter_reads_can_refresh_observed_hardware_values() {
    let artifact = explain(
        trace(
            json!({"x0":"0","x1":"0"}),
            vec![
                instruction(0, 0xd53be040, &[("x0", 0, 100)]),
                instruction(1, 0xd53be041, &[("x1", 0, 125)]),
            ],
        ),
        register(2, "x1"),
    );
    assert_native(&artifact);
    assert_eq!(artifact.summary()["formula"]["value"], "0x000000000000007d");
}

#[test]
fn implicit_controls_follow_native_msr_updates() {
    let artifact = explain(
        trace(
            json!({"x0":"0x1000000","x2":"0x11223344","x3":"0x2000","x1":"0"}),
            vec![
                instruction(0, 0xb9000062, &[]), // Little-endian STR W2, [X3]
                instruction(1, 0xd5181000, &[]), // MSR SCTLR_EL1, X0 (E0E)
                instruction(2, 0xb9400061, &[("x1", 0, 0x44332211)]),
            ],
        ),
        register(3, "x1"),
    );
    assert_native(&artifact);
    assert_eq!(artifact.summary()["formula"]["value"], "0x0000000044332211");
}

#[test]
fn cache_tlb_barrier_and_wait_operations_do_not_require_memory_events() {
    let words = [
        0xd50b7b23, // DC CVAU, X3
        0xd50b7523, // IC IVAU, X3
        0xd508751f, // IC IALLU
        0xd508871f, // TLBI VMALLE1
        0xd5088723, // TLBI VAE1, X3
        0xd5033b9f, 0xd5033bbf, 0xd5033fdf, // DSB, DMB, ISB
        0xd503205f, 0xd503207f, // WFE, WFI
        0xd50320ff, 0xd503229f, 0xd503245f, // XPACLRI, CSDB, BTI C
    ];
    for word in words {
        let artifact = explain(
            trace(
                json!({"x3":"0x2000","x30":"0x1234"}),
                vec![instruction(0, word, &[])],
            ),
            memory(1, 0x2000, 1),
        );
        assert_eq!(
            artifact.summary()["unknownInstructions"],
            0,
            "opcode: {word:08x}, {}",
            artifact.summary()["gaps"]
        );
        assert_native(&artifact);
    }
}

#[test]
fn contradictory_memory_evidence_still_rejects_native_execution() {
    for direction in ["Read", "Write"] {
        let mut first = instruction(0, 0x39000060, &[]);
        let mut second = instruction(1, 0x39400061, &[("x1", 0, 0x11)]);
        if direction == "Read" {
            second["memoryEvents"] = json!([event(direction, 0x2000, 1, "22")]);
        } else {
            first["memoryEvents"] = json!([event(direction, 0x2000, 1, "22")]);
        }
        let artifact = explain(
            trace(
                json!({"x0":"0x11","x3":"0x2000","x1":"0"}),
                vec![first, second],
            ),
            register(2, "x1"),
        );
        assert!(
            artifact.summary()["unknownInstructions"].as_u64().unwrap() > 0,
            "{}",
            artifact.summary()
        );
    }
}

#[test]
fn general_registers_are_not_invented_by_system_state_defaults() {
    let artifact = explain(
        trace(
            json!({"x1":"0"}),
            vec![instruction(0, 0x91000401, &[("x1", 0, 1)])],
        ),
        register(1, "x1"),
    );
    assert_eq!(artifact.summary()["unknownInstructions"], 1);
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
}

#[test]
fn unobserved_opaque_memory_never_reverts_to_initial_zero() {
    let boundary = json!({"type":"boundary","sequence":1,"occurrenceId":"50","sourceLine":3,
        "category":"ExternalFunction","name":"opaque","effectsComplete":false,"nextExecutionId":"2"});
    let mut load = instruction(1, 0x39400261, &[("x1", 0, 0x11)]); // LDRB W1, [X19]
    load["sourceLine"] = json!(4);
    let artifact = explain(
        trace(
            json!({"x0":"0x11","x3":"0x2000","x19":"0x2000","x1":"0"}),
            vec![instruction(0, 0x39000060, &[]), boundary, load],
        ),
        register(2, "x1"),
    );
    assert_eq!(
        artifact.summary()["formula"]["closure"],
        "unresolved",
        "{}",
        artifact.summary()
    );
    assert!(
        artifact
            .nodes()
            .iter()
            .any(|n| n["kind"] == "unknownSource" && n["value"].is_null())
    );
}

#[test]
fn observed_system_inputs_keep_explicit_taint_sources() {
    let artifact = AnalysisSession::new(trace(
        json!({"x5":"0"}),
        vec![instruction(0, 0xd53b00e5, &[("x5", 0, 7)])],
    ))
    .influence(
        vec!["dczid_el0".into()],
        vec![],
        ("1", "1"),
        Default::default(),
    )
    .unwrap();
    assert_eq!(artifact.summary()["unknownInstructions"], 0);
    assert!(
        artifact.summary()["influence"]["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["register"] == "x5" && node["influence"] == "definite"),
        "{}",
        artifact.summary()
    );
}

#[test]
fn rejected_native_candidates_do_not_commit_learned_system_state() {
    let artifact = explain(
        trace(
            json!({"x0":"0xab","x1":"0","x2":"0x2100","x3":"0x2005","x5":"0"}),
            vec![
                instruction(0, 0x39000040, &[]), // A byte inside BS=7, outside BS=4.
                instruction(1, 0xd53b00e5, &[("x5", 0, 7), ("x1", 0, 1)]), // Unrelated mismatch rejects the candidate.
                instruction(2, 0xd50b7423, &[]),
            ],
        ),
        memory(3, 0x2100, 1),
    );
    assert_eq!(
        artifact.summary()["unknownInstructions"],
        1,
        "{}",
        artifact.summary()
    );
    assert_eq!(artifact.summary()["formula"]["closure"], "closed");
    assert_eq!(artifact.summary()["formula"]["value"], "0xab");
}

#[test]
fn unknown_system_writes_require_an_observation_or_native_overwrite() {
    for overwrite in [false, true] {
        let mut rows = vec![instruction(0, 0xd51b4400, &[])]; // MSR FPCR, X0; X0 is unknown.
        if overwrite {
            rows.push(instruction(1, 0xd51b4401, &[])); // MSR FPCR, X1.
        }
        let end = rows.len();
        rows.push(instruction(end, 0xd53b4402, &[("x2", 0, 0)]));
        let artifact = explain(
            trace(json!({"x1":"0","x2":"0"}), rows),
            register(end + 1, "x2"),
        );
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            if overwrite { "closed" } else { "unresolved" },
            "{}",
            artifact.summary()
        );
        assert_eq!(
            artifact.summary()["unknownInstructions"],
            if overwrite { 1 } else { 2 }
        );
    }
}

#[test]
fn unbounded_unknown_effects_invalidate_untouched_virtual_memory() {
    let artifact = explain(
        trace(json!({}), vec![instruction(0, 0xffffffff, &[])]),
        memory(1, 0x702154cc80, 1),
    );
    assert_eq!(artifact.summary()["unknownInstructions"], 1);
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
    assert!(artifact.summary()["formula"]["value"].is_null());
    let system = explain(
        trace(json!({}), vec![instruction(0, 0xffffffff, &[])]),
        register(1, "s3_7_c15_c15_7"),
    );
    assert_eq!(system.summary()["formula"]["closure"], "unresolved");
}

#[test]
fn failed_unobserved_stores_invalidate_the_possible_write_range() {
    for (entry, changes) in [
        (json!({"x3":"0x2000"}), vec![]),
        (
            json!({"x0":"0x11","x1":"0","x3":"0x2000"}),
            vec![("x1", 0, 1)],
        ),
    ] {
        let artifact = explain(
            trace(entry.clone(), vec![instruction(0, 0x39000060, &changes)]),
            memory(1, 0x2000, 1),
        );
        assert_eq!(artifact.summary()["unknownInstructions"], 1);
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            "unresolved",
            "{}",
            artifact.summary()
        );
        assert!(artifact.summary()["formula"]["value"].is_null());
        let outside = explain(
            trace(entry, vec![instruction(0, 0x39000060, &changes)]),
            memory(1, 0x2001, 1),
        );
        assert_eq!(outside.summary()["formula"]["closure"], "closed");
    }
}

#[test]
fn fallback_dc_zva_preserves_deterministic_zeroes_despite_unrelated_mismatch() {
    for address in [0x2000, 0x203f] {
        let artifact = explain(
            trace(
                json!({"x0":"0xab","x1":"0","x3":"0x2000"}),
                vec![
                    instruction(0, 0x39000060, &[]),
                    instruction(1, 0xd50b7423, &[("x1", 0, 1)]),
                ],
            ),
            memory(2, address, 1),
        );
        assert_eq!(artifact.summary()["unknownInstructions"], 1);
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            "closed",
            "{}",
            artifact.summary()
        );
        assert_eq!(artifact.summary()["formula"]["value"], "0x00");
        assert_eq!(artifact.summary()["targetDependsOnUnknown"], false);
        assert_eq!(artifact.check().unwrap()["observationStatus"], "matched");
    }
}

#[test]
fn fallback_dc_zva_uses_live_size_and_validates_sparse_write_evidence() {
    for bs in [2, 4, 7] {
        let size = 4u64 << bs;
        for evidence in ["omitted", "partial", "complete"] {
            let mut zero = instruction(4, 0xd50b7423, &[("x1", 0, 1)]);
            zero["memoryEvents"] = match evidence {
                "partial" => json!([event("Write", 0x2000, size, "00")]),
                "complete" => json!([event("Write", 0x2000, size, &"00".repeat(size as usize))]),
                _ => json!([]),
            };
            for (start, width, expected) in
                [(0x1fff, 3, "0x0000ab"), (0x2000 + size - 1, 2, "0xab00")]
            {
                let artifact = explain(
                    trace(
                        json!({"x0":"0xab","x1":"0","x3":"0x2001","x19":"0x1fff",
                        "x20":format!("0x{:x}",0x2000+size),"x21":format!("0x{:x}",0x2000+size-1),
                        "dczid_el0":format!("0x{bs:x}")}),
                        vec![
                            instruction(0, 0x39000260, &[]),
                            instruction(1, 0x39000280, &[]),
                            instruction(2, 0x390002a0, &[]),
                            instruction(3, 0x39000060, &[]),
                            zero.clone(),
                        ],
                    ),
                    memory(5, start, width),
                );
                assert_eq!(artifact.summary()["unknownInstructions"], 1);
                assert_eq!(
                    artifact.summary()["formula"]["closure"],
                    "closed",
                    "{}",
                    artifact.summary()
                );
                assert_eq!(artifact.summary()["formula"]["value"], expected);
                assert!(
                    artifact.summary()["formula"]["addressGuards"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|guard| guard["executionId"] == "5" && guard["direction"] == "Write")
                );
                assert_eq!(artifact.check().unwrap()["observationStatus"], "matched");
            }
        }
    }
}

#[test]
fn contradictory_dc_write_evidence_keeps_unobserved_block_bytes_unknown() {
    let mut zero = instruction(0, 0xd50b7423, &[("x1", 0, 1)]);
    zero["memoryEvents"] = json!([event("Write", 0x2000, 64, "ab")]);
    let artifact = explain(
        trace(json!({"x1":"0","x3":"0x2000"}), vec![zero]),
        memory(1, 0x2001, 1),
    );
    assert_eq!(artifact.summary()["unknownInstructions"], 1);
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
    assert!(artifact.summary()["formula"]["value"].is_null());
}

#[test]
fn dc_zva_with_uncertain_address_or_controls_leaves_unknown_memory() {
    for entry in [
        json!({}),
        json!({"x3":"0x2000","dczid_el0":"0x1"}),
        json!({"x3":"0x2000","dczid_el0":"0xa"}),
        json!({"x3":"0x2000","dczid_el0":"0x14"}),
    ] {
        let artifact = explain(
            trace(entry, vec![instruction(0, 0xd50b7423, &[])]),
            memory(1, 0x2000, 1),
        );
        assert_eq!(artifact.summary()["unknownInstructions"], 1);
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            "unresolved",
            "{}",
            artifact.summary()
        );
        assert!(artifact.summary()["formula"]["value"].is_null());
    }
    let artifact = explain(
        trace(
            json!({"x0":"0x2000","x3":"0x2000"}),
            vec![
                instruction(0, 0xd5087800, &[]),
                instruction(1, 0xd5387404, &[]), // PAR_EL1 is unknown after AT.
                instruction(2, 0xd5182044, &[]), // MSR TCR_EL1, X4
                instruction(3, 0xd50b7423, &[]),
            ],
        ),
        memory(4, 0x2000, 1),
    );
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
}

#[test]
fn unsupported_at_invalidates_implicit_par_output() {
    for read_back in [false, true] {
        let mut rows = vec![instruction(0, 0xd5087800, &[])]; // AT S1E1R, X0
        if read_back {
            rows.push(instruction(1, 0xd5387401, &[])); // MRS X1, PAR_EL1
        }
        let artifact = explain(
            trace(json!({"x0":"0x2000"}), rows),
            register(
                if read_back { 2 } else { 1 },
                if read_back { "x1" } else { "par_el1" },
            ),
        );
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            "unresolved",
            "{}",
            artifact.summary()
        );
        assert!(artifact.summary()["formula"]["value"].is_null());
    }
}

#[test]
fn opaque_system_operations_invalidate_named_and_previously_read_raw_defaults() {
    for name in ["dczid_el0", "s3_7_c15_c15_7"] {
        let artifact = explain(
            trace(
                json!({"x0":"0"}),
                vec![
                    instruction(0, 0xd53fffe4, &[]), // MRS X4, S3_7_C15_C15_7
                    instruction(1, 0xd50fffe0, &[]), // Opaque SYS operation.
                ],
            ),
            register(2, name),
        );
        assert_eq!(artifact.summary()["unknownInstructions"], 1);
        assert_eq!(
            artifact.summary()["formula"]["closure"],
            "unresolved",
            "{}",
            artifact.summary()
        );
        assert!(artifact.summary()["formula"]["value"].is_null());
    }
    let artifact = explain(
        trace(
            json!({"x0":"0","x3":"0x2000"}),
            vec![
                instruction(0, 0xd50fffe0, &[]),
                instruction(1, 0xd50b7423, &[]),
            ],
        ),
        memory(2, 0x2000, 1),
    );
    assert_eq!(artifact.summary()["formula"]["closure"], "unresolved");
}

#[test]
fn volatile_system_reads_refresh_named_and_encoded_counter_views() {
    for (encoding, second) in [(0xdf05, 125), (0xdf06, 125), (0xdf18, 95), (0xdf10, 95)] {
        let artifact = explain(
            trace(
                json!({"x0":"0","x1":"0"}),
                vec![
                    instruction(0, 0xd5200000 | (encoding << 5), &[("x0", 0, 100)]),
                    instruction(1, 0xd5200001 | (encoding << 5), &[("x1", 0, second)]),
                ],
            ),
            register(2, "x1"),
        );
        assert_native(&artifact);
        assert_eq!(
            artifact.summary()["formula"]["value"],
            format!("0x{second:016x}")
        );
    }
}

#[test]
fn system_set_clear_aliases_share_state_and_preserve_input_dependencies() {
    for (set, clear) in [(0xdce1, 0xdce2), (0xc4f1, 0xc4f2), (0xdcf3, 0xdce3)] {
        for observed in [false, true] {
            let artifact = explain(
                trace(
                    json!({"x0":"0x80000000","x1":"0"}),
                    vec![
                        instruction(0, 0xd5000000 | (set << 5), &[]),
                        instruction(1, 0xd5000001 | (set << 5), &[]),
                        instruction(
                            2,
                            0xd5200002 | (clear << 5),
                            if observed {
                                &[("x2", 0, 0x80000000)]
                            } else {
                                &[]
                            },
                        ),
                    ],
                ),
                register(3, "x2"),
            );
            assert_native(&artifact);
            assert_eq!(artifact.summary()["formula"]["value"], "0x0000000080000000");
            assert!(
                artifact
                    .nodes()
                    .iter()
                    .any(|node| node["sourceId"] == "entry:x0")
            );
            assert!(!artifact.nodes().iter().any(|node| {
                node["sourceId"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("system:"))
            }));
        }
    }
}
