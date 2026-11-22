"""Record and audit native-only array-memory planning, without changing Rust."""

from collections import Counter
from hashlib import sha256
import importlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import unittest

from corpus import ARCHITECTURES, BASE, SIZES, workloads

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
REFERENCE = REPO / "rust/reference"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
SOURCES = (
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/includes/triton/symbolicEngine.hpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/ast/ast.cpp",
    "src/libtriton/ast/astContext.cpp",
    "src/libtriton/ast/representations/astSmtRepresentation.cpp",
    "src/libtriton/ast/representations/astPythonRepresentation.cpp",
    "src/libtriton/ast/representations/astPcodeRepresentation.cpp",
    "src/libtriton/arch/memoryAccess.cpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
    "src/libtriton/includes/triton/modesEnums.hpp",
    "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
    "src/testers/unittests/test_symbolic_array.py",
    "src/testers/unittests/test_symbolic.py",
)
sys.path.insert(0, str(REFERENCE))


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def save_lines(name, rows):
    text = "".join(compact(row) + "\n" for row in rows)
    path = HERE / name
    if path.exists():
        assert path.read_text(encoding="utf-8") == text, f"Native evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8")


def run(*args):
    result = subprocess.run(args, cwd=REPO, capture_output=True, encoding="utf-8", timeout=300)
    assert result.returncode == 0, (args, result.stdout, result.stderr)
    return result.stdout


def assert_contract(case, rows):
    """Independent values, ownership, shape and failure-state assertions."""
    name = case["name"]
    count = 0

    def check(condition):
        nonlocal count
        assert condition, (case["arch"], name, rows)
        count += 1

    def at(index):
        return rows[index]["ok"]

    if case["area"] not in {"errors", "mode-transitions"}:
        check(all(set(row) == {"ok"} for row in rows))
    if name == "lazy-array-and-concrete-before-mode":
        check(at(1) == at(3) == [])
        check(at(4)["value"] == "0x0" and at(5) == [0] and at(6) == "0x2211")
        check(at(7) == [] and at(9)["value"] == "0x2211")
        check(at(4) == at(10) == at(15))
        check(at(11) == [0, 1, 2] and at(13) == "0x0" and at(14) == [0, 1, 2, 3])
    elif case["area"] == "all-widths":
        action, size, _, optimized = name.split("-")
        size = int(size)
        start = 6 if action == "write" else 7
        value = int.from_bytes(bytes(range(1, size + 1)), "little")
        check(at(start)["value"] == at(start + 2) == hex(value))
        check(at(start)["width"] == size * 8 and not at(start)["array"])
        check(at(start + 1) == bytes(range(1, size + 1)).hex())
        check(at(start + 3) == (action == "symbolize"))
        mapping = at(start + 4)
        check(len(mapping) == (0 if action == "write" else size))
        if mapping:
            check([addr for addr, _ in mapping] == list(range(BASE, BASE + size)))
            first = size + 1 if action == "symbolize" else 2
            check([expr["id"] for _, expr in mapping] == list(reversed(range(first, first + size))))
            check(all(expr["ast"]["array"] and expr["ast"]["width"] == 0
                      and expr["ast"]["kind"] == 269 and expr["kind"] == 0
                      and expr["origin"] == [addr, 1] and expr["comment"] == "Byte reference"
                      for addr, expr in mapping))
        check(at(start + 7) == [])
        check(at(start + 8)["value"] == at(start + 9)["value"] == hex(value))
        check(at(start + 11)["value"] == "0x0")
    elif name == "symbolic-overwrite-and-kept-read":
        check(at(5) == at(6) == at(7)["value"] == "0xabcd")
        check(at(10) == "0x55cd" and at(11) == at(12)["value"] == "0x5566")
        check(at(15) == "0x99cd" and at(16)["value"] == "0x5566")
        check([addr for addr, _ in at(13)] == [BASE + 1])
    elif name == "concrete-clear-is-not-concretize":
        check(at(4) is False and at(5) == "0x0" and at(6) == "0x1234")
        check(at(8) == "0x1200" and at(10) is True)
    elif name == "old-aligned-cache-survives-array-write":
        check([at(i) for i in (3, 6, 9, 11, 14, 16)] == [
            "0x1234", "0x9988", "0x1234", "0x9988", "0x9988", "0x9988"])
        check(at(7) == [])
    elif name.startswith("bitvector-array-bitvector-"):
        check(at(5) == "0x0" and at(6) is True and at(9) == "0xab00")
        check(at(12)["width"] == 8 and at(13)["array"] and at(13)["width"] == 0)
        check(rows[15] == {"error": "ConcatNode::init(): Cannot take an array as argument."})
        check(at(17) == "0xab34" and at(19) == "0x0")
    elif case["area"] == "address-width":
        address = case["ops"][1]["addr"]
        alias = case["arch"] == "arm32" or address < 1 << 32
        check(at(2)["value"] == "0x12345678" and at(3) == "78563412")
        check(at(4) == ("0x12345678" if alias else "0x0"))
        check(at(8) == "0xaabbccdd" and at(9) == ("0xaabbccdd" if alias else "0x0"))
        check([a for a, _ in at(10)] == sorted((address + i) % (1 << 64) for i in range(4)))
    elif case["area"] == "errors":
        prefix = "Arm32Cpu" if case["arch"] == "arm32" else "AArch64Cpu"
        check({i: row["error"] for i, row in enumerate(rows) if "error" in row} == {
            3: "SymbolicEngine::assignSymbolicExpressionToMemory(): The size of the symbolic expression is not equal to the memory access.",
            7: "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable.",
            9: f"{prefix}::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access.",
            12: "MemoryAccess::MemoryAccess(): size cannot be zero.",
            13: "MemoryAccess::MemoryAccess(): size must be aligned.",
            15: "SymbolicEngine::assignSymbolicExpressionToMemory(): The size of the symbolic expression is not equal to the memory access.",
            17: "BvNode::init(): Size cannot be equal to zero.",
            18: "BvNode::init(): Size cannot be greater than triton::bitsize::max_supported.",
        })
        check(at(4) == [0] and at(5) == [])
        check(at(8) == at(11) == at(19) == "0x0" and at(10) == at(20))
        check(at(14) == at(10)[0][1] and at(16) == [0, 1, 2])
    elif name == "long-store-history":
        check(at(129)["value"] == "0x7d7c7b7a797f7e")
        check(at(130) == list(range(129)) and at(131) == [])
        check(at(133)["value"] == "0x0")
    return count


