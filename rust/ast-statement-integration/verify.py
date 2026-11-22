"""Verify ADR-024 while preserving all previous recordings and native evidence.

--run-checks refreshes six gates/diffs, benchmark, shadow and locked Cargo checks.
Default audits saved reports, native histories, preservation and release consumer.
"""
import argparse
from collections import Counter
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PLANNING = REPO / "rust/ast-statement-planning"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
UNITS = {"ast-statement": 994, "ast-predicate": 1554, "ast-transform": 2081,
         "ast-bitvector": 3227, "ast-foundation": 879, "numeric": 3409}
MANIFEST = HERE / "consumer/Cargo.toml"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")


def run(name, args, *, cwd=REPO, json_output=False):
    result = subprocess.run(list(map(str, args)), cwd=cwd, capture_output=True,
                            text=True, encoding="utf-8", timeout=600)
    (HERE / (name+".log")).write_text(result.stdout+result.stderr, encoding="utf-8")
    if json_output:
        save(name+".json", json.loads(result.stdout))
    assert result.returncode == 0, (name, result.stdout[-8000:], result.stderr[-4000:])
    return result.stdout


def checks():
    for unit in UNITS:
        print("gate and diff " + unit, flush=True)
        run("gate-"+unit, [TOOL, "gate", REPO / f"rust/{unit}-unit", "--json"], json_output=True)
        run("diff-"+unit, [TOOL, "diff", REPO / f"rust/{unit}-unit", "--json"], json_output=True)
    print("benchmark and shadow", flush=True)
    run("bench", [TOOL, "bench", REPO / "rust/ast-statement-unit", "--json"], json_output=True)
    run("shadow-generation", [TOOL, "shadow", REPO / "rust/ast-statement-unit"])
    run("shadow", [sys.executable, REPO / "rust/ast-statement-unit/check_shadow.py"])
    for unit in UNITS:
        if unit != "ast-statement":
            print("retained shadow " + unit, flush=True)
            run("shadow-"+unit, [sys.executable, REPO / f"rust/{unit}-unit/check_shadow.py"])
    for prefix, common in (("workspace", ["--workspace"]), ("consumer", ["--manifest-path", MANIFEST])):
        for name, args in [
            ("fmt", ["cargo", "fmt", *(["--all"] if prefix == "workspace" else common), "--", "--check"]),
            ("clippy", ["cargo", "clippy", *common, "--all-targets", "--locked", "--", "-D", "warnings"]),
            ("tests", ["cargo", "test", *common, "--locked"]),
            ("release", ["cargo", "build", *common, "--release", "--locked"]),
        ]:
            print(prefix+" "+name, flush=True)
            run(prefix+"-"+name, args)


def native():
    original = REPO.parent / "Triton"
    pin = "0ff0315021c416995e169334b25eb84f818caaeb"
    assert run("original-pin", ["git", "-C", original, "rev-parse", "HEAD"]).strip() == pin
    assert not run("original-status", ["git", "-C", original, "status", "--porcelain"]).strip()
    locked = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, expected in locked.items():
        assert digest(original / name) == expected, name
    inventory = json.loads((PLANNING / "source-inventory.json").read_text(encoding="utf-8"))["sha256"]
    for name, expected in inventory.items():
        assert digest(original / "src/libtriton" / name) == expected, name
    evidence = json.loads((PLANNING / "validation.json").read_text(encoding="utf-8"))
    for name, expected in evidence["artifacts_sha256"].items():
        path = HERE / "before" / name if name in ("rust/MAP.md", "rust/DECISIONS.md", "rust/HANDOFF.md", "rust/PORT_MAP.md") else REPO / name
        assert digest(path) == expected, ("planning evidence changed", name)
    sys.path.insert(0, str(PLANNING))
    spec = importlib.util.spec_from_file_location("_statement_planning_verifier", PLANNING / "verify.py")
    planning = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(planning)
    assert (PLANNING / "native-build/statement.cpp").read_text(encoding="utf-8") == planning.generated_source()
    report = planning.collect()["report"]
    assert report == json.loads((PLANNING / "original-tests.json").read_text(encoding="utf-8"))
    errors, operations = Counter(), 0
    for replay in range(5):
        count = 0
        with (PLANNING / "observations.jsonl").open(encoding="utf-8") as file:
            for line in file:
                case = json.loads(line)
                request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
                first, second = planning.scenario(request), planning.scenario(request)
                assert first == second, case["name"]
                actual = json.loads(first)
                assert actual == case["result"], case["name"]
                if replay == 0:
                    errors.update(planning.errors_in(actual))
                    operations += len(case["request"]["ops"])
                count += 1
        print(f"native sequential history {replay+1}/5: {count} scenarios twice exact", flush=True)
    selected = planning.inventory(errors)
    assert count == 783 and operations == 39574 and len(errors) == 13
    # This routine saves its report; require identical bytes after reproduction.
    old_boundary = (PLANNING / "string-boundary.json").read_bytes()
    boundary = planning.string_boundary()
    assert (PLANNING / "string-boundary.json").read_bytes() == old_boundary
    return {"scenarios": count, "operations_per_run": operations, "native_runs_each": 10,
            "distinct_errors": len(errors), "selected_error_sites": len(selected),
            "original_methods": report["captured_test_methods"],
            "independent_native_query_checks": report["independent_native_query_checks"],
            "string_boundary": boundary, "retained_native_cases": planning.retained(),
            "source_hashes": len(locked), "native_inventory_hashes": len(inventory), "original_clean": True}


