"""Repeat pinned PathManager observations and audit prior artifacts."""
import ast
from collections import Counter
import hashlib
import importlib.util
import json
import re
from pathlib import Path
import subprocess
import sys
import types
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
DLL_SHA = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
RUNS = 10
sys.path[:0] = [str(REPO / "rust/reference"), str(HERE)]
from path_manager import scenario
from corpus import MAX32, MAX64, branch, case, node, push_stored, scalar_nodes, session, workloads


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def run(name, *args, timeout=240):
    result = subprocess.run(list(map(str, args)), cwd=REPO, capture_output=True,
                            text=True, encoding="utf-8", timeout=timeout)
    assert result.returncode == 0, (name, result.stdout[-4000:], result.stderr[-4000:])
    return result.stdout.strip()


def errors_in(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from errors_in(child)
    elif isinstance(value, list):
        for child in value:
            yield from errors_in(child)


def observe(value):
    request = json.dumps(value["request"], ensure_ascii=False, separators=(",", ":"))
    first = scenario(request)
    assert first != '"invalid request"', value["name"]
    assert all(scenario(request) == first for _ in range(RUNS - 1)), value["name"]
    actual = json.loads(first)
    assert type(actual) is list and len(actual) == len(value["request"]["ops"]), value["name"]
    return request, actual


def check_case(value, actual, errors, operations, areas):
    name = value["name"]
    ops = value["request"]["ops"]
    errors.extend(errors_in(actual))
    operations.update(op["op"] for op in ops)
    areas[name.split("-")[0]] += 1
    for op, row in zip(ops, actual):
        if "error" in row:
            assert op["op"] in {"path_manager_range", "path_manager_push_expr",
                                "path_manager_push_node", "path_manager_state",
                                "path_manager_reachable"}, (name, op, row)
    if name.startswith("ranges-count-"):
        count = int(name.removeprefix("ranges-count-"))
        for op, row in zip(ops, actual):
            if op["op"] != "path_manager_range":
                continue
            start, end = op["start"], op["end"]
            result = row["result"]["result"]
            if start > count:
                assert type(result) is list and len(result) == 0, (name, op, row)
            elif start < count and end > count:
                assert type(result) is list and len(result) == count - start, (name, op, row)
            elif start < count and start < end < count:
                assert type(result) is list and len(result) == end - start, (name, op, row)
            else:
                assert result["error"] == "PathManager::getPathConstraints(): Invalid items extraction.", (name, op, row)
    if name.startswith("copy-assign-"):
        snapshots = [row["result"] for op, row in zip(ops, actual)
                     if op["op"] == "path_manager_state"]
        assert [len(item["paths"]) for item in snapshots] == [1, 0, 1, 1, 1, 0], snapshots
        assert snapshots[0]["paths"][0]["comment"] == snapshots[2]["paths"][0]["comment"] == "first\u0000comment"
        assert snapshots[-1]["paths"] == []
    if name.startswith("fold-flags-"):
        flags = tuple(character == "1" for character in name.removeprefix("fold-flags-"))
        snapshot = next(row["result"] for op, row in zip(ops, actual)
                        if op["op"] == "path_manager_state")
        assert snapshot["size"] == 3
        for state, taken in zip(snapshot["paths"], flags):
            assert state["branches"][0]["taken"] is taken
    if name == "copy-shares-mode-and-ast-context":
        snapshots = [row["result"] for op, row in zip(ops, actual)
                     if op["op"] == "path_manager_state"]
        assert [item["size"] for item in snapshots] == [1, 1, 1, 1]
        assert [item["paths"][-1]["comment"] for item in snapshots] == [
            "manager", "copy", "manager", "copy"]
    if name == "assignment-rebinds-shared-context-and-modes":
        snapshots = [row["result"] for op, row in zip(ops, actual)
                     if op["op"] == "path_manager_state"]
        assert [item["size"] for item in snapshots] == [1, 2, 2], snapshots
        assert snapshots[0]["paths"][0]["comment"] == "rebound"
        assert snapshots[-1]["paths"][-1]["comment"] == "source mode wins"
    if name == "nonlogical-path-predicate-error-preserves-append":
        state = next(row["result"] for op, row in zip(ops, actual)
                     if op["op"] == "path_manager_state")
        reached = next(row["result"] for op, row in zip(ops, actual)
                       if op["op"] == "path_manager_reachable")
        error = "LandNode::init(): Must take logical nodes as arguments."
        assert state["size"] == 1 and state["predicate"]["error"] == error
        assert reached["result"]["error"] == error
    if name.startswith("instruction-direct-width-"):
        width = int(name.removeprefix("instruction-direct-width-"))
        snapshot = next(row["result"] for op, row in zip(ops, actual)
                        if op["op"] == "path_manager_state")
        assert snapshot["size"] == 1
        path = snapshot["paths"][0]
        assert path["thread_id"] == MAX32
        assert path["branches"][0]["source"] == f"0x{MAX64:x}"
        assert path["branches"][0]["predicate"]["width"] == 1
        assert width in (1, 8, 16, 32, 64, 128, 256, 512)
    if name.startswith("errors-zero-width"):
        zero_errors = [row["error"] for op, row in zip(ops, actual)
                       if op["op"] == "path_manager_push_expr" and "error" in row]
        assert zero_errors == ["PathManager::pushPathConstraint(): The node size cannot be zero."], zero_errors
    if name == "errors-expression-root-order-and-node-sort":
        found = [row["error"] for row in actual if "error" in row]
        assert found == ["SymbolicExpression::getAst(): No AST defined.",
                         "PathManager::pushPathConstraint(): The node must be a logical node."], found


class NativeNode:
    def __init__(self, text):
        self.text = text

    def __str__(self):
        return self.text


class NativePathConstraint:
    def __init__(self, state):
        self.state = state

    def getComment(self):
        return self.state["comment"]


class NativeAstContext:
    def __init__(self, context):
        self.context = context

    def bvtrue(self):
        key = self.context.new_key("true")
        self.context.apply({"op": "node", "key": key, "ctx": "c", "kind": "bv",
                            "value": "0x1", "size": 1})
        return key

    def equal(self, left, right):
        key = self.context.new_key("equal")
        self.context.apply({"op": "node", "key": key, "ctx": "c", "kind": "equal",
                            "left": left, "right": right})
        return key


class NativeContext:
    """Fixture routes every observed operation to actual native C++ methods."""
    def __init__(self, fixture):
        self.ops = [{"op": "context", "key": "c"},
                    {"op": "path_manager", "key": "m", "ctx": "c"}]
        self.counter = 0
        if fixture == "one-path":
            self.ops += [{"op": "node", "key": "one", "ctx": "c", "kind": "bv",
                          "value": "0x1", "size": 1}]
            self.add_path("p", [branch("one", True, 17, 108)])
        elif fixture == "pushpop":
            self.ops += [
                {"op": "node", "key": "one", "ctx": "c", "kind": "bv", "value": "0x1", "size": 1},
                {"op": "expression", "key": "expr", "node": "one", "id": 35, "type": 2, "comment": ""},
                {"op": "node", "key": "ref", "ctx": "c", "kind": "reference", "expr": "expr"},
                {"op": "node", "key": "initial", "ctx": "c", "kind": "equal", "left": "ref", "right": "one"},
            ]
            self.add_path("p", [branch("initial", True, 0, 0)])
        elif fixture == "reach":
            self.ops += [
                {"op": "node", "key": "one", "ctx": "c", "kind": "bv", "value": "0x1", "size": 8},
                {"op": "node", "key": "two", "ctx": "c", "kind": "bv", "value": "0x2", "size": 8},
                {"op": "node", "key": "cond", "ctx": "c", "kind": "equal", "left": "one", "right": "two"},
                {"op": "node", "key": "not_cond", "ctx": "c", "kind": "lnot", "node": "cond"},
            ]
            self.add_path("p", [branch("cond", True, 17, 108), branch("not_cond", False, 17, 23)])

    def new_key(self, prefix):
        self.counter += 1
        return f"{prefix}_{self.counter}"

    def add_path(self, key, branches):
        self.ops += [{"op": "path_constraint", "key": key}]
        self.ops += [{"op": "path_add", "path": key, "node": row["predicate"],
                      "taken": row["taken"], "source": row["source"],
                      "destination": row["destination"]} for row in branches]
        self.ops.append({"op": "path_manager_push_path", "manager": "m", "path": key})

    def apply(self, operation):
        self.ops.append(operation)
        request = json.dumps({"ops": self.ops}, ensure_ascii=False, separators=(",", ":"))
        rows = json.loads(scenario(request))
        row = rows[-1]
        assert "error" not in row, row
        return row.get("result")

    def setMode(self, mode, enabled):
        self.apply({"op": "mode", "ctx": "c", "id": mode, "enabled": enabled})

    def getAstContext(self):
        return NativeAstContext(self)

    def pushPathConstraint(self, node_value, comment=""):
        self.apply({"op": "path_manager_push_node", "manager": "m",
                    "node": node_value, "comment": comment})

    def popPathConstraint(self):
        self.apply({"op": "path_manager_pop", "manager": "m"})

    def _manager_state(self):
        return self.apply({"op": "path_manager_state", "manager": "m"})

    def getPathConstraints(self):
        return [NativePathConstraint(row) for row in self._manager_state()["paths"]]

    def getPathPredicate(self):
        return NativeNode(self._manager_state()["predicate"]["text"])

    def getPredicatesToReachAddress(self, address):
        result = self.apply({"op": "path_manager_reachable", "manager": "m",
                             "address": address, "render": True})
        return [NativeNode(row["text"]) for row in result["result"]]


def original_methods():
    source = ORIGINAL / "src/testers/unittests/test_path_constraint.py"
    tree = ast.parse(source.read_text(encoding="utf-8"))
    cls = next(item for item in tree.body if isinstance(item, ast.ClassDef)
               and item.name == "TestPathConstraint")
    names = ("test_getPathConstraints", "test_pushpop", "test_reachingBB",
             "test_pushPathConstraintComment")
    methods = [item for item in cls.body if isinstance(item, ast.FunctionDef) and item.name in names]
    assert len(methods) == len(names)
    namespace = {"MODE": types.SimpleNamespace(PC_TRACKING_SYMBOLIC=7)}
    exec(compile(ast.Module(body=methods, type_ignores=[]), str(source), "exec"), namespace)
    fixtures = {"test_getPathConstraints": "one-path", "test_pushpop": "pushpop",
                "test_reachingBB": "reach", "test_pushPathConstraintComment": "empty"}
    for _ in range(2):
        for name in names:
            instance = unittest.TestCase()
            instance.ctx = NativeContext(fixtures[name])
            namespace[name](instance)
    return {"source": source.relative_to(ORIGINAL).as_posix(),
            "source_sha256": digest(source), "unchanged_method_bodies": list(names),
            "runs_per_method": 2,
            "fixture_substitution": "The unchanged method bodies run against direct native C++ PathManager observations; x86 instruction execution and solver-backed tests are not substituted or claimed."}


def transport_checks():
    requests = ("", "null", "[]", "{}", "{", '{"ops":null}', '{"ops":[0]}',
                json.dumps({"ops": [{}]}))
    for request in requests:
        assert scenario(request) == '"invalid request"', request
    return len(requests)


def main():
    assert run("oracle commit", "git", "-C", ORIGINAL, "rev-parse", "HEAD") == PIN
    assert run("oracle status", "git", "-C", ORIGINAL, "status", "--porcelain") == ""
    native = HERE / "native-build/Release"
    import _path_manager_oracle as oracle
    assert Path(oracle.__file__).resolve().parent == native.resolve()
    assert digest(native / "triton.dll") == DLL_SHA
    generated = importlib.util.spec_from_file_location("_path_manager_generator", HERE / "generate_native.py")
    generator = importlib.util.module_from_spec(generated)
    sys.modules[generated.name] = generator
    generated.loader.exec_module(generator)
    assert (HERE / "native-build/path_manager.cpp").read_text(encoding="utf-8") == generator.generated_source()
    fingerprints = {}
    original_lib = ORIGINAL / "src/libtriton"
    for row in oracle.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        path = original_lib / name
        fingerprints[name] = digest(path)
        assert fingerprints[name] == expected, name

    cases = list(workloads())
    assert len(cases) == len({value["name"] for value in cases})
    errors, operations, areas = [], Counter(), Counter()
    inputs, observations = [], []
    for value in cases:
        request, actual = observe(value)
        check_case(value, actual, errors, operations, areas)
        inputs.append({"fn": "scenario", "args": [request]})
        observations.append({**value, "actual": actual})

    required_errors = {
        "PathManager::getPathConstraints(): Invalid items extraction.",
        "PathManager::pushPathConstraint(): The node size cannot be zero.",
        "PathManager::pushPathConstraint(): The node must be a logical node.",
        "SymbolicExpression::getAst(): No AST defined.",
        "PathConstraint::getTakenPredicate(): Something wrong, no branch taken.",
        "LandNode::init(): Must take logical nodes as arguments.",
    }
    assert required_errors <= set(errors), {value: errors.count(value) for value in set(errors)}
    assert "PathManager::pushPathConstraint(): The node cannot be null." not in errors

    source_lock = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    assert len(source_lock) == 39
    for relative, expected in source_lock.items():
        assert digest(ORIGINAL / relative) == expected, relative

    tests = original_methods()
    invalid_transports = transport_checks()
    (HERE / "inputs.jsonl").write_text(
        "".join(json.dumps(row, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n"
                for row in inputs), encoding="utf-8")
    (HERE / "observations.jsonl").write_text(
        "".join(json.dumps(row, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n"
                for row in observations), encoding="utf-8")

    retained = {}
    for unit in ("ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate",
                 "ast-statement", "ast-array", "path-constraint", "instruction"):
        count = 0
        cases_path = REPO / f"rust/{unit}-unit/cases.jsonl"
        for line_number, line in enumerate(cases_path.read_text(encoding="utf-8").splitlines(), 1):
            saved_case = json.loads(line)
            assert saved_case["fn"] == "scenario" and len(saved_case["args"]) == 1
            assert scenario(saved_case["args"][0]) == saved_case["ok"], (unit, line_number)
            count += 1
        retained[unit] = count
    assert sum(retained.values()) == 11037, retained

    analyzer_text = run("analyze", TOOL, "analyze", REPO, "--json", timeout=240)
    analyzer = json.loads(analyzer_text)
    save("analysis.json", analyzer)
    map_json = json.loads(run("map-json", TOOL, "map", REPO / "rust/reference",
                              "--crates", REPO / "rust", "--check", "--json"))
    assert len(map_json["ports"]) == 16
    assert not any(row.get("changed_upstream") for row in map_json["ports"])
    assert [row["unit"] for row in map_json["not_ported"]] == ["path_manager.py"]
    save("port-map.json", map_json)
    map_text = run("map", TOOL, "map", REPO / "rust/reference",
                   "--crates", REPO / "rust", "--check")
    (REPO / "rust/PORT_MAP.md").write_text(map_text + "\n", encoding="utf-8")

    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))["sha256"]
    allowed = {"rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
               "rust/GLOSSARY.md", "rust/PORT_MAP.md"}
    changed = {name: {"before": expected, "after": digest(REPO / name)}
               for name, expected in baseline.items()
               if (REPO / name).is_file() and digest(REPO / name) != expected}
    assert not set(changed) - allowed, changed
    missing = sorted(name for name in baseline if not (REPO / name).is_file())
    assert not missing, missing
    assert all(digest(HERE / "before/rust" / Path(name).name) == baseline[name]
               for name in allowed)
    for name in changed:
        changed[name]["reason"] = "Advance the PathManager native planning checkpoint and measured map."
    save("preservation.json", {"baseline_artifacts": len(baseline),
                               "unchanged_artifacts": len(baseline) - len(changed),
                               "changed_checkpoint_docs": changed,
                               "production_rust_manifests_lockfiles_recordings_and_bindings_unchanged": True})

    lock = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    planner_files = [path for path in HERE.rglob("*") if path.is_file()
                     and "native-build" not in path.parts and "__pycache__" not in path.parts
                     and path.name != "validation.json"]
    outputs = [REPO / "rust/path-manager-plan.md",
               REPO / "rust/research/path-manager-contracts.md",
               REPO / "rust/reference/path_manager.py", REPO / "rust/MAP.md",
               REPO / "rust/HANDOFF.md", REPO / "rust/DECISIONS.md",
               REPO / "rust/GLOSSARY.md", REPO / "rust/PORT_MAP.md"]
    artifacts = {path.relative_to(REPO).as_posix(): digest(path)
                 for path in sorted(set(planner_files + outputs))}
    coverage = {"scenarios": len(cases), "operations_per_run": sum(operations.values()),
                "identical_native_runs_per_scenario": RUNS,
                "categories": dict(sorted(areas.items())),
                "operations": dict(sorted(operations.items())),
                "native_exact_errors": dict(sorted(Counter(errors).items())),
                "unchanged_original_test_methods": tests,
                "invalid_transport_requests": invalid_transports,
                "retained_unit_cases": retained,
                "retained_exact_cases": sum(retained.values())}
    save("coverage.json", coverage)
    save("source-inventory.json", {"commit": PIN, "dll_sha256": DLL_SHA,
                                    "source_lock_hashes": len(lock),
                                    "compiled_native_fingerprints": fingerprints})
    save("validation.json", {"passed": True,
                             "checkpoint": "PathManager native characterization and single-unit plan",
                             "rust_implementation_started": False,
                             "fresh_rust_bridge_diff_benchmark_gate_claimed": False,
                             "oracle": {"commit": PIN, "clean": True,
                                        "dll_sha256": DLL_SHA,
                                        "source_lock_hashes": len(lock),
                                        "native_source_fingerprints": len(fingerprints)},
                             "native_observations": coverage,
                             "analyzer": {"summary": analyzer.get("summary"),
                                          "start_here": analyzer.get("start_here"),
                                          "dependencies": analyzer.get("dependencies")},
                             "port_map": {"ported_units": len(map_json["ports"]),
                                          "not_ported": [row["unit"] for row in map_json["not_ported"]]},
                             "preservation": {"baseline_artifacts": len(baseline),
                                              "unchanged_artifacts": len(baseline) - len(changed),
                                              "changed_paths": sorted(changed)},
                             "artifacts_sha256": artifacts})
    print(json.dumps({"passed": True, "scenarios": len(cases),
                      "operations_per_run": sum(operations.values()),
                      "identical_runs_per_scenario": RUNS,
                      "native_errors": dict(Counter(errors)),
                      "original_methods": list(tests["unchanged_method_bodies"]),
                      "retained": retained, "baseline_artifacts": len(baseline),
                      "changed_checkpoint_docs": sorted(changed)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