def original_methods(triton):
    counts = {}
    for filename, classname, methods, field in (
        ("test_symbolic_array.py", "TestSymbolicArray", ("test_8",), "ctx"),
        ("test_symbolic.py", "TestSymbolic", ("test_bind_expr_to_memory", "test_bind_expr_to_multi_memory"), "Triton"),
    ):
        path = ORIGINAL / "src/testers/unittests" / filename
        spec = importlib.util.spec_from_file_location("_array_original_" + classname, path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        base = getattr(module, classname)

        class ArmFixture(base):
            def setUp(self):
                ctx = triton.TritonContext(self.architecture)
                for mode in (triton.MODE.MEMORY_ARRAY, triton.MODE.SYMBOLIZE_LOAD, triton.MODE.SYMBOLIZE_STORE):
                    ctx.setMode(mode, True)
                setattr(self, field, ctx)
                self.astCtxt = ctx.getAstContext()

        for architecture in (triton.ARCH.ARM32, triton.ARCH.AARCH64):
            for name in methods:
                for _ in range(2):
                    instance = ArmFixture(name)
                    instance.architecture = architecture
                    result = instance.run(unittest.TestResult())
                    assert result.wasSuccessful() and result.testsRun == 1, (name, result.errors, result.failures)
        counts[filename] = {"methods": list(methods), "source_sha256": digest(path)}
    return {"files": counts, "architectures": list(ARCHITECTURES), "runs_per_method_per_architecture": 2,
            "fixture_changes": "ARM architecture; array/load/store modes enabled; method bodies unchanged",
            "excluded": "test_symbolic_array test_1..7,9,10 require x86 instruction execution and/or a solver"}


def replay(unit):
    scenario = importlib.import_module(unit.replace("-", "_")).scenario
    count = 0
    lines = (REPO / f"rust/{unit}-unit/cases.jsonl").read_text(encoding="utf-8").split("\n")
    for count, line in enumerate((line for line in lines if line), 1):
        saved = json.loads(line)
        assert saved["fn"] == "scenario" and scenario(*saved["args"]) == saved["ok"], (unit, count)
    return count


def main():
    from symbolic_array_memory import scenario, triton

    initial_status = run("git", "-C", str(ORIGINAL), "status", "--porcelain=v1")
    assert run("git", "-C", str(ORIGINAL), "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", str(ORIGINAL), "status", "--porcelain=v1", "-uno")
    source_lock = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    assert all(digest(ORIGINAL / path) == expected for path, expected in source_lock.items())
    source_hashes = {path: digest(ORIGINAL / path) for path in SOURCES}
    save("source-inventory.json", {"commit": PIN, "sha256": source_hashes})

    inputs, observed = [], []
    operations, areas, errors, architecture_counts = Counter(), Counter(), Counter(), Counter()
    assertions = 0
    for case in workloads():
        request = compact({"arch": case["arch"], "ops": case["ops"]})
        assert len(case["ops"]) <= 256
        first = scenario(request)
        for _ in range(RUNS - 1):
            assert scenario(request) == first, (case["arch"], case["name"])
        rows = json.loads(first)
        assert isinstance(rows, list) and len(rows) == len(case["ops"]), case
        assertions += assert_contract(case, rows)
        inputs.append({"fn": "scenario", "args": [request]})
        observed.append({**case, "actual": rows})
        operations.update(op["op"] for op in case["ops"])
        errors.update(row["error"] for row in rows if "error" in row)
        areas[case["area"]] += 1
        architecture_counts[case["arch"]] += 1
    assert len(inputs) == len({(row["arch"], row["name"]) for row in observed})
    invalid = ("", "null", "[]", "{}", '{"arch":"x86","ops":[]}',
               '{"arch":"arm32","ops":[0]}', '{"arch":"arm32","ops":[{"op":"unknown"}]}',
               compact({"arch": "arm32", "ops": [{"op": "mode", "name": "TAINT_THROUGH_POINTERS", "enable": True}]}))
    assert all(scenario(request) == '"invalid request"' for request in invalid)
    inputs.extend({"fn": "scenario", "args": [request]} for request in invalid)
    tests = original_methods(triton)

    tool = shutil.which("rust-anything")
    assert tool, "rust-anything must be available on PATH"
    mapped = json.loads(run(tool, "map", str(REFERENCE), "--crates", str(REPO / "rust"), "--check", "--json"))
    analysis = json.loads(run(tool, "analyze", str(REFERENCE), "--lang", "python", "--json"))
    candidate = next(unit for unit in analysis["units"] if unit["id"] == "symbolic_array_memory.py")
    assert len(mapped["ports"]) == 20 and not any(row.get("changed_upstream") for row in mapped["ports"])
    assert [row["unit"] for row in mapped["not_ported"]] == ["symbolic_array_memory.py"]
    assert candidate["bridge"] == "pyo3" and candidate["bridgeable"] == 1
    retained = {}
    for row in mapped["ports"]:
        unit = row["unit"].removesuffix(".py").replace("_", "-")
        retained[unit] = int(run(sys.executable, str(__file__), "--replay", unit))
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    assert all(digest(REPO / path) == expected for path, expected in baseline.items())
    assert initial_status == run("git", "-C", str(ORIGINAL), "status", "--porcelain=v1")
    assert all(digest(ORIGINAL / path) == expected for path, expected in source_hashes.items())

    save_lines("inputs.jsonl", inputs)
    save_lines("observations.jsonl", observed)
    save("analysis.json", analysis)
    save("port-map.json", mapped)
    (REPO / "rust/PORT_MAP.md").write_text(
        run(tool, "map", str(REFERENCE), "--crates", str(REPO / "rust"), "--check").rstrip() + "\n", encoding="utf-8")
    report = {
        "passed": True, "checkpoint": "ADR-037 fixed-address MEMORY_ARRAY native planning; implementation approval pending",
        "rust_implementation_started": False,
        "oracle": {"commit": PIN, "tracked_worktree_clean": True,
                   "preexisting_untracked_files_preserved": bool(initial_status),
                   "pyd_sha256": digest(Path(triton.__file__)), "prior_source_lock_count": len(source_lock),
                   "selected_source_count": len(source_hashes)},
        "scenarios": len(observed), "scenarios_by_architecture": dict(architecture_counts),
        "areas": dict(sorted(areas.items())), "identical_native_runs_per_scenario": RUNS,
        "operations_per_run": sum(operations.values()), "independent_assertions_per_run": assertions,
        "operations": dict(sorted(operations.items())), "access_sizes_bytes": list(SIZES),
        "exact_errors": dict(sorted(errors.items())), "invalid_transport_requests": len(invalid),
        "original_tests": tests, "prior_native_replays": retained,
        "prior_native_replay_total": sum(retained.values()), "prior_artifacts_preserved": len(baseline),
        "ported_adapters": len(mapped["ports"]), "unported_adapter": candidate["id"],
        "artifacts_sha256": {name: digest(HERE / name) for name in (
            "inputs.jsonl", "observations.jsonl", "analysis.json", "port-map.json", "baseline.json", "source-inventory.json",
            "prepare.py", "corpus.py", "verify.py", "README.md")},
        "planning_document_sha256": {str(path.relative_to(REPO)).replace("\\", "/"): digest(path) for path in (
            REPO / "rust/reference/symbolic_array_memory.py", REPO / "rust/symbolic-array-memory-plan.md",
            REPO / "rust/research/symbolic-array-memory-contracts.md", REPO / "rust/DECISIONS.md",
            REPO / "rust/MAP.md", REPO / "rust/HANDOFF.md", REPO / "rust/PORT_MAP.md")},
    }
    save("validation.json", report)
    print(json.dumps({key: report[key] for key in (
        "passed", "scenarios", "operations_per_run", "independent_assertions_per_run",
        "identical_native_runs_per_scenario", "prior_native_replay_total", "prior_artifacts_preserved",
        "unported_adapter")}, indent=2))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--replay":
        print(replay(sys.argv[2]))
    else:
        main()