def preservation():
    reasons = {
        "Cargo.toml": "Add statement verification facade to the workspace.",
        "Cargo.lock": "Add one local package; registry identities unchanged.",
        "rust/ast-foundation-unit/src/port.rs": "Extend the single production graph and add seven focused semantic tests.",
        "rust/MAP.md": "Claim and complete the approved implementation unit.",
        "rust/DECISIONS.md": "Record the user's approval and verified ADR-024 checkpoint.",
        "rust/HANDOFF.md": "Hand off completed six-kind implementation.",
        "rust/PORT_MAP.md": "Refresh measured thirteen-adapter map.",
        "rust/GLOSSARY.md": "Document six added kinds and native string semantics.",
        "rust/architecture-plan.md": "Update the current AST capability count and checkpoint link.",
    }
    for unit in UNITS:
        if unit == "ast-statement":
            continue
        reasons[f"rust/{unit}-unit/.rust-anything/diff-history.jsonl"] = "Append retained exact-diff history after shared production changes."
        module = "ferriton_"+unit.replace("-", "_")
        reasons[f"rust/{unit}-unit/python/{module}/_native.pyd"] = "Rebuild the retained verification module against the extended shared graph."
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))["sha256"]
    changed = {}
    with zipfile.ZipFile(HERE / "before.zip") as archive:
        for name, expected in baseline.items():
            current = digest(REPO / name)
            if current != expected:
                assert name in reasons, ("unexpected changed artifact", name)
                assert hashlib.sha256(archive.read(name)).hexdigest() == expected, name
                changed[name] = {"before": expected, "after": current, "reason": reasons[name]}
            # Archives are evidence, not permission to rewrite old recordings.
            if name.endswith(("cases.jsonl", "src/lib.rs", "recorded-from.json")):
                assert current == expected, name
    old = tomllib.loads((HERE / "before/Cargo.lock").read_text(encoding="utf-8"))
    new = tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf-8"))
    registry = lambda data: {(p["name"], p["version"], p.get("checksum")) for p in data["package"] if p.get("source")}
    assert registry(old) == registry(new)
    bindings = json.loads((HERE / "generated-bindings.json").read_text(encoding="utf-8"))["sha256"]
    for name, expected in bindings.items():
        assert digest(REPO / "rust/ast-statement-unit" / name) == expected, name
    assert (HERE / "initial-cases.jsonl").read_bytes() == (REPO / "rust/ast-statement-unit/cases.jsonl").read_bytes()
    return {"total": len(baseline), "unchanged_at_existing_paths": len(baseline)-len(changed),
            "intentional_changes": changed, "baseline_archive_sha256": digest(HERE / "before.zip"),
            "registry_dependencies_unchanged": True, "generated_bindings_unchanged": len(bindings),
            "initial_994_recorded_cases_unchanged": True}


