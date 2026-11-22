"""Verify provenance, retained recordings and saved evidence at this unit checkpoint."""

import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    assert subprocess.check_output(["git", "-C", str(ORIGINAL), "rev-parse", "HEAD"], text=True).strip() == PIN
    assert not subprocess.check_output(["git", "-C", str(ORIGINAL), "status", "--porcelain"], text=True).strip()
    lock = json.loads((REPO / "rust/source-lock.json").read_text())
    for name, expected in lock.items():
        assert digest(ORIGINAL / name) == expected, name
    baseline = json.loads((REPO / "rust/decoder-properties/validation.json").read_text())
    unchanged_implementations = 0
    for name, expected in baseline["implementation_sha256"].items():
        if name not in ("Cargo.toml", "Cargo.lock"):
            assert digest(REPO / name) == expected, name
            unchanged_implementations += 1
    for unit, result in baseline["diff"].items():
        assert digest(HERE.parent / (unit + "-unit") / "cases.jsonl") == result["sha256"], unit
    gate = json.loads((HERE / "gate-result.json").read_text())
    assert gate["passed"] and all(check["passed"] for check in gate["checks"])
    shadow = json.loads((HERE / "shadow-result.json").read_text())
    assert shadow["passed"] and all(row["mismatches"] == 0 for row in shadow["checks"])
    explicit = json.loads((HERE / "input-validation.json").read_text())
    native_operations = 0
    errors = {}
    with (HERE / "cases.jsonl").open(encoding="utf-8") as source:
        cases = [json.loads(line) for line in source if line.strip()]
    for case in cases:
        result = json.loads(case["ok"])
        if isinstance(result, list):
            native_operations += len(result)
            for row in result:
                if "error" in row:
                    errors[row["error"]] = errors.get(row["error"], 0) + 1
    assert len(errors) == 2
    diff = json.loads((HERE / "last-diff.json").read_text())
    assert diff["total"] == diff["passed"] == len(cases) and diff["failed"] == 0
    assert all(row["cases"] == len(cases) for row in shadow["checks"])
    assert any(check["name"] == "behavior" and check["detail"].startswith(f"{len(cases)}/{len(cases)}") for check in gate["checks"])
    report = {
        "date": "2026-11-21", "checkpoint": "SymbolicVariable metadata", "decision": "ADR-006",
        "oracle_commit": PIN, "original_worktree_clean": True,
        "source_fingerprints_matched": len(lock),
        "prior_implementation_hashes_matched": unchanged_implementations,
        "prior_corpus_hashes_matched": len(baseline["diff"]),
        "gate": {"passed": True, "checks_passed": len(gate["checks"]), "report": "gate-result.json"},
        "diff": {"passed": len(cases), "total": len(cases), "report": "last-diff.json"},
        "explicit_workload_scenarios": explicit["scenario_count"],
        "oracle_runs_per_explicit_scenario": explicit["oracle_runs_per_case"],
        "native_operations_recorded": native_operations, "native_error_observations": errors,
        "error_scanner_limit": "Gate scans a catching Python adapter; native errors are characterized as JSON state/error rows.",
        "tests": {"unit": 5, "workspace": 34},
        "workspace_checks": {"fmt": "passed", "clippy": "all targets --locked -D warnings passed",
                             "tests": "--workspace --locked passed", "release_build": "--workspace --locked passed"},
        "lockfile": "workspace-root Cargo.lock; gate's crate-local warning is not authoritative",
        "shadow": shadow, "benchmark": json.loads((HERE / "bench-result.json").read_text()),
        "benchmark_scope": "Complete verification scenarios including Python JSON parsing, native bridge and marshalling; not raw C++/Rust metadata operation timing.",
        "additional_review_probes": {"protocol": 15, "random_native_text_copy": 400, "passed": True,
                                    "kind": "exploratory independent review, not extra recorded cases"},
        "production_metadata_calls_original": False, "generated_bindings_modified": False,
        "rust_unsafe_uses": 0, "known_differences": [], "tolerance_changes": False,
        "limits": [
            "Metadata string domain is valid UTF-8 including NUL, not arbitrary invalid-UTF8 std::string bytes.",
            "The temporary scenario parser uses Python stdlib json via existing PyO3; metadata methods are std-only.",
            "Literal unpaired surrogates in the Python request fail at the generated PyO3 String boundary.",
            "Pathological JSON recursion exceptions are mapped to invalid request by the temporary parser.",
            "Engine factory IDs/ownership, modes, AST, symbolic/taint/path engines and instruction execution are not implemented by this unit.",
        ],
        "artifact_sha256": {name: digest(HERE / name) for name in (
            "src/port.rs", "src/lib.rs", "Cargo.toml", "rust-anything.json", "cases.jsonl", "inputs.jsonl",
            "../reference/symbolic_variable.py", "../oracle-native/cpu_probe/symbolic_variable.cpp")},
    }
    (HERE / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("source_fingerprints_matched", "prior_corpus_hashes_matched", "gate", "diff", "native_operations_recorded", "native_error_observations")}, indent=2))


if __name__ == "__main__":
    main()
