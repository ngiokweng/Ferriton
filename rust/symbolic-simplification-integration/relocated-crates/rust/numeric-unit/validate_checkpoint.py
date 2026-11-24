"""Audit numeric proof, source provenance and unchanged prior implementations."""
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


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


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
    sources = read(REPO / "rust/source-lock.json")
    for name, expected in sources.items():
        assert digest(ORIGINAL / name) == expected, name
    oracle = read(REPO / "rust/semantics-planning/numeric-oracle.json")
    assert digest(REPO / "rust/oracle-native/triton.pyd") == oracle["module_sha256"]
    for name, expected in oracle["sources"].items():
        assert sources[name] == expected, name
    baseline = read(REPO / "rust/semantics-planning/numeric-baseline.json")["sha256"]
    unchanged = {name: expected for name, expected in baseline.items()
                 if name not in ("Cargo.toml", "Cargo.lock", "rust/source-lock.json")}
    for name, expected in unchanged.items():
        assert digest(REPO / name) == expected, name
    gate, diff = read(HERE / "gate-result.json"), read(HERE / "diff-result.json")
    shadow, explicit = read(HERE / "shadow-result.json"), read(HERE / "input-validation.json")
    captured = read(HERE / "original-test-capture.json")
    assert captured["tests_run"] == 18 and captured["captured_calls"] == 1736
    assert captured["native_results_checked_against_adapter"]
    assert gate["passed"] and len(gate["checks"]) == 12 and all(row["passed"] for row in gate["checks"])
    cases = [json.loads(line) for line in (HERE / "cases.jsonl").read_text(encoding="utf-8").splitlines() if line]
    assert diff["passed"] == diff["total"] == len(cases) and diff["failed"] == 0
    assert shadow["passed"] and len(shadow["checks"]) == 4
    assert all(row["cases"] == len(cases) and row["mismatches"] == 0 for row in shadow["checks"])
    widths, errors, operations, invalid = set(), {}, 0, 0
    for case in cases:
        result = json.loads(case["ok"])
        if result == "invalid request":
            invalid += 1
            continue
        for row in result:
            operations += 1
            if "error" in row:
                errors[row["error"]] = errors.get(row["error"], 0) + 1
            else:
                widths.add(row["width"])
    assert widths == set(range(1, 513))
    assert errors == explicit["errors"] and operations == explicit["native_operations"]
    assert len(explicit["operations"]) == 20 and len(errors) == 18
    checks = read(HERE / "workspace-checks.json")
    assert len(checks) == 4 and all(row["passed"] for row in checks)
    tests = next(row["passed_tests"] for row in checks if row["name"] == "test")
    report = {
        "date": "2026-11-21", "checkpoint": "numeric value contract", "decision": "ADR-008",
        "oracle_commit": PIN, "original_worktree_clean": True,
        "source_fingerprints_matched": len(sources), "oracle_binary_sha256": oracle["module_sha256"],
        "retained_prior_sha256": unchanged,
        "prior_corpus_hashes_matched": sum(name.endswith("cases.jsonl") for name in unchanged),
        "gate": {"passed": True, "checks_passed": 12, "report": "gate-result.json"},
        "diff": {"passed": len(cases), "total": len(cases), "report": "diff-result.json"},
        "explicit_workloads": explicit["scenario_count"], "oracle_runs_per_explicit_case": 2,
        "original_test_capture": captured,
        "native_operations_recorded": operations, "distinct_widths": len(widths),
        "native_error_observations": sum(errors.values()), "distinct_native_errors": len(errors),
        "invalid_transport_cases": invalid, "unit_tests": 5, "workspace_tests": tests,
        "workspace_checks": checks, "shadow": shadow, "benchmark": read(HERE / "bench-result.json"),
        "benchmark_scope": "JSON/Python/native AST constant-evaluation scenarios; not raw C++ integer arithmetic.",
        "numeric_methods_call_python_or_original": False, "generated_bindings_modified": False,
        "size_accounting": "Native ast.cpp is the source of the selected numeric evaluations; this does not claim its other behavior is ported.",
        "known_differences": [], "float_tolerance_changes": False,
        "limits": [
            "Numeric corpus observes independent operations on constants, not all expression compositions or AST graph behavior.",
            "Native OR accepts mismatched widths and retains high bits; do not assume value is always masked to declared width.",
            "Fixed-512-bit signed modulo intermediate overflow is intentionally preserved.",
            "Oracle uses non-Boost wide integers; other backends and release targets require their own validation.",
            "PyO3 and Python JSON are temporary verification transport; numeric methods use Rust arithmetic only.",
            "Literal Python request strings with unpaired surrogates fail at generated PyO3 String conversion.",
        ],
        "artifact_sha256": {name: digest(HERE / name) for name in (
            "src/port.rs", "src/lib.rs", "Cargo.toml", "rust-anything.json", "cases.jsonl", "inputs.jsonl",
            "../reference/numeric.py", "original-test-inputs.jsonl")},
    }
    (HERE / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("gate", "diff", "native_operations_recorded",
        "distinct_widths", "workspace_tests", "source_fingerprints_matched", "prior_corpus_hashes_matched")}, indent=2))


if __name__ == "__main__":
    main()