def shadows():
    reports = {}
    for unit, count in UNITS.items():
        name = "shadow.log" if unit == "ast-statement" else f"shadow-{unit}.log"
        output = (HERE / name).read_text(encoding="utf-8")
        if unit == "numeric":
            report = json.loads(output)
            assert report["passed"] and len(report["checks"]) == 4
            for check in report["checks"]:
                assert check["cases"] == count and check["mismatches"] == 0
                assert check["calls"] == (count if check["mode"] == "shadow" else 0)
        else:
            expected = [f"{mode}: {count}/{count}, comparisons={count if mode == 'shadow' else 0}, mismatches=0"
                        for mode in ("old", "shadow", "new", "new (kill switch)")]
            assert output.splitlines() == expected, unit
        reports[unit] = {"modes": 4, "cases_per_mode": count, "shadow_comparisons": count, "mismatches": 0}
    return reports


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-checks", action="store_true")
    args = parser.parse_args()
    if args.run_checks:
        checks()
    gates = {}
    for unit, count in UNITS.items():
        gate = json.loads((HERE / f"gate-{unit}.json").read_text(encoding="utf-8"))
        diff = json.loads((HERE / f"diff-{unit}.json").read_text(encoding="utf-8"))
        assert gate["passed"] and len(gate["checks"]) == 12 and all(c["passed"] for c in gate["checks"])
        assert diff["passed"] == diff["total"] == count and diff["failed"] == 0
        gates[unit] = {"checks": 12, "passed": count, "total": count}
    native_report = native()
    tree = run("consumer-tree", ["cargo", "tree", "--manifest-path", MANIFEST, "--locked", "--edges", "normal", "--charset", "ascii"])
    assert not any(re.search(r"\b"+name+r"\b", tree) for name in ("pyo3", "serde_json", "triton", "python")), tree
    with tempfile.TemporaryDirectory(prefix="ferriton-statement-") as directory:
        output = run("consumer-empty-directory", [HERE / "consumer/target/release/ferriton-ast-statement-consumer.exe", "--small-stack"], cwd=directory)
        assert "pure Rust statement consumer passed" in output
    mapped = json.loads(run("final-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--json"], json_output=True))
    assert len(mapped["ports"]) == 13 and not mapped["not_ported"]
    assert not any(p.get("changed_upstream") for p in mapped["ports"])
    (REPO / "rust/PORT_MAP.md").write_text(run("port-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check"]), encoding="utf-8")
    tests = sum(int(n) for n in re.findall(r"test result: ok\. (\d+) passed;", (HERE / "workspace-tests.log").read_text(encoding="utf-8")))
    result = {"passed": True, "checkpoint": "ADR-024", "native": native_report,
              "gates_and_diffs": gates, "shadows": shadows(),
              "preservation": preservation(), "workspace_tests": tests,
              "consumer": {"standalone_workspace": True, "node_kinds": 52, "python_or_json_dependency": False,
                           "stack_bytes": 262144, "graph_construction_steps": 20000, "release_empty_directory": True},
              "benchmark": json.loads((HERE / "bench.json").read_text(encoding="utf-8")),
              "known_differences": [], "float_tolerance": None, "existing_ports": 13,
              "changed_upstream": 0, "whole_library_cutover": False}
    artifacts = [REPO / n for n in ("Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs", "rust/ast-foundation-unit/rust-anything.json")]
    for folder in (HERE / "consumer", REPO / "rust/ast-statement-unit"):
        artifacts.extend(p for p in folder.rglob("*") if p.is_file() and not any(t in p.parts for t in ("target", "__pycache__")))
    artifacts.extend(HERE.glob("*.py"))
    result["artifacts_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in artifacts}
    result["checkpoint_docs_sha256"] = {name: digest(REPO / name) for name in (
        "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md",
        "rust/architecture-plan.md", "rust/ast-statement-integration/README.md")}
    reports = list(HERE.glob("gate-*.json")) + list(HERE.glob("diff-*.json")) + [HERE / "bench.json"] + list(HERE.glob("shadow*.log"))
    reports += [HERE / (prefix+"-"+check+".log") for prefix in ("workspace", "consumer")
                for check in ("fmt", "clippy", "tests", "release")]
    result["check_reports_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in sorted(reports)}
    save("validation.json", result)
    print(json.dumps({k: v for k, v in result.items() if k not in ("artifacts_sha256", "preservation")}, indent=2))


if __name__ == "__main__":
    main()
