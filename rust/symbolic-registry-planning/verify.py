"""Validate the pinned native registry observations and prior corpora."""
from collections import Counter
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace
import unittest

from corpus import Case, ok, unordered_probe, workloads
from generate_native import generated_source

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
ORIGINAL_MODULE = REPO / "rust/oracle-native/triton-507-build/src/libtriton/Release"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
RETAINED = ("ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate",
            "ast-statement", "ast-array", "path-constraint", "instruction", "path-manager")

sys.path.insert(0, str(REPO / "rust/reference"))
from symbolic_registry import scenario, _oracle


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def save_lines(name, rows):
    (HERE / name).write_text("".join(compact(row) + "\n" for row in rows), encoding="utf-8")


def run(*args, cwd=REPO):
    return subprocess.run(args, cwd=cwd, check=True, capture_output=True,
                          encoding="utf-8", timeout=240).stdout


def includes(expected, actual):
    if isinstance(expected, dict):
        return isinstance(actual, dict) and all(
            key in actual and includes(value, actual[key]) for key, value in expected.items()
        )
    return expected == actual


def observe(case):
    request = compact({"ops": case.ops})
    first = scenario(request)
    for _ in range(RUNS - 1):
        assert scenario(request) == first, case.name
    actual = json.loads(first)
    assert isinstance(actual, list) and len(actual) == len(case.ops), (case.name, actual)
    for index, (op, result) in enumerate(zip(case.ops, actual, strict=True)):
        expected = case.checks.get(index)
        if expected is not None:
            assert includes(expected, result), (case.name, index, op, expected, result)
        else:
            assert "error" not in result, (case.name, index, op, result)
    return request, actual


