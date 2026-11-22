"""Verify ADR-022 without rewriting prior characterization or checkpoint reports.

Default: audit native observations/preservation, saved Rust reports, and the
empty-directory release consumer. --run-checks also refreshes Rust reports.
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
PLANNING = REPO / "rust/ast-predicate-planning"
ORIGINAL = REPO.parent / "Triton"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
UNITS = {"ast-predicate": 1554, "ast-foundation": 879, "ast-bitvector": 3227,
         "ast-transform": 2081, "numeric": 3409}
MANIFEST = HERE / "consumer/Cargo.toml"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")


def run(name, args, *, cwd=REPO, json_output=False):
    result = subprocess.run(list(map(str, args)), cwd=cwd, capture_output=True,
                            text=True, encoding="utf-8", timeout=600)
    (HERE / (name+".log")).write_text(result.stdout+result.stderr, encoding="utf-8")
    assert result.returncode == 0, (name, result.stdout[-8000:], result.stderr[-4000:])
    if json_output:
        save(name+".json", json.loads(result.stdout))
    return result.stdout


def native():
    pin = "0ff0315021c416995e169334b25eb84f818caaeb"
    assert run("original-pin", ["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).strip() == pin
    assert not run("original-status", ["git", "-C", ORIGINAL, "status", "--porcelain"]).strip()
    sources = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, expected in sources.items():
        assert digest(ORIGINAL / name) == expected, name
    inventory = json.loads((PLANNING / "source-inventory.json").read_text(encoding="utf-8"))["sha256"]
    for name, expected in inventory.items():
        assert digest(ORIGINAL / "src/libtriton" / name) == expected, name
    evidence = json.loads((PLANNING / "validation.json").read_text(encoding="utf-8"))
    unchanged = 0
    for name, expected in evidence["artifacts_sha256"].items():
        path = HERE / "before" / name if name in ("rust/MAP.md", "rust/DECISIONS.md", "rust/HANDOFF.md", "rust/PORT_MAP.md") else REPO / name
        assert digest(path) == expected, ("planning evidence changed", name)
        unchanged += path == REPO / name

    sys.path.insert(0, str(PLANNING))
    spec = importlib.util.spec_from_file_location("_predicate_planning_verifier", PLANNING / "verify.py")
    planning = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(planning)
    assert (PLANNING / "native-build/predicate.cpp").read_text(encoding="utf-8") == planning.generated_source()
    report = planning.collect()["report"]
    assert report == json.loads((PLANNING / "original-tests.json").read_text(encoding="utf-8"))
    errors, operations, count = Counter(), 0, 0
    # Revisit complete allocation histories, preserving the planning checkpoint's
    # ten exact native runs and exclusions for pointer-ordered failing siblings.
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
        print(f"native sequential replay {replay+1}/5: {count} scenarios twice exact", flush=True)
    selected = planning.error_inventory(errors)
    assert count == 1341 and operations == 174142 and len(errors) == 37
    for line in (HERE / "supplement-observations.jsonl").read_text(encoding="utf-8").splitlines():
        case = json.loads(line)
        request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
        for _ in range(2):
            assert json.loads(planning.scenario(request)) == case["result"], case["name"]
    return {"scenarios": count, "native_runs_each": 10, "operations_per_run": operations,
            "distinct_errors": len(errors), "reachable_selected_errors": sum(row["disposition"] == "observed" for row in selected),
            "original_test_methods": report["captured_test_methods"],
            "independent_native_query_checks": report["independent_native_query_checks"],
            "retained_native_cases": planning.retained(), "supplemental_scenarios_twice": 2,
            "source_hashes": len(sources), "native_inventory_hashes": len(inventory),
            "planning_artifacts_unchanged": unchanged, "original_clean": True}


def preservation():
    reasons = {
        "Cargo.toml": "Add the generated predicate verification crate to the workspace.",
        "Cargo.lock": "Add the local verification package without changing registry identities.",
        "rust/ast-foundation-unit/src/port.rs": "Extend the one shared graph, production traversal/search and focused Rust tests.",
        "rust/ast-foundation-unit/rust-anything.json": "Retain prior size sources and add collection header and all three native printers.",
        "rust/ast-foundation-unit/.rust-anything/diff-history.jsonl": "Record exact retained cases for the changed shared production source.",
        "rust/ast-bitvector-unit/python/ferriton_ast_bitvector/_native.pyd": "Rebuild verification against the extended shared graph.",
        "rust/ast-transform-unit/python/ferriton_ast_transform/_native.pyd": "Rebuild verification against the extended shared graph.",
        "rust/GLOSSARY.md": "Document the new predicate/logical/ITE APIs and native reference-copy behavior.",
        "rust/DECISIONS.md": "Record accepted implementation and its verified checkpoint.",
        "rust/MAP.md": "Claim then complete this implementation unit with measured evidence.",
        "rust/HANDOFF.md": "Hand off the completed implementation checkpoint and pending scope.",
        "rust/PORT_MAP.md": "Regenerate the measured map for twelve current adapters.",
    }
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))["sha256"]
    changed = {name: {"before": expected, "after": digest(REPO / name), "reason": reasons.get(name)}
               for name, expected in baseline.items() if digest(REPO / name) != expected}
    assert all(row["reason"] for row in changed.values()), changed
    old = tomllib.loads((HERE / "before/Cargo.lock").read_text(encoding="utf-8"))
    current = tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf-8"))
    registry = lambda lock: {(p["name"], p["version"], p.get("checksum")) for p in lock["package"] if p.get("source")}
    assert registry(old) == registry(current)
    bindings = json.loads((HERE / "generated-bindings.json").read_text(encoding="utf-8"))["sha256"]
    for name, expected in bindings.items():
        assert digest(REPO / "rust/ast-predicate-unit" / name) == expected, name
    initial = (HERE / "initial-cases.jsonl").read_bytes()
    current = (REPO / "rust/ast-predicate-unit/cases.jsonl").read_bytes()
    assert current.startswith(initial)
    return {"total": len(baseline), "unchanged": len(baseline)-len(changed), "intentional_changes": changed,
            "registry_dependencies_unchanged": True, "generated_bindings_unchanged": len(bindings),
            "initial_1552_cases_preserved_exactly": True}


def checks(resume=False):
    for unit in (() if resume else UNITS):
        print("checking " + unit, flush=True)
        run("gate-"+unit, [TOOL, "gate", REPO / f"rust/{unit}-unit", "--json"], json_output=True)
        run("diff-"+unit, [TOOL, "diff", REPO / f"rust/{unit}-unit", "--json"], json_output=True)
    if not resume:
        run("bench", [TOOL, "bench", REPO / "rust/ast-predicate-unit", "--json"], json_output=True)
    run("shadow-generation", [TOOL, "shadow", REPO / "rust/ast-predicate-unit"])
    run("shadow", [sys.executable, REPO / "rust/ast-predicate-unit/check_shadow.py"])
    for prefix, common in (("workspace", ["--workspace"]), ("consumer", ["--manifest-path", MANIFEST])):
        commands = [
            ("fmt", ["cargo", "fmt", *( ["--all"] if prefix == "workspace" else common), "--", "--check"]),
            ("clippy", ["cargo", "clippy", *common, "--all-targets", "--locked", "--", "-D", "warnings"]),
            ("tests", ["cargo", "test", *common, "--locked"]),
            ("release", ["cargo", "build", *common, "--release", "--locked"]),
        ]
        for name, args in commands:
            print(prefix + " " + name, flush=True)
            run(prefix+"-"+name, args)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-checks", action="store_true")
    parser.add_argument("--resume-after-gates", action="store_true", help="Reuse completed gate/diff/bench reports after an orchestration-only failure.")
    args = parser.parse_args()
    if args.run_checks or args.resume_after_gates:
        checks(resume=args.resume_after_gates)
    native_report = native()
    gates = {}
    for unit, count in UNITS.items():
        gate = json.loads((HERE / f"gate-{unit}.json").read_text(encoding="utf-8"))
        diff = json.loads((HERE / f"diff-{unit}.json").read_text(encoding="utf-8"))
        assert gate["passed"] and len(gate["checks"]) == 12 and all(c["passed"] for c in gate["checks"])
        assert diff["passed"] == diff["total"] == count and diff["failed"] == 0
        gates[unit] = {"checks": 12, "passed": count, "total": count}
    tree = run("consumer-tree", ["cargo", "tree", "--manifest-path", MANIFEST, "--locked", "--edges", "normal", "--charset", "ascii"])
    assert not any(re.search(r"\b"+name+r"\b", tree) for name in ("pyo3", "serde_json", "triton", "python")), tree
    with tempfile.TemporaryDirectory(prefix="ferriton-predicate-") as directory:
        output = run("consumer-empty-directory", [HERE / "consumer/target/release/ferriton-ast-predicate-consumer.exe", "--small-stack"], cwd=directory)
        assert "pure Rust predicate consumer passed" in output
    mapped = json.loads(run("final-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--json"], json_output=True))
    assert len(mapped["ports"]) == 12 and not mapped["not_ported"]
    assert not any(p.get("changed_upstream") for p in mapped["ports"])
    (REPO / "rust/PORT_MAP.md").write_text(run("port-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check"]), encoding="utf-8")
    tests = sum(int(n) for n in re.findall(r"test result: ok\. (\d+) passed;", (HERE / "workspace-tests.log").read_text(encoding="utf-8")))
    result = {"passed": True, "checkpoint": "ADR-022", "native": native_report, "gates_and_diffs": gates,
              "preservation": preservation(), "workspace_tests": tests,
              "consumer": {"standalone_workspace": True, "node_kinds": 46, "python_or_json_dependency": False,
                           "stack_bytes": 262144, "graph_construction_steps": 20000, "release_empty_directory": True},
              "benchmark": json.loads((HERE / "bench.json").read_text(encoding="utf-8")),
              "known_differences": [], "float_tolerance": None, "whole_library_cutover": False,
              "existing_ports": 12, "changed_upstream": 0}
    artifacts = [REPO / n for n in ("Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs", "rust/ast-foundation-unit/rust-anything.json")]
    for folder in (HERE / "consumer", REPO / "rust/ast-predicate-unit"):
        artifacts.extend(p for p in folder.rglob("*") if p.is_file() and not any(t in p.parts for t in ("target", "__pycache__")))
    artifacts.extend(p for p in HERE.glob("*.py"))
    result["artifacts_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in artifacts}
    result["checkpoint_docs_sha256"] = {name: digest(REPO / name) for name in (
        "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md",
        "rust/architecture-plan.md", "rust/ast-predicate-integration/README.md")}
    result["architecture_summary_before_sha256"] = digest(HERE / "before/rust/architecture-plan.md")
    save("validation.json", result)
    print(json.dumps({k: v for k, v in result.items() if k not in ("artifacts_sha256", "preservation")}, indent=2))


if __name__ == "__main__":
    main()
