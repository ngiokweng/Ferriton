"""Run locked workspace checks and verify native provenance and checkpoint evidence."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def workspace_checks():
    results = []
    for name, arguments in (
        ("fmt", ["fmt", "--all", "--", "--check"]),
        ("clippy", ["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"]),
        ("test", ["test", "--workspace", "--locked"]),
        ("release-build", ["build", "--release", "--workspace", "--locked"]),
    ):
        command = ["cargo", *arguments]
        run = subprocess.run(command, cwd=REPO, capture_output=True, text=True, encoding="utf-8", errors="replace")
        output = run.stdout + run.stderr
        log = HERE / f"workspace-{name}.log"
        log.write_text(output, encoding="utf-8")
        assert run.returncode == 0, (command, output)
        result = {"name": name, "command": command, "passed": True, "log": log.name}
        if name == "test":
            result["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed;", output)))
        results.append(result)
        print(f"workspace {name}: passed", flush=True)
    (HERE / "workspace-checks.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-workspace", action="store_true")
    args = parser.parse_args()
    if args.run_workspace:
        workspace_checks()
    assert subprocess.check_output(["git", "-C", str(ORIGINAL), "rev-parse", "HEAD"], text=True).strip() == PIN
    assert not subprocess.check_output(["git", "-C", str(ORIGINAL), "status", "--porcelain"], text=True).strip()
    lock = read(REPO / "rust/source-lock.json")
    for name, expected in lock.items():
        assert digest(ORIGINAL / name) == expected, name
    baseline = read(REPO / "rust/semantics-planning/modes-baseline.json")["sha256"]
    unchanged = {}
    for name, expected in baseline.items():
        if name not in ("Cargo.toml", "Cargo.lock", "rust/source-lock.json"):
            assert digest(REPO / name) == expected, name
            unchanged[name] = expected
    gate, diff = read(HERE / "gate-result.json"), read(HERE / "diff-result.json")
    shadow, explicit = read(HERE / "shadow-result.json"), read(HERE / "input-validation.json")
    assert gate["passed"] and len(gate["checks"]) == 12 and all(check["passed"] for check in gate["checks"])
    cases = [json.loads(line) for line in (HERE / "cases.jsonl").read_text(encoding="utf-8").splitlines() if line]
    assert diff["passed"] == diff["total"] == len(cases) and diff["failed"] == 0
    assert shadow["passed"] and len(shadow["checks"]) == 4
    assert all(row["cases"] == len(cases) and row["mismatches"] == 0 for row in shadow["checks"])
    states, operations, queries, malformed = set(), 0, 0, 0
    for case in cases:
        result = json.loads(case["ok"])
        if result == "invalid request":
            malformed += 1
            continue
        assert isinstance(result, list)
        operations += len(result)
        for row in result:
            assert "error" not in row
            states.add(tuple(row["state"]))
            queries += "enabled" in row
    assert len(states) == 4096 and explicit["distinct_flag_subsets"] == 4096
    checks = read(HERE / "workspace-checks.json")
    assert len(checks) == 4 and all(row["passed"] for row in checks)
    tests = next(row["passed_tests"] for row in checks if row["name"] == "test")
    report = {
        "date": "2026-11-21", "checkpoint": "Modes", "decision": "ADR-007",
        "oracle_commit": PIN, "original_worktree_clean": True,
        "source_fingerprints_matched": len(lock),
        "retained_prior_sha256": unchanged,
        "prior_corpus_hashes_matched": sum(name.endswith("cases.jsonl") for name in unchanged),
        "gate": {"passed": True, "checks_passed": 12, "report": "gate-result.json"},
        "diff": {"passed": len(cases), "total": len(cases), "report": "diff-result.json"},
        "explicit_workloads": explicit["scenario_count"], "oracle_runs_per_explicit_case": 2,
        "native_operations_recorded": operations, "query_observations": queries,
        "distinct_flag_subsets": len(states), "invalid_transport_cases": malformed,
        "native_error_sites": 0, "unit_tests": 4, "workspace_tests": tests,
        "workspace_checks": checks, "shadow": shadow, "benchmark": read(HERE / "bench-result.json"),
        "benchmark_scope": "Complete JSON/Python/native verification scenarios, not raw C++ versus Rust mode-operation timing.",
        "mode_methods_call_python_or_original": False, "generated_bindings_modified": False,
        "size_accounting": "Native modes.cpp plus modesEnums.hpp implementing the Rust Modes and Mode types.",
        "known_differences": [], "float_tolerance_changes": False,
        "limits": [
            "Typed mode input contains only the 12 declared IDs; no arbitrary native enum casts or set iteration API.",
            "PyO3/stdlib JSON are temporary verification transport; mode methods use Rust std only.",
            "Literal Python request strings containing unpaired surrogates fail at generated PyO3 String conversion.",
            "Mode-dependent AST/engine/execution effects are outside this flag-storage unit.",
            "Finite native recordings and exhaustive flag subsets do not prove all instruction execution behavior.",
        ],
        "artifact_sha256": {name: digest(HERE / name) for name in (
            "src/port.rs", "src/lib.rs", "Cargo.toml", "rust-anything.json", "cases.jsonl", "inputs.jsonl",
            "../reference/modes.py", "../oracle-native/cpu_probe/modes.cpp")},
    }
    (HERE / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("gate", "diff", "native_operations_recorded",
        "distinct_flag_subsets", "workspace_tests", "source_fingerprints_matched", "prior_corpus_hashes_matched")}, indent=2))


if __name__ == "__main__":
    main()
