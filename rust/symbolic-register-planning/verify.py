"""Reproduce the pinned native SymbolicEngine register planning checkpoint."""
import ast
from collections import Counter
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
ORIGINAL_MODULE = REPO / "rust/oracle-native/triton-507-build/src/libtriton/Release"
RUNS = 10
RETAINED = ("ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate",
            "ast-statement", "ast-array", "path-constraint", "instruction",
            "path-manager", "symbolic-registry")
sys.path.insert(0, str(REPO / "rust/reference"))
from symbolic_register import scenario, _oracle
from corpus import workloads


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n",
                             encoding="utf-8")


def save_lines(name, rows):
    (HERE / name).write_text("".join(compact(row) + "\n" for row in rows), encoding="utf-8")


def run(*args, cwd=REPO):
    return subprocess.run(args, cwd=cwd, check=True, capture_output=True,
                          encoding="utf-8", timeout=300).stdout


def state(results, index):
    row = results[index]
    assert "error" not in row, (index, row)
    return row["result"]


def check_case(case, results, errors):
    assert len(case["ops"]) == len(results), case["name"]
    errors.update(row["error"] for row in results if "error" in row)
    name = case["name"]
    if name == "aarch64-default-parent-and-immutable-registers":
        x0, w0, sp, wsp, pc, xzr, wzr = (state(results, i) for i in range(2, 9))
        assert (x0["id"], x0["parent"], x0["bits"], x0["concrete"]) == (288, 288, 64, "0x0")
        assert (w0["id"], w0["parent"], w0["bits"]) == (319, 288, 32)
        assert (sp["id"], wsp["parent"], pc["bits"]) == (351, 351, 64)
        assert xzr["mutable"] is False and wzr["parent"] == xzr["id"]
        assert results[15]["result"] is False and state(results, 16) == []
        ast_rows = [state(results, i) for i in range(9, 15)]
        assert [(row["width"], row["value"]) for row in ast_rows] == [
            (64, "0x0"), (32, "0x0"), (64, "0x0"), (64, "0x0"),
            (64, "0x0"), (32, "0x0")]
    elif name == "aarch64-subregister-symbolize-concretize":
        before = state(results, 3)
        variable = state(results, 4)
        parent, child = state(results, 5), state(results, 6)
        assert before["concrete"] == "0x55667788"
        assert (variable["id"], variable["kind"], variable["origin"],
                variable["size"], variable["alias"]) == (0, 1, 319, 32, "entry")
        assert (parent["expression_id"], parent["symbolized"], parent["concrete"]) == (
            0, True, "0x1122334455667788")
        assert child["expression_id"] == 0
        assert state(results, 7)["value"] == "0x1122334455667788"
        assert results[8]["result"] is True and state(results, 9) == [288]
        assert state(results, 11) == [] and state(results, 12)["value"] == "0x1122334455667788"
    elif name == "aarch64-vector-register-projection":
        before, variable, parent, ast_row = (state(results, i) for i in (3, 4, 5, 6))
        assert (before["id"], before["parent"], before["bits"]) == (520, 360, 128)
        assert (variable["id"], variable["origin"], variable["size"]) == (0, 520, 128)
        assert parent["id"] == 360 and parent["expression_id"] == 0
        assert parent["concrete"] == "0x112233445566778899aabbccddeeff00"
        assert ast_row["value"] == parent["concrete"]
        assert state(results, 7) == [360] and state(results, 9) == []
    elif name == "aarch64-assignment-validation-order":
        assert results[6]["error"] == (
            "SymbolicEngine::assignSymbolicExpressionToRegister(): "
            "The size of the symbolic expression is not equal to the target register.")
        assert results[8]["error"] == (
            "SymbolicEngine::assignSymbolicExpressionToRegister(): "
            "We can assign an expression only on parent registers.")
        assert state(results, 7) == []
        assigned = state(results, 10)
        assert (assigned["expression_id"], assigned["expression"]["type"],
                assigned["concrete"]) == (1, 1, "0x1122334455667788")
        assert state(results, 11)["value"] == "0x55667788"
        assert results[12]["result"] is False and state(results, 13) == [288]
        assert state(results, 15)["concrete"] == "0x7" and state(results, 17) == []
    elif name == "aarch64-immutable-and-invalid-register-errors":
        immutable = "SymbolicEngine::symbolizeRegister(): This register is immutable"
        assert [results[i]["error"] for i in (2, 3)] == [immutable, immutable]
        assert state(results, 4) == []
        assert state(results, 5)["id"] == 0 and state(results, 6)["expression_id"] == 0
        invalid = "AArch64Cpu::getRegister(): Invalid register for this architecture."
        assert results[7]["error"] == results[8]["error"] == invalid
    elif name == "arm32-register-state-and-concretization":
        r0, sp, pc = (state(results, i) for i in (2, 3, 4))
        assert (r0["parent"], r0["bits"], sp["bits"], pc["bits"]) == (1285, 32, 32, 32)
        variable = state(results, 6)
        current = state(results, 7)
        assert (variable["id"], variable["origin"], variable["size"], variable["alias"]) == (
            0, 1285, 32, "input")
        assert current["expression_id"] == 0 and current["concrete"] == "0x12345678"
        assert state(results, 8)["value"] == "0x12345678"
        assert state(results, 9) == [1285] and state(results, 11) == []
    else:
        raise AssertionError(name)


