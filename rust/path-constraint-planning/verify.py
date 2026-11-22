"""Repeat native observations and audit preservation; this is not a Rust gate."""
import ast
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import types
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
DLL_SHA = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
RUNS = 10
sys.path[:0] = [str(REPO / "rust/reference"), str(HERE)]
from path_constraint import _oracle, scenario
from corpus import add, case, node, state, workloads


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def run(*command):
    value = subprocess.run(command, cwd=REPO, capture_output=True, text=True, encoding="utf-8", timeout=90)
    assert value.returncode == 0, (command, value.stdout, value.stderr)
    return value.stdout.strip()


def errors_in(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from errors_in(child)
    elif isinstance(value, list):
        for child in value:
            yield from errors_in(child)


def check_case(workload, actual):
    name = workload["name"]
    ops = workload["request"]["ops"]
    assert type(actual) is list and len(actual) == len(ops), name
    snapshots = [row["result"] for op, row in zip(ops, actual) if op["op"] == "path_state"]
    for op, row in zip(ops, actual):
        if "error" in row:
            assert op["op"] in {"path_add", "path_taken_node"}, (name, op, row)
        if op["op"] == "compare":
            assert row["result"]["identity"] is True, (name, op, row)
    if name.startswith("width-"):
        width = int(name.removeprefix("width-"))
        assert snapshots[0]["branches"][0]["predicate"]["width"] == width
        assert snapshots[1]["source"] == "0xffffffffffffffff"
        assert snapshots[1]["taken_address"] == "0x0"
    elif name.startswith("taken-"):
        flags = [op["taken"] for op in ops if op["op"] == "path_add"]
        for snapshot in snapshots:
            assert [b["taken"] for b in snapshot["branches"]] == flags
            if True in flags:
                first = flags.index(True)
                assert snapshot["source"] == hex(17 + first)
                assert snapshot["taken_address"] == hex(108 + first)
            else:
                assert "error" in snapshot["source"] and "error" in snapshot["taken_predicate"]
            if flags:
                assert snapshot["multiple"] == (len(flags) > 1)
            else:
                assert "error" in snapshot["multiple"]
    elif name.startswith("comment-"):
        comment = next(op["value"] for op in ops if op["op"] == "path_comment")
        assert snapshots[0]["comment"] == comment
        assert snapshots[1]["comment"] == "replacement"
        assert snapshots[2]["comment"] == snapshots[3]["comment"] == comment
        assert snapshots[4]["comment"] == "" and not snapshots[4]["branches"]
    elif name == "error-null-append-is-atomic":
        assert snapshots[0] == snapshots[1]
        assert len(snapshots[2]["branches"]) == 2
    elif name == "copy-independent-vector-metadata-shared-ast":
        p, q, r, self_assigned = snapshots
        assert [len(value["branches"]) for value in (p, q, r)] == [1, 2, 1]
        assert [value["comment"] for value in (p, q, r)] == ["original", "copy", "original"]
        assert [value["thread_id"] for value in (p, q, r)] == [10, 20, 10]
        assert [value["branches"][0]["predicate"]["value"] for value in (p, q, r)] == ["0x4"] * 3
        assert q == self_assigned
        nodes = [row["result"] for op, row in zip(ops, actual) if op["op"] == "node_state"]
        assert [value["parent_count"] for value in nodes] == [0, 0]
    elif name == "symbolic-value-mutation-does-not-change-taken":
        assert [value["branches"][0]["predicate"]["value"] for value in snapshots] == ["0x0", "0x1", "0x1", "0x0", "0x0"]
        assert all(value["branches"][0]["taken"] for value in snapshots)
    elif name == "reference-expression-root-is-shared":
        assert [value["branches"][0]["predicate"]["value"] for value in snapshots] == ["0x1", "0x2", "0x2"]
    elif name == "lifetime-copy-getter-and-context-retention":
        assert [row["result"] for op, row in zip(ops, actual) if op["op"].startswith("alive_")] == [True, True, True, True, False, False]
    elif name == "lifetime-assignment-releases-replaced-root":
        assert [row["result"] for op, row in zip(ops, actual) if op["op"] == "alive_node"] == [True, False]
    return snapshots


class NativeFixture:
    """Schema-only access to actual native getter results; no branch algorithm."""
    def __init__(self):
        self.ops = case("original-getters", [
            node("yes", "equal", left="x", right="x"),
            node("no", "equal", left="x", right="y"),
            add(predicate="yes"), add(predicate="no", taken=False, destination=23),
        ])["request"]["ops"]
        self.queries = 0

    def snapshot(self):
        self.queries += 1
        return _oracle.scenario(self.ops + [state()])[-1]["result"]

    def getPathConstraints(self):
        return [self]

    def isMultipleBranches(self):
        return self.snapshot()["multiple"]

    def getSourceAddress(self):
        return int(self.snapshot()["source"], 16)

    def getTakenAddress(self):
        return int(self.snapshot()["taken_address"], 16)

    def getTakenPredicate(self):
        result = _oracle.scenario(self.ops + [
            {"op": "path_taken_node", "path": "p", "key": "taken"},
            {"op": "node_state", "node": "taken"},
        ])[-1]["result"]
        self.queries += 1
        return types.SimpleNamespace(evaluate=lambda: int(result["value"], 16))

    def getBranchConstraints(self):
        return [{"isTaken": value["taken"], "srcAddr": int(value["source"], 16),
                 "dstAddr": int(value["destination"], 16)} for value in self.snapshot()["branches"]]


def original_methods():
    source = ORIGINAL / "src/testers/unittests/test_path_constraint.py"
    parsed = ast.parse(source.read_text(encoding="utf-8"))
    cls = next(item for item in parsed.body if isinstance(item, ast.ClassDef) and item.name == "TestPathConstraint")
    names = ("test_isMultipleBranches", "test_getTakenPredicate", "test_getSourceAddress", "test_getTakenAddress", "test_getBranchConstraints")
    methods = [item for item in cls.body if isinstance(item, ast.FunctionDef) and item.name in names]
    assert len(methods) == len(names)
    namespace = {}
    exec(compile(ast.Module(body=methods, type_ignores=[]), str(source), "exec"), namespace)
    fixture = NativeFixture()
    for _ in range(2):
        for name in names:
            instance = unittest.TestCase()
            instance.ctx = fixture
            namespace[name](instance)
    return {"source": source.relative_to(ORIGINAL).as_posix(), "source_sha256": digest(source),
            "unchanged_method_bodies": list(names), "runs_per_method": 2,
            "native_query_calls": fixture.queries,
            "fixture_substitution": "Original x86-processing setUp replaced by two native PathConstraint branches (true,17,108,true) and (false,17,23,false), using direct native getters. No x86 processing, path manager or solver result claimed."}


def transport_checks():
    requests = ["", "null", "[]", "{}", "{", '{"ops":null}', '{"ops":[0]}',
                json.dumps({"ops": [{}]})]
    for changes in ({"source": -1}, {"destination": 1 << 64}, {"taken": 1}, {"source": True}):
        request = case("transport", [add(**changes)])
        requests.append(json.dumps(request["request"]))
    for value in (-1, 1 << 32, True, "0"):
        requests.append(json.dumps(case("transport", [{"op": "path_thread", "path": "p", "value": value}])["request"]))
    for request in requests:
        assert scenario(request) == '"invalid request"', request
    return len(requests)


def main():
    assert run("git", "-C", str(ORIGINAL), "rev-parse", "HEAD") == PIN
    assert not run("git", "-C", str(ORIGINAL), "status", "--porcelain")
    bridge = HERE / "native-build/Release/_path_constraint_oracle.pyd"
    assert Path(_oracle.__file__).resolve() == bridge.resolve()
    assert digest(bridge.parent / "triton.dll") == DLL_SHA
    sources = {}
    for row in _oracle.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        assert digest(ORIGINAL / "src/libtriton" / name) == expected, name
        sources["src/libtriton/" + name] = expected
    for name in ("src/libtriton/bindings/python/objects/pyPathConstraint.cpp",
                 "src/testers/unittests/test_path_constraint.py",
                 "src/libtriton/engines/symbolic/pathManager.cpp", "src/libtriton/includes/triton/pathManager.hpp"):
        sources[name] = digest(ORIGINAL / name)
    locked = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, expected in locked.items():
        assert digest(ORIGINAL / name) == expected, name
    assert len(locked) == 39
    save("source-inventory.json", {"commit": PIN, "native_compiled_fingerprints": 17, "sha256": dict(sorted(sources.items()))})

    inputs, observations = [], []
    operations, errors, categories = Counter(), Counter(), Counter()
    kinds = set()
    cases = list(workloads())
    assert len({value["name"] for value in cases}) == len(cases)
    for workload in cases:
        request = json.dumps(workload["request"], ensure_ascii=False, separators=(",", ":"))
        runs = [scenario(request) for _ in range(RUNS)]
        assert all(value == runs[0] for value in runs[1:]), workload["name"]
        actual = json.loads(runs[0])
        snapshots = check_case(workload, actual)
        for snapshot in snapshots:
            kinds.update(value["predicate"]["type"] for value in snapshot["branches"])
        operations.update(op["op"] for op in workload["request"]["ops"])
        categories[workload["area"]] += 1
        errors.update(errors_in(actual))
        inputs.append({"fn": "scenario", "args": [request]})
        observations.append({**workload, "actual": actual})
    enum_text = (ORIGINAL / "src/libtriton/includes/triton/astEnums.hpp").read_text(encoding="utf-8")
    expected_kinds = {int(value) for value in re.findall(r"\b[A-Z0-9_]+_NODE\s*=\s*(\d+)", enum_text)} - {0}
    assert len(kinds) == 55 and kinds == expected_kinds
    expected_errors = {
        "PathConstraint::addBranchConstraint(): The PC node cannot be null.",
        "PathConstraint::getSourceAddress(): Something wrong, no branch.",
        "PathConstraint::getTakenAddress(): Something wrong, no branch taken.",
        "PathConstraint::getTakenPredicate(): Something wrong, no branch taken.",
        "PathConstraint::isMultipleBranches(): Path Constraint is empty.",
    }
    assert set(errors) == expected_errors, dict(errors)
    for filename, rows in (("inputs.jsonl", inputs), ("observations.jsonl", observations)):
        (HERE / filename).write_text("".join(json.dumps(row, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n" for row in rows), encoding="utf-8")

    tests = original_methods()
    save("original-tests.json", tests)
    malformed_requests = transport_checks()
    historical = {}
    for unit in ("ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate", "ast-statement", "ast-array"):
        count = 0
        with (REPO / "rust" / f"{unit}-unit/cases.jsonl").open(encoding="utf-8") as source:
            for line_number, line in enumerate(source, 1):
                saved = json.loads(line)
                assert saved["fn"] == "scenario" and len(saved["args"]) == 1
                assert scenario(saved["args"][0]) == saved["ok"], (unit, line_number)
                count += 1
        historical[unit] = count

    prior_map = HERE / "prior-PORT_MAP.md"
    if not prior_map.exists():
        prior_map.write_bytes((REPO / "rust/PORT_MAP.md").read_bytes())
    map_args = ("rust-anything", "map", str(REPO / "rust/reference"), "--crates", str(REPO / "rust"), "--check")
    mapped = json.loads(run(*map_args, "--json"))
    assert len(mapped["ports"]) == 14 and not any(value.get("changed_upstream") for value in mapped["ports"])
    assert [value["unit"] for value in mapped["not_ported"]] == ["path_constraint.py"]
    save("port-map.json", mapped)
    (REPO / "rust/PORT_MAP.md").write_text(run(*map_args) + "\n", encoding="utf-8")

    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))["sha256"]
    assert digest(prior_map) == baseline["rust/PORT_MAP.md"]
    for name in ("HANDOFF.md", "DECISIONS.md", "GLOSSARY.md"):
        assert digest(HERE / "before/rust" / name) == baseline["rust/" + name]
    changed = {name: {"before": expected, "after": digest(REPO / name)} for name, expected in baseline.items() if digest(REPO / name) != expected}
    permitted = {"rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/PORT_MAP.md", "rust/GLOSSARY.md"}
    assert not set(changed) - permitted, changed
    for name, detail in changed.items():
        detail["reason"] = "Update native planning checkpoint, proposal, glossary or generated adapter map."
    save("preservation.json", {"baseline_artifacts": len(baseline), "unchanged_artifacts": len(baseline) - len(changed), "changed_artifacts": changed,
                               "production_rust_manifests_lockfiles_recordings_and_bindings_unchanged": True})
    coverage = {"scenarios": len(cases), "operations_per_run": sum(operations.values()),
                "identical_native_runs_per_scenario": RUNS, "categories": dict(sorted(categories.items())),
                "operations": dict(sorted(operations.items())), "ast_types_retained": sorted(kinds),
                "native_exact_errors": dict(sorted(errors.items())), "retained_corpus": historical,
                "retained_cases_exact": sum(historical.values()), "original_test_methods": tests,
                "invalid_transport_requests": malformed_requests}
    save("coverage.json", coverage)
    analysis = json.loads((HERE / "analysis.json").read_text(encoding="utf-8"))
    artifacts = [REPO / "rust/reference/path_constraint.py", REPO / "rust/research/path-constraint-contracts.md", REPO / "rust/path-constraint-plan.md"]
    artifacts += [path for path in HERE.rglob("*") if path.is_file() and "native-build" not in path.parts and "__pycache__" not in path.parts and path.name != "validation.json"]
    hashes = {path.relative_to(REPO).as_posix(): digest(path) for path in sorted(set(artifacts))}
    save("validation.json", {"passed": True, "checkpoint": "PathConstraint native characterization and single-unit implementation proposal",
                             "rust_implementation_started": False, "fresh_rust_gate_diff_benchmark_claimed": False,
                             "original": {"commit": PIN, "clean": True, "native_library_sha256": DLL_SHA,
                                          "existing_source_lock_hashes": len(locked), "native_source_fingerprints": 17, "source_inventory_entries": len(sources)},
                             "native_observations": coverage, "analyzer": {"summary": analysis["summary"], "start_here": analysis["start_here"], "dependencies": analysis["dependencies"]},
                             "preservation": {"baseline_artifacts": len(baseline), "unchanged_artifacts": len(baseline) - len(changed), "changed_paths": sorted(changed)},
                             "oracle_extension_sha256": digest(bridge), "artifacts_sha256": hashes})
    print(json.dumps({"passed": True, "scenarios": len(cases), "operations_per_run": sum(operations.values()),
                      "native_runs": RUNS, "ast_kinds": len(kinds), "native_errors": len(errors),
                      "retained": historical, "unchanged_original_methods_run_twice": len(tests["unchanged_method_bodies"]),
                      "baseline_artifacts": len(baseline), "changed_baseline": sorted(changed)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
