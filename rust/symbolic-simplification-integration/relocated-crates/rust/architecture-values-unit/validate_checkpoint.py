"""Audit architecture value proof, native errors and unchanged prior implementations."""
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
    oracle = read(REPO / "rust/semantics-planning/architecture-values-oracle.json")
    for name, expected in oracle["files"].items():
        assert digest(REPO / name) == expected, name
    baseline = read(REPO / "rust/semantics-planning/architecture-values-baseline.json")["sha256"]
    retained = {name: expected for name, expected in baseline.items() if name not in ("Cargo.toml", "Cargo.lock", "rust/source-lock.json")}
    for name, expected in retained.items():
        assert digest(REPO / name) == expected, name
    # Prove every old registry/local package remained byte-identical in Cargo.lock.
    lock = (REPO / "Cargo.lock").read_bytes().decode()
    lock = re.sub(r'\[\[package\]\]\r?\nname = "ferriton-architecture-values"\r?\n.*?(?=\[\[package\]\]|\Z)', '', lock, flags=re.S)
    assert hashlib.sha256(lock.encode()).hexdigest() == baseline["Cargo.lock"]
    gate, diff = read(HERE / "gate-result.json"), read(HERE / "diff-result.json")
    assert gate["passed"] and len(gate["checks"]) == 12 and all(row["passed"] for row in gate["checks"])
    # JSONL is delimited by LF; generated Unicode traps include U+0085/U+2028,
    # which str.splitlines() would incorrectly treat as record boundaries.
    cases = [json.loads(line) for line in (HERE / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    assert diff["passed"] == diff["total"] == len(cases) == 2049 and diff["failed"] == 0
    shadow = read(HERE / "shadow-result.json")
    assert shadow["passed"] and len(shadow["checks"]) == 4
    assert {row["mode"] for row in shadow["checks"]} == {"old", "shadow", "new", "kill-switch"}
    assert all(row["cases"] == len(cases) and row["mismatches"] == 0 for row in shadow["checks"])
    explicit = read(HERE / "input-validation.json")
    captured = read(HERE / "original-test-capture.json")
    assert captured["tests_run"] == 30 and captured["captured_calls"] == 39
    assert captured["native_immediate_results_checked_against_adapter"]
    errors, operations, invalid = {}, 0, 0
    widths, cpu_ids = set(), {32: set(), 64: set()}
    for case in cases:
        value = json.loads(case["ok"])
        if value == "invalid request":
            invalid += 1
            continue
        request = json.loads(case["args"][0])
        for op, row in zip(request["ops"], value, strict=True):
            operations += 1
            if "error" in row:
                errors[row["error"]] = errors.get(row["error"], 0) + 1
            elif request["kind"] == "range":
                widths.add(row["state"]["bits"])
            if op["op"] == "cpu" and "error" not in row:
                cpu_ids[op["arch"]].add(op["id"])
    assert set(range(1, 513)) <= widths
    assert errors == explicit["errors"] and operations == explicit["native_operations"]
    expected_errors = set()
    for name in ("arch/bitsVector.cpp", "arch/immediate.cpp", "arch/arm/armOperandProperties.cpp"):
        text = (ORIGINAL / "src/libtriton" / name).read_text()
        expected_errors.update(re.findall(r'throw triton::exceptions::\w+\("([^"\n]+)"\)', text))
    expected_errors.update(f"{cpu}Cpu::getRegister(): Invalid register for this architecture." for cpu in ("AArch64", "Arm32"))
    assert set(errors) == expected_errors and len(errors) == 14, (set(errors), expected_errors)
    assert len(cpu_ids[64]) == 998 and len(cpu_ids[32]) == 22
    checks = read(HERE / "workspace-checks.json")
    assert len(checks) == 4 and all(row["passed"] for row in checks)
    tests = next(row["passed_tests"] for row in checks if row["name"] == "test")
    assert tests == 53, tests
    report = {
        "date": "2026-11-21", "checkpoint": "shared architecture value types", "decision": "ADR-010",
        "oracle_commit": PIN, "original_worktree_clean": True,
        "source_fingerprints_matched": len(sources), "oracle": oracle,
        "retained_prior_sha256": retained, "prior_corpora_unchanged": sum(name.endswith("cases.jsonl") for name in retained),
        "prior_lockfile_packages_unchanged": True, "new_registry_dependencies": [],
        "gate": {"passed": True, "checks_passed": 12, "report": "gate-result.json"},
        "diff": {"passed": len(cases), "total": len(cases), "report": "diff-result.json"},
        "explicit_workloads": explicit["scenario_count"], "oracle_runs_per_explicit_case": 2,
        "native_operations_recorded": operations, "native_error_observations": sum(errors.values()),
        "distinct_native_errors": len(errors), "range_widths": 512,
        "native_cpu_specifications": {"aarch64": 997, "arm32": 21, "invalid_id_in_each": True},
        "original_test_capture": captured, "invalid_transport_cases": invalid,
        "unit_tests": 5, "workspace_tests": tests, "workspace_checks": checks,
        "shadow": shadow, "benchmark": read(HERE / "bench-result.json"),
        "benchmark_scope": "JSON/Python/native value characterization scenarios; not raw C++ value operations.",
        "native_value_methods_call_python_or_original": False, "generated_bindings_modified": False,
        "known_differences": [], "float_tolerance_changes": False,
        "limits": [
            "Metadata methods are native Rust; this unit's temporary parser and verification package still depend on PyO3.",
            "Existing CPU Register wrappers remain separate; typed decoder/facade adoption is later integration.",
            "RegisterSource represents CpuInterface metadata lookup; the verification resolver uses both verified CPU targets.",
            "Register IDs in the adapter are INVALID or declared ARM IDs, never arbitrary invalid enum casts.",
            "Register names cover valid UTF-8 including embedded NUL; arbitrary native invalid UTF-8 bytes are outside transport.",
            "Literal Python request strings containing unpaired surrogates fail generated String conversion; escaped ignored surrogates work.",
            "Floating bit patterns match the current Windows native build exactly; other release targets require validation.",
            "Original half conversion truncation and native hash ordering are intentionally preserved.",
            "Finite cases do not prove all inputs; AST-bearing architecture data/callbacks/execution remain open.",
        ],
        "artifact_sha256": {name: digest(HERE / name) for name in (
            "src/port.rs", "src/lib.rs", "Cargo.toml", "rust-anything.json", "cases.jsonl", "inputs.jsonl",
            "../reference/architecture_values.py", "original-test-inputs.jsonl", "../oracle-native/cpu_probe/architecture_values.cpp")},
    }
    (HERE / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in ("gate", "diff", "native_operations_recorded", "distinct_native_errors", "workspace_tests", "source_fingerprints_matched", "prior_corpora_unchanged")}, indent=2))


if __name__ == "__main__":
    main()
