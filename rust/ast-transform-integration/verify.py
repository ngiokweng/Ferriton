"""Revalidate ADR-020, retaining the ADR-019 observations unchanged.

Default: native replay, preservation audit, empty-directory Rust consumer and
measured port map. --run-checks also regenerates all Rust/shadow/timing reports.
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

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PLANNING = REPO / "rust/ast-transform-planning"
ORIGINAL = REPO.parent / "Triton"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
UNITS = {"ast-transform": 2081, "ast-foundation": 879, "ast-bitvector": 3227, "numeric": 3409}
MANIFEST = HERE / "consumer/Cargo.toml"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def run(name, args, *, cwd=REPO, json_output=False):
    result = subprocess.run(list(map(str, args)), cwd=cwd, capture_output=True, text=True, encoding="utf-8", timeout=600)
    (HERE / (name + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    if json_output:
        save(name + ".json", json.loads(result.stdout))
    assert result.returncode == 0, (name, result.stdout[-8000:], result.stderr[-4000:])
    return result.stdout


def native():
    assert run("original-pin", ["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not run("original-status", ["git", "-C", ORIGINAL, "status", "--porcelain"]).strip()
    sources = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, expected in sources.items():
        assert digest(ORIGINAL / name) == expected, name
    inventory = json.loads((PLANNING / "source-inventory.json").read_text(encoding="utf-8"))["sha256"]
    for name, expected in inventory.items():
        assert digest(ORIGINAL / "src/libtriton" / name) == expected, name
    evidence = json.loads((PLANNING / "validation.json").read_text(encoding="utf-8"))["artifacts_sha256"]
    for name, expected in evidence.items():
        assert digest(REPO / name) == expected, ("planning evidence changed", name)

    sys.path.insert(0, str(PLANNING))
    spec = importlib.util.spec_from_file_location("_transform_planning_verifier", PLANNING / "verify.py")
    planning = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(planning)
    assert (PLANNING / "native-build/transform.cpp").read_text(encoding="utf-8") == planning.generated_source()
    report = planning.collect()["report"]
    assert report == json.loads((PLANNING / "original-tests.json").read_text(encoding="utf-8"))
    errors = Counter()
    operations = 0
    observations = [json.loads(line) for line in (PLANNING / "observations.jsonl").read_text(encoding="utf-8").splitlines()]
    for index, case in enumerate(observations):
        request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
        for _ in range(2):
            actual = json.loads(planning.scenario(request))
            assert actual == case["result"], case["name"]
        errors.update(planning.errors_in(actual))
        operations += len(case["request"]["ops"])
        if index % 400 == 0:
            print(f"native replay {index + 1}/{len(observations)} twice exact", flush=True)
    selected = planning.error_inventory(errors)
    assert len(observations) == 1870 and operations == 75817 and len(errors) == 17
    retained = planning.retained()
    return {"scenarios": len(observations), "runs_per_scenario": 2, "operations_per_run": operations,
            "distinct_errors": len(errors), "reachable_selected_errors": sum(row["disposition"] == "observed" for row in selected),
            "original_test_methods": report["captured_test_methods"],
            "independent_native_query_checks": report["independent_native_query_checks"],
            "retained_native_cases": retained, "source_hashes": len(sources), "native_inventory_hashes": len(inventory),
            "planning_artifacts_unchanged": len(evidence), "original_clean": True}


def preservation():
    reasons = {
        "Cargo.toml": "Add the generated transform verification crate to the workspace.",
        "Cargo.lock": "Add that local package; registry package identities are unchanged.",
        "rust/ast-foundation-unit/src/port.rs": "Extend the one shared production graph and focused Rust tests.",
        "rust/ast-foundation-unit/.rust-anything/diff-history.jsonl": "Record exact retained cases for the changed shared source.",
        "rust/ast-bitvector-unit/python/ferriton_ast_bitvector/_native.pyd": "Rebuild the existing verification module against the extended shared source.",
    }
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))["sha256"]
    changed = {name: {"before": expected, "after": digest(REPO / name), "reason": reasons.get(name)}
               for name, expected in baseline.items() if digest(REPO / name) != expected}
    assert all(row["reason"] for row in changed.values()), changed
    old = tomllib.loads((HERE / "before/Cargo.lock").read_text(encoding="utf-8"))
    current = tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf-8"))
    registry = lambda lock: {(p["name"], p["version"], p.get("checksum")) for p in lock["package"] if p.get("source")}
    assert registry(old) == registry(current)
    return {"total": len(baseline), "unchanged": len(baseline) - len(changed), "intentional_changes": changed,
            "registry_dependencies_unchanged": True}


def checks():
    for unit in UNITS:
        run("gate-" + unit, [TOOL, "gate", REPO / f"rust/{unit}-unit", "--json"], json_output=True)
        run("diff-" + unit, [TOOL, "diff", REPO / f"rust/{unit}-unit", "--json"], json_output=True)
    run("bench", [TOOL, "bench", REPO / "rust/ast-transform-unit", "--json"], json_output=True)
    run("shadow", [sys.executable, REPO / "rust/ast-transform-unit/check_shadow.py"])
    commands = [
        ("workspace-fmt", ["cargo", "fmt", "--all", "--", "--check"]),
        ("workspace-clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"]),
        ("workspace-tests", ["cargo", "test", "--workspace", "--locked"]),
        ("workspace-release", ["cargo", "build", "--workspace", "--release", "--locked"]),
        ("consumer-fmt", ["cargo", "fmt", "--manifest-path", MANIFEST, "--", "--check"]),
        ("consumer-clippy", ["cargo", "clippy", "--manifest-path", MANIFEST, "--all-targets", "--locked", "--", "-D", "warnings"]),
        ("consumer-tests", ["cargo", "test", "--manifest-path", MANIFEST, "--locked"]),
        ("consumer-release", ["cargo", "build", "--manifest-path", MANIFEST, "--release", "--locked"]),
    ]
    for name, args in commands:
        run(name, args)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-checks", action="store_true")
    if parser.parse_args().run_checks:
        checks()
    native_report = native()
    gates = {}
    for unit, count in UNITS.items():
        gate = json.loads((HERE / f"gate-{unit}.json").read_text(encoding="utf-8"))
        diff = json.loads((HERE / f"diff-{unit}.json").read_text(encoding="utf-8"))
        assert gate["passed"] and len(gate["checks"]) == 12 and all(c["passed"] for c in gate["checks"])
        assert diff["passed"] == diff["total"] == count and diff["failed"] == 0
        gates[unit] = {"checks": 12, "passed": count, "total": count}
    tree = run("consumer-tree", ["cargo", "tree", "--manifest-path", MANIFEST, "--locked", "--edges", "normal", "--charset", "ascii"])
    assert not any(re.search(r"\b" + name + r"\b", tree) for name in ("pyo3", "serde_json", "triton", "python")), tree
    executable = HERE / "consumer/target/release/ferriton-ast-transform-consumer.exe"
    with tempfile.TemporaryDirectory(prefix="ferriton-transform-") as directory:
        output = run("consumer-empty-directory", [executable, "--small-stack"], cwd=directory)
        assert "pure Rust transform consumer passed" in output
    mapped = json.loads(run("final-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--json"], json_output=True))
    assert len(mapped["ports"]) == 11 and not mapped["not_ported"]
    assert not any(p.get("changed_upstream") for p in mapped["ports"])
    (REPO / "rust/PORT_MAP.md").write_text(run("port-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check"]), encoding="utf-8")
    tests = sum(int(n) for n in re.findall(r"test result: ok\. (\d+) passed;", (HERE / "workspace-tests.log").read_text(encoding="utf-8")))
    result = {"passed": True, "checkpoint": "ADR-020", "native": native_report, "gates_and_diffs": gates,
              "preservation": preservation(), "workspace_tests": tests,
              "consumer": {"standalone_workspace": True, "python_or_json_dependency": False, "stack_bytes": 262144,
                           "graph_construction_steps": 20000, "release_empty_directory": True},
              "benchmark": json.loads((HERE / "bench.json").read_text(encoding="utf-8")),
              "known_differences": [], "float_tolerance": None, "whole_library_cutover": False,
              "existing_ports": 11, "changed_upstream": 0}
    artifacts = [REPO / "Cargo.toml", REPO / "Cargo.lock", REPO / "rust/ast-foundation-unit/src/port.rs"]
    for folder in (HERE / "consumer", REPO / "rust/ast-transform-unit"):
        artifacts.extend(p for p in folder.rglob("*") if p.is_file() and not any(t in p.parts for t in ("target", "__pycache__")))
    result["artifacts_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in artifacts}
    save("validation.json", result)
    print(json.dumps({k: v for k, v in result.items() if k != "artifacts_sha256"}, indent=2))


if __name__ == "__main__":
    main()