def original_tests():
    # The native build omits x86 Capstone support. These methods use
    # only metadata, so substitute the architecture selector in the fixture.
    sys.path.insert(0, str(ORIGINAL_MODULE))
    import triton
    assert Path(triton.__file__).resolve().parent == ORIGINAL_MODULE
    path = ORIGINAL / "src/testers/unittests/test_symbolic_variable.py"
    spec = importlib.util.spec_from_file_location("_original_registry_tests", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.ARCH = SimpleNamespace(X86_64=triton.ARCH.AARCH64)
    methods = ("test_id", "test_kind", "test_name", "test_bitsize",
               "test_comment", "test_str", "test_alias")
    fixture_requests = []

    class RecordingContext:
        def __init__(self):
            self.context = triton.TritonContext()

        def setArchitecture(self, architecture):
            self.context.setArchitecture(architecture)

        def newSymbolicVariable(self, size, alias=""):
            value = self.context.newSymbolicVariable(size, alias)
            fixture_requests.append((size, alias, value.getId(), value.getName()))
            return value

    module.TritonContext = RecordingContext
    for _ in range(2):
        result = unittest.TestResult()
        unittest.TestSuite(module.TestSymbolicVariable(name) for name in methods).run(result)
        assert result.testsRun == len(methods) and result.wasSuccessful(), (result.errors, result.failures)
    assert len(fixture_requests) == 56
    first = fixture_requests[:4]
    assert all(fixture_requests[i:i+4] == first for i in range(0, len(fixture_requests), 4))
    captured = Case("original-variable-factory-fixture")
    for size, alias, identifier, name in first:
        captured.var(f"v{identifier}", size, alias)
        captured.call("get_variable", ok({"size": size, "alias": alias, "id": identifier, "name": name}),
                      id=identifier)
    captured.op("variable_alias", ok(None), var="v3", value="v3")
    captured.call("get_variable", ok({"id": 3}), name="v3")
    return captured, {"methods": list(methods), "runs_per_method": 2,
                      "factory_calls": len(fixture_requests), "fixture_calls_per_run": len(first),
                      "fixture": "AArch64 architecture selector in place of X86_64",
                      "source_sha256": digest(path),
                      "pyd_sha256": digest(Path(triton.__file__))}


def source_state():
    assert run("git", "rev-parse", "HEAD", cwd=ORIGINAL).strip() == PIN
    assert run("git", "diff", "--name-only", PIN, cwd=ORIGINAL) == ""
    untracked = run("git", "ls-files", "--others", "--exclude-standard", cwd=ORIGINAL).splitlines()
    source_lock = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for relative, expected in source_lock.items():
        assert digest(ORIGINAL / relative) == expected, relative
    assert (HERE / "native-build/symbolic_registry.cpp").read_text(encoding="utf-8") == generated_source()
    return untracked, source_lock


def replay_retained():
    retained = {}
    for unit in RETAINED:
        path = REPO / "rust" / f"{unit}-unit" / "cases.jsonl"
        count = 0
        with path.open(encoding="utf-8") as stream:
            for count, line in enumerate(stream, 1):
                case = json.loads(line)
                assert case["fn"] == "scenario" and len(case["args"]) == 1, (unit, count)
                assert scenario(case["args"][0]) == case["ok"], (unit, count)
        retained[unit] = count
    assert sum(retained.values()) == 11315
    return retained


def replay():
    """Recheck the saved native observations without replacing the planning artifacts."""
    source_state()
    captured, tests = original_tests()
    recording = (HERE / "observations.jsonl").read_text(encoding="utf-8").splitlines()
    count = 0
    for count, (line, case) in enumerate(zip(recording, [*workloads(), captured], strict=True), 1):
        expected = json.loads(line)
        request, observed = observe(case)
        assert expected == {"name": case.name, "request": json.loads(request), "actual": observed}
    expected = json.loads((HERE / "validation.json").read_text(encoding="utf-8"))
    assert count == expected["native_scenarios"] and tests == expected["original_tests"]
    request, observed = observe(unordered_probe())
    raw = json.loads((HERE / "unordered-native.json").read_text(encoding="utf-8"))
    assert raw == {"request": json.loads(request), "actual": observed}
    assert replay_retained() == expected["retained_native_replays"]
    print(f"{count} saved native scenarios x {RUNS}, {expected['retained_native_total']} retained cases")


def main():
    untracked, source_lock = source_state()
    for relative, expected in json.loads((HERE / "baseline.json").read_text(encoding="utf-8")).items():
        assert digest(REPO / relative) == expected, relative

    captured, tests = original_tests()
    cases = [*workloads(), captured]
    assert len(cases) == len({case.name for case in cases})
    inputs, observations, errors = [], [], Counter()
    for case in cases:
        request, actual = observe(case)
        inputs.append({"fn": "scenario", "args": [request]})
        observations.append({"name": case.name, "request": json.loads(request), "actual": actual})
        errors.update(row["error"] for row in actual if "error" in row)
    order_case = unordered_probe()
    order_request, ordered = observe(order_case)
    alias, name, tainted = [row["result"] for row in ordered[-3:]]
    assert alias["id"] in {0, 1}
    assert name["id"] in {0, 2}
    assert sorted(tainted) == [0, 1, 2]
    save("unordered-native.json", {"request": json.loads(order_request), "actual": ordered})
    invalid = ("", "null", "[]", "{}", "{", '{"ops":null}', '{"ops":[0]}',
               '{"ops":[{}]}', '{"ops":[{"op":"engine_new_variable"}]}',
               compact({"ops": [{"op": "context", "key": "c"},
                                {"op": "engine", "key": "e", "ctx": "c", "arch": "aarch64"},
                                {"op": "mode", "ctx": "c", "id": 1, "enabled": True},
                                {"op": "engine_new_expression", "engine": "e", "node": None,
                                 "key": "x", "type": 2, "comment": ""}]}))
    assert all(scenario(request) == '"invalid request"' for request in invalid)

    retained = replay_retained()

    analysis = json.loads(run(TOOL, "analyze", REPO / "rust/reference", "--lang", "python", "--json"))
    port_map = json.loads(run(TOOL, "map", REPO / "rust/reference", "--crates",
                              REPO / "rust", "--check", "--json"))
    assert len(port_map["ports"]) == 17
    assert not any(row.get("changed_upstream") for row in port_map["ports"])
    assert [row["unit"] for row in port_map["not_ported"]] == ["symbolic_registry.py"]
    map_text = run(TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check")
    (REPO / "rust/PORT_MAP.md").write_text(map_text, encoding="utf-8")
    save("analysis.json", analysis)
    save("port-map.json", port_map)
    save_lines("inputs.jsonl", inputs)
    save_lines("observations.jsonl", observations)
    fingerprints = dict(row.split("=") for row in _oracle.source_fingerprints.strip("|").split("|"))
    validation = {
        "passed": True,
        "checkpoint": "ADR-032",
        "native_scenarios": len(cases),
        "native_operations_per_run": sum(len(case.ops) for case in cases),
        "independent_assertions": sum(len(case.checks) for case in cases),
        "repeat_count": RUNS,
        "widths": sum(case.name.startswith("width-") for case in cases),
        "exact_error_messages": dict(sorted(errors.items())),
        "native_unordered_probe": {"alias_id": alias["id"], "canonical_collision_id": name["id"],
                                   "raw_tainted_ids": tainted, "repeats": RUNS},
        "invalid_transport_requests": len(invalid),
        "original_tests": tests,
        "retained_native_replays": retained,
        "retained_native_total": sum(retained.values()),
        "preserved_artifacts": len(json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))),
        "oracle": {"commit": PIN, "tracked_tree_clean": True, "untracked": untracked,
                   "dll_sha256": digest(Path(_oracle.__file__).parent / "triton.dll"),
                   "helper_sha256": digest(Path(_oracle.__file__)),
                   "source_lock_count": len(source_lock), "source_fingerprints": fingerprints},
    }
    save("validation.json", validation)
    print(f"{len(cases)} scenarios x {RUNS}, {sum(retained.values())} retained native cases, "
          f"{len(errors)} exact errors, {len(tests['methods'])} original methods, map 17/18")


if __name__ == "__main__":
    if sys.argv[1:] == ["--replay"]:
        replay()
    elif not sys.argv[1:]:
        main()
    else:
        raise SystemExit("usage: verify.py [--replay]")
