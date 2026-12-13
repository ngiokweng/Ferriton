#![cfg(any(feature = "z3", feature = "bitwuzla"))]
use ferriton_analysis::{
    FormulaControl,
    graph::{DependencyOutput, GraphIndex},
};
use serde_json::{Value, json};
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

#[test]
fn byte_checks_change_only_one_parameter_and_retain_each_guard_prefix() {
    let graph = [
        json!({"id":"x","kind":"entryMemory","sourceId":"memory:0x1000","address":"0x1000",
                "inputs":[],"policy":"parameter","bitWidth":8,"value":"0x07"}),
        json!({"id":"y","kind":"entryMemory","sourceId":"memory:0x1001","address":"0x1001",
                "inputs":[],"policy":"parameter","bitWidth":8,"value":"0x00"}),
        json!({"id":"zero","kind":"operation","op":"BVXOR","inputs":["x","x"],"bitWidth":8}),
        json!({"id":"masked","kind":"operation","op":"BVAND","inputs":["x","y"],"bitWidth":8}),
        json!({"id":"seven","kind":"constant","inputs":[],"bitWidth":8,"value":"7"}),
        json!({"id":"eq","kind":"operation","op":"EQUAL","inputs":["x","seven"],
                "bitWidth":1,"conditionKind":"branch"}),
    ];
    let index = GraphIndex::new(&graph).unwrap();
    let formula = json!({"formulaStatus":"complete","closure":"closed","observationStatus":"matched",
            "bytes":[{"root":"zero","value":"0x00"},{"root":"x","value":"0x07"},{"root":"masked","value":"0x00"}]});
    let settings = json!({"solving":{"parentRunId":"previous"}});
    let stop = AtomicBool::new(false);
    let control = FormulaControl::new(&stop, Instant::now() + Duration::from_secs(30));
    let check = |output: DependencyOutput<'_>, byte| {
        index.check_dependency(output, Some(byte), "memory:0x1000", 2000, control)
    };
    let unguarded = DependencyOutput {
        formula: &formula,
        settings: &settings,
        conditions: &[],
        address_guards: &[],
        opaque_calls: &Value::Null,
    };
    for byte in [0, 2] {
        let report = check(unguarded, byte).unwrap();
        assert_eq!(report["outcome"], "unchanged", "{report}");
        assert!(report["sourceAfter"].is_null());
    }
    let report = check(unguarded, 1).unwrap();
    assert_eq!(report["outcome"], "canChange");
    assert_eq!(report["sourceBefore"], "0x07");
    assert_eq!(report["outputBefore"], "0x07");
    assert!(report["sourceAfter"].is_string());
    assert_eq!(report["outputAfter"], report["sourceAfter"]);
    let guard = [json!({"root":"eq","kind":"branch","observed":true})];
    for field in ["conditionCount", "addressGuardCount"] {
        let mut formula = formula.clone();
        formula[field] = json!(1);
        let mut guarded = DependencyOutput {
            formula: &formula,
            ..unguarded
        };
        assert!(check(guarded, 1).unwrap_err().contains("incomplete guards"));
        if field == "conditionCount" {
            guarded.conditions = &guard;
        } else {
            guarded.address_guards = &guard;
        }
        assert_eq!(check(guarded, 1).unwrap()["outcome"], "unchanged");
    }
}