def observe_cases():
    inputs, observations, errors, operations, areas = [], [], Counter(), Counter(), Counter()
    cases = list(workloads())
    assert len(cases) == len({case["name"] for case in cases})
    for case in cases:
        request = compact({"ops": case["ops"]})
        first = scenario(request)
        for _ in range(RUNS - 1):
            assert scenario(request) == first, case["name"]
        rows = json.loads(first)
        check_case(case, rows, errors)
        inputs.append({"fn": "scenario", "args": [request]})
        observations.append({**case, "actual": rows})
        operations.update(op["op"] for op in case["ops"])
        areas[case["name"].split("-")[0]] += 1
    save_lines("inputs.jsonl", inputs)
    save_lines("observations.jsonl", observations)
    save("coverage.json", {"scenarios": len(cases), "operations_per_run": sum(operations.values()),
                            "identical_native_runs_per_scenario": RUNS,
                            "categories": dict(sorted(areas.items())),
                            "operations": dict(sorted(operations.items())),
                            "exact_native_errors": dict(sorted(errors.items()))})
    return cases, inputs, observations, errors, operations


def original_tests():
    sys.path.insert(0, str(ORIGINAL_MODULE))
    import triton
    assert Path(triton.__file__).resolve().parent == ORIGINAL_MODULE

    immutable_path = ORIGINAL / "src/testers/unittests/test_immutable_registers.py"
    spec = importlib.util.spec_from_file_location("_register_immutable_tests", immutable_path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    for _ in range(2):
        instance = module.TestImmutableAArch64Registers("test_immutable")
        instance.setUp()
        instance.test_immutable()

    symbolic_path = ORIGINAL / "src/testers/unittests/test_symbolic.py"
    tree = ast.parse(symbolic_path.read_text(encoding="utf-8"))
    cls = next(item for item in tree.body if isinstance(item, ast.ClassDef) and item.name == "TestSymbolic")
    method = next(item for item in cls.body if isinstance(item, ast.FunctionDef)
                  and item.name == "test_bind_expr_to_register")
    namespace = {}
    exec(compile(ast.Module(body=[method], type_ignores=[]), str(symbolic_path), "exec"), namespace)

    class RegisterView:
        def __init__(self, registers):
            self.registers = registers

        def __getattr__(self, name):
            return getattr(self.registers, "x0" if name == "rax" else name)

    class ContextView:
        def __init__(self, context):
            self.context = context
            self.registers = RegisterView(context.registers)

        def __getattr__(self, name):
            return getattr(self.context, name)

    for _ in range(2):
        context = triton.TritonContext()
        context.setArchitecture(triton.ARCH.AARCH64)
        instance = unittest.TestCase()
        instance.Triton = ContextView(context)
        instance.astCtxt = context.getAstContext()
        namespace["test_bind_expr_to_register"](instance)
    return {
        "runs_per_method": 2,
        "methods": [
            {"name": "TestImmutableAArch64Registers.test_immutable",
             "source": immutable_path.relative_to(ORIGINAL).as_posix(),
             "source_sha256": digest(immutable_path), "fixture": "pinned AArch64 Python module"},
            {"name": "TestSymbolic.test_bind_expr_to_register",
             "source": symbolic_path.relative_to(ORIGINAL).as_posix(),
             "source_sha256": digest(symbolic_path),
             "fixture": "AArch64 context, with the original rax operand mapped to x0; method body unchanged"},
        ],
    }


def main():
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    source_lock = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for relative, expected in source_lock.items():
        assert digest(ORIGINAL / relative) == expected, relative
    generated = HERE / "native-build/symbolic_register.cpp"
    spec = importlib.util.spec_from_file_location("_symbolic_register_generator", HERE / "generate_native.py")
    generator = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = generator
    spec.loader.exec_module(generator)
    assert generated.read_text(encoding="utf-8") == generator.generated_source()

    fingerprints = {}
    source_root = ORIGINAL / "src/libtriton"
    for row in _oracle.source_fingerprints.strip("|").split("|"):
        relative, expected = row.split("=")
        assert digest(source_root / relative) == expected, relative
        fingerprints[relative] = expected

    cases, inputs, observations, errors, operations = observe_cases()
    assert {"aarch64", "arm32"} == {case["architecture"] for case in cases}
    required = {
        "SymbolicEngine::symbolizeRegister(): This register is immutable",
        "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register.",
        "SymbolicEngine::assignSymbolicExpressionToRegister(): We can assign an expression only on parent registers.",
        "AArch64Cpu::getRegister(): Invalid register for this architecture.",
    }
    assert required <= set(errors), errors

    invalid = ("", "null", "[]", "{}", "{", '{"ops":null}', '{"ops":[0]}',
               compact({"ops": [{}]}))
    assert all(scenario(request) == '"invalid request"' for request in invalid)

    original = original_tests()
    retained = {}
    for unit in RETAINED:
        count = 0
        path = REPO / f"rust/{unit}-unit/cases.jsonl"
        for count, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            saved = json.loads(line)
            assert saved["fn"] == "scenario" and len(saved["args"]) == 1, (unit, count)
            assert scenario(saved["args"][0]) == saved["ok"], (unit, count)
        retained[unit] = count

    analyzer = json.loads(run(TOOL, "analyze", REPO / "rust/reference", "--lang", "python", "--json"))
    mapped = json.loads(run(TOOL, "map", REPO / "rust/reference", "--crates",
                            REPO / "rust", "--check", "--json"))
    assert len(mapped["ports"]) == 19 and not mapped["not_ported"]
    assert not any(row.get("changed_upstream") for row in mapped["ports"])
    save("analysis.json", analyzer)
    save("port-map.json", mapped)
    save("original-tests.json", original)
    map_text = run(TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check")
    (REPO / "rust/PORT_MAP.md").write_text(map_text.rstrip() + "\n", encoding="utf-8")

    validation = {
        "passed": True,
        "checkpoint": "Pinned SymbolicEngine register-state characterization revalidated after implementation",
        "oracle": {"commit": PIN, "source_lock_count": len(source_lock),
                   "native_source_fingerprints": fingerprints,
                   "native_dll_sha256": digest(HERE / "native-build/Release/triton.dll"),
                   "native_module_sha256": digest(HERE / "native-build/Release/_symbolic_register_oracle.pyd")},
        "native_scenarios": len(cases), "native_operations_per_run": sum(operations.values()),
        "identical_native_runs_per_scenario": RUNS,
        "exact_errors": dict(sorted(errors.items())), "invalid_transport_requests": len(invalid),
        "original_tests": original, "retained_native_replays": retained,
        "retained_native_total": sum(retained.values()),
        "analyzer": {"summary": analyzer["summary"], "start_here": analyzer["start_here"]},
        "port_map": {"ported_units": len(mapped["ports"]), "not_ported": [row["unit"] for row in mapped["not_ported"]]},
        "rust_implementation_started": True,
        "diff_bench_gate": "see rust/symbolic-register-unit/README.md",
    }
    save("validation.json", validation)
    print(json.dumps({"passed": True, "scenarios": len(cases),
                      "operations_per_run": sum(operations.values()),
                      "identical_native_runs_per_scenario": RUNS,
                      "errors": dict(sorted(errors.items())), "original_methods": len(original["methods"]),
                      "retained_cases": sum(retained.values()), "analysis_ports": len(mapped["ports"]),
                      "next_unit": None if not mapped["not_ported"] else mapped["not_ported"][0]["unit"]},
                     indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
