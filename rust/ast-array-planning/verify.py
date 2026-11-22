"""Repeat pinned ARRAY/SELECT/STORE observations without editing Rust ports."""
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_array import _oracle, scenario
from corpus import workloads


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def run(*command):
    result = subprocess.run(command, cwd=REPO, capture_output=True, text=True, encoding="utf-8", timeout=90)
    assert result.returncode == 0, (command, result.stdout, result.stderr)
    return result.stdout.strip()


def collect_errors(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from collect_errors(child)
    elif isinstance(value, list):
        for child in value:
            yield from collect_errors(child)


def main():
    assert run("git", "-C", str(ORIGINAL), "rev-parse", "HEAD") == PIN
    assert not run("git", "-C", str(ORIGINAL), "status", "--porcelain")

    dll = HERE / "native-build/Release/triton.dll"
    bridge = HERE / "native-build/Release/_ast_array_oracle.pyd"
    expected_dll = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
    assert digest(dll) == expected_dll
    assert Path(_oracle.__file__).resolve() == bridge.resolve()
    source_hashes = {}
    for row in _oracle.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        assert digest(ORIGINAL / "src/libtriton" / name) == expected, name
        source_hashes[name] = expected
    save("source-inventory.json", {
        "commit": PIN,
        "sha256": dict(sorted(source_hashes.items())),
    })
    locked = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, expected in locked.items():
        assert digest(ORIGINAL / name) == expected, name
    assert len(locked) == 39

    operations = Counter()
    errors = Counter()
    inputs = []
    observations = []
    total_ops = 0
    cases = list(workloads())
    historical = {}
    historical_total = 0
    for unit, name in (
        ("ast-foundation-unit", "foundation"),
        ("ast-bitvector-unit", "bitvector"),
        ("ast-transform-unit", "transform"),
        ("ast-predicate-unit", "predicate"),
        ("ast-statement-unit", "statement"),
    ):
        count = 0
        with (REPO / "rust" / unit / "cases.jsonl").open(encoding="utf-8") as source:
            for line_number, line in enumerate(source, 1):
                saved = json.loads(line)
                assert saved["fn"] == "scenario" and len(saved["args"]) == 1, (unit, line_number)
                request = saved["args"][0]
                expected = json.loads(saved["ok"])
                actual = json.loads(scenario(request))
                assert actual == expected, (unit, line_number, request[:400])
                count += 1
        historical[name] = count
        historical_total += count

    for case in cases:
        request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
        actuals = [scenario(request) for _ in range(RUNS)]
        assert all(value == actuals[0] for value in actuals[1:]), case["name"]
        parsed = json.loads(actuals[0])
        assert type(parsed) is list and len(parsed) == len(case["request"]["ops"]), case["name"]
        for op, row in zip(case["request"]["ops"], parsed):
            operations[op["op"]] += 1
            errors.update(collect_errors(row))
        inputs.append({"fn": "scenario", "args": [request]})
        observations.append({"name": case["name"], "area": case["area"], "request": case["request"], "actual": parsed})
        total_ops += len(case["request"]["ops"])

    expected_errors = (
        "BvNode::init(): Size cannot be equal to zero.",
        "BvNode::init(): Size cannot be greater than triton::bitsize::max_supported.",
        "DeclareNode::init(): The child node must be a VARIABLE_NODE or an ARRAY_NODE.",
        "SelectNode::init(): Must take two children.",
        "SelectNode::init(): Must take an array as first argument.",
        "SelectNode::init(): Size of indexing must be equal.",
        "StoreNode::init(): Must take three children.",
        "StoreNode::init(): Must take an array as first argument.",
        "StoreNode::init(): Size of indexing must be equal to the array indexing size.",
        "StoreNode::init(): The stored node must be 8-bit long",
        "triton::ast::getIndexSize(): The given node is not an array.",
    )
    assert all(errors.get(message, 0) for message in expected_errors), (expected_errors, errors)
    assert len(errors) == len(expected_errors), (expected_errors, errors)

    input_path = HERE / "inputs.jsonl"
    input_path.write_text("".join(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n" for row in inputs), encoding="utf-8")
    observation_path = HERE / "observations.jsonl"
    observation_path.write_text("".join(json.dumps(row, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n" for row in observations), encoding="utf-8")
    save("coverage.json", {
        "scenarios": len(cases),
        "operations_each_run": total_ops,
        "exact_runs_per_scenario": RUNS,
        "repeated_operations": {"total": total_ops * RUNS, "counts_by_action": dict(sorted(operations.items()))},
        "stable_native_errors": dict(sorted(errors.items())),
        "retained_corpus_replays": historical,
        "retained_corpus_total_exact_matches": historical_total,
        "existing_pinned_source_hashes": len(locked),
        "native_source_hashes": len(source_hashes),
        "native_source_inventory": dict(sorted(source_hashes.items())),
        "rust_anything_analyzer": json.loads((HERE / "analysis.json").read_text(encoding="utf-8"))["summary"],
        "analysis_start_here": json.loads((HERE / "analysis.json").read_text(encoding="utf-8"))["start_here"],
        "source_dll_sha256": expected_dll,
        "oracle_extension_sha256": digest(bridge),
        "pinned_original_commit": PIN,
        "original_worktree_clean": True,
    })

    analysis = json.loads((HERE / "analysis.json").read_text(encoding="utf-8"))
    artifact_paths = [REPO / "rust/ast-array-plan.md", REPO / "rust/reference/ast_array.py"]
    artifact_paths.extend(
        path for path in HERE.rglob("*")
        if path.is_file() and "native-build" not in path.parts and "__pycache__" not in path.parts
        and path.name != "validation.json"
    )
    artifact_hashes = {
        path.relative_to(REPO).as_posix(): digest(path)
        for path in sorted(set(artifact_paths))
    }
    save("validation.json", {
        "passed": True,
        "checkpoint": "native ARRAY/SELECT/STORE characterization and plan; implementation approval pending",
        "production_rust_implementation": False,
        "original": {
            "commit": PIN,
            "clean": True,
            "existing_source_lock_hashes": len(locked),
            "native_source_fingerprints": len(source_hashes),
            "native_library_sha256": expected_dll,
        },
        "analyzer": {
            "language": analysis["language"],
            "summary": analysis["summary"],
            "start_here": analysis["start_here"],
            "dependencies": analysis["dependencies"],
        },
        "native_observations": {
            "scenarios": len(cases),
            "operations_per_run": total_ops,
            "exact_runs_per_scenario": RUNS,
            "distinct_exact_error_messages": len(errors),
            "error_messages": dict(sorted(errors.items())),
            "prior_corpus_cases_replayed_exactly": historical_total,
            "prior_corpus": historical,
            "inputs_sha256": digest(input_path),
            "observations_sha256": digest(observation_path),
            "oracle_extension_sha256": digest(bridge),
        },
        "artifacts_sha256": artifact_hashes,
    })
    print(f"passed: {len(cases)} scenarios; {total_ops} operations/run; {RUNS} identical native executions per scenario")
    print(f"retained: {historical_total}/{historical_total} exact full-graph observations {historical}")
    print(f"errors: {dict(sorted(errors.items()))}")
    print(f"operations: {dict(sorted(operations.items()))}")


if __name__ == "__main__":
    main()
