"""Verify the native-only byte-memory planning checkpoint."""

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

from corpus import ARCHITECTURES, SIZES, workloads

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
REFERENCE = REPO / "rust/reference"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
RETAINED = ("ast-foundation", "symbolic-registry", "symbolic-register")
MEMORY_SOURCES = (
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/includes/triton/symbolicEngine.hpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/arch/memoryAccess.cpp",
    "src/libtriton/includes/triton/cpuSize.hpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
    "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
    "src/testers/unittests/test_symbolic.py",
)
sys.path.insert(0, str(REFERENCE))


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n",
                             encoding="utf-8")


def save_lines(name, rows):
    (HERE / name).write_text("".join(compact(row) + "\n" for row in rows), encoding="utf-8")


def run(*args):
    return subprocess.run(args, cwd=REPO, check=True, capture_output=True,
                          encoding="utf-8", timeout=120).stdout


def assert_contract(case, rows):
    name = case["name"]
    if name != "width-errors-preserve-state":
        assert all(set(row) == {"ok"} for row in rows), (case, rows)

    def at(index):
        return rows[index]["ok"]

    if name == "mixed-and-kept-ast":
        assert (at(0)["value"], at(1), at(3)["value"]) == ("0x0", False, "0x3322")
        assert at(3)["alias"] == "memory_值" and at(3)["kind"] == 0
        assert [at(i) for i in (7, 8, 10, 11, 15, 17)] == [
            "0x44000011", "0x44332211", "11badc44", "0x44dcba11", "0x4456ba11", "0x4456ba11"]
        assert at(12) == at(18) and at(18)["value"] == "0x44dcba11"
        assert at(19) == [] and at(21) == [0, 1]
    elif name == "assignment-and-retained-byte":
        assert at(0) == at(2) and at(3) == "3412" and not at(4)
        assert at(8) == "0x1234" and at(10) == "0xaa" and at(11) == "0x1234"
        assert at(13)["value"] == "0x1299" and at(14)["ast"]["value"] == "0xaa"
    elif name == "assignment-from-symbolic-read":
        assert (at(7), at(8), at(10), at(11), at(13)) == ("0x2", True, "0xab", "0x2", "0xab")
        assert len(at(14)) == 1 and at(14)[0][1]["ast"]["symbolized"]
    elif name.startswith(("assign-", "symbolize-")):
        action, size, _, aligned = name.split("-")
        size, aligned = int(size), aligned == "True"
        assert at(4)["width"] == size * 8 and at(6) == (action == "symbolize")
        addresses = [address for address, _ in at(7)]
        assert addresses == list(range(addresses[0], addresses[0] + size))
        ids = [expr["id"] for _, expr in at(7)]
        offset = int(action == "assign" or aligned)
        assert ids == list(reversed(range(offset, offset + size)))
        for address, expr in at(7):
            assert (expr["kind"], expr["origin"], expr["comment"], expr["ast"]["width"]) == (
                0, [address, 1], "Byte reference", 8)
        assert at(11) == [] and not at(12)["symbolized"] and at(13) == at(8)
        assert at(12)["value"] == at(4)["value"] == hex(int.from_bytes(bytes.fromhex(at(5)), "little"))
        if aligned and action == "symbolize":
            assert at(4)["text"] == "SymVar_0"
    elif name == "aligned-source-replacement-and-overlap":
        assert [at(i) for i in (5, 6, 7, 9, 11, 13)] == [
            "0xabcdef00", "0x5678", "0x12345678", "0x12345678", "0xabcdef00", "0x12555678"]
    elif name == "only-symbolized-and-cache-mode-changes":
        assert not at(5) and len(at(6)) == 2
        assert at(4)["text"].startswith("(concat ref!")
        assert at(8) == at(13) and at(8)["text"] == "SymVar_0"
        assert not at(11)["symbolized"] and not at(15)["symbolized"]
    elif name == "wrapped-addresses-and-cache":
        assert [address for address, _ in at(3)] == [0, 1, (1 << 64) - 2, (1 << 64) - 1]
        assert (at(4), at(5), at(6), at(8)["value"], at(11)) == (
            "44332211", "0x11223344", True, "0x11993344", "44339911")
    elif name == "width-errors-preserve-state":
        prefix = "Arm32Cpu" if case["arch"] == "arm32" else "AArch64Cpu"
        assert {i: row["error"] for i, row in enumerate(rows) if "error" in row} == {
            1: "SymbolicEngine::assignSymbolicExpressionToMemory(): The size of the symbolic expression is not equal to the memory access.",
            4: "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable.",
            8: f"{prefix}::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access.",
            10: "MemoryAccess::MemoryAccess(): size cannot be zero.",
            11: "MemoryAccess::MemoryAccess(): size must be aligned.",
        }
        assert at(2) == [] and at(5) == at(6) == "0x0" and at(7) == at(9)
        assert at(13) == "0xff" and at(14) == [0, 1]
    elif name.startswith("overlap-"):
        start, size = case["ops"][1]["addr"], case["ops"][1]["size"]
        new_addr = case["ops"][3]["addr"]
        new_bytes = {new_addr: 0xDA, (new_addr + 1) % (1 << 64): 0xBC}
        expected = hex(int.from_bytes(bytes(new_bytes.get((start + i) % (1 << 64), 0)
                                            for i in range(size)), "little"))
        assert at(2)["value"] == "0x0" and at(5)["value"] == at(7)["value"] == expected
        assert at(8) == any((start + i) % (1 << 64) not in new_bytes for i in range(size))


def original_methods(triton):
    path = ORIGINAL / "src/testers/unittests/test_symbolic.py"
    spec = importlib.util.spec_from_file_location("_memory_original_tests", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)

    class ArmFixture(module.TestSymbolic):
        def setUp(self):
            self.Triton = triton.TritonContext(self.architecture)
            self.astCtxt = self.Triton.getAstContext()

    methods = ("test_bind_expr_to_memory", "test_bind_expr_to_multi_memory")
    for architecture in (triton.ARCH.ARM32, triton.ARCH.AARCH64):
        for name in methods:
            for _ in range(2):
                instance = ArmFixture(name)
                instance.architecture = architecture
                result = instance.run(unittest.TestResult())
                assert result.wasSuccessful() and result.testsRun == 1, (result.errors, result.failures)
    return {"methods": list(methods), "architectures": list(ARCHITECTURES),
            "runs_per_method_per_architecture": 2, "source_sha256": digest(path)}


def replay_retained(unit):
    scenario = importlib.import_module(unit.replace("-", "_")).scenario
    cases = REPO / f"rust/{unit}-unit/cases.jsonl"
    count = 0
    for count, line in enumerate(cases.read_text(encoding="utf-8").splitlines(), 1):
        saved = json.loads(line)
        assert saved["fn"] == "scenario" and scenario(*saved["args"]) == saved["ok"], (unit, count)
    return count


def main():
    from symbolic_memory import scenario, triton

    initial_status = run("git", "-C", ORIGINAL, "status", "--porcelain=v1")
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    source_lock = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    assert all(digest(ORIGINAL / path) == expected for path, expected in source_lock.items())
    native_hashes = {path: digest(ORIGINAL / path) for path in MEMORY_SOURCES}

    inputs, observed, operations, errors, architecture_counts = [], [], Counter(), Counter(), Counter()
    for case in workloads():
        request = compact({"arch": case["arch"], "ops": case["ops"]})
        first = scenario(request)
        for _ in range(RUNS - 1):
            assert scenario(request) == first, case["name"]
        rows = json.loads(first)
        assert isinstance(rows, list) and len(rows) == len(case["ops"]), case
        assert_contract(case, rows)
        inputs.append({"fn": "scenario", "args": [request]})
        observed.append({**case, "actual": rows})
        operations.update(op["op"] for op in case["ops"])
        errors.update(row["error"] for row in rows if "error" in row)
        architecture_counts[case["arch"]] += 1
    assert len(inputs) == len({(row["arch"], row["name"]) for row in observed})
    invalid = ("", "null", "[]", "{}", '{"arch":"x86","ops":[]}',
               '{"arch":"arm32","ops":[0]}', '{"arch":"arm32","ops":[{"op":"unknown"}]}')
    assert all(scenario(request) == '"invalid request"' for request in invalid)
    inputs.extend({"fn": "scenario", "args": [request]} for request in invalid)
    tests = original_methods(triton)

    retained = {unit: int(run(sys.executable, __file__, "--replay", unit)) for unit in RETAINED}
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    assert all(digest(REPO / path) == expected for path, expected in baseline.items())
    assert initial_status == run("git", "-C", ORIGINAL, "status", "--porcelain=v1")

    tool = shutil.which("rust-anything")
    assert tool, "rust-anything must be available on PATH"
    mapped = json.loads(run(tool, "map", REFERENCE, "--crates", REPO / "rust", "--check", "--json"))
    analysis = json.loads(run(tool, "analyze", REFERENCE, "--lang", "python", "--json"))
    candidate = next(unit for unit in analysis["units"] if unit["id"] == "symbolic_memory.py")
    assert len(mapped["ports"]) == 19 and not any(row.get("changed_upstream") for row in mapped["ports"])
    assert [row["unit"] for row in mapped["not_ported"]] == ["symbolic_memory.py"]
    assert candidate["bridge"] == "pyo3" and candidate["bridgeable"] == 1

    save_lines("inputs.jsonl", inputs)
    save_lines("observations.jsonl", observed)
    save("analysis.json", analysis)
    save("port-map.json", mapped)
    (REPO / "rust/PORT_MAP.md").write_text(
        run(tool, "map", REFERENCE, "--crates", REPO / "rust", "--check").rstrip() + "\n",
        encoding="utf-8")
    report = {
        "passed": True, "checkpoint": "ARM byte-backed symbolic memory planning",
        "oracle": {"commit": PIN, "tracked_worktree_clean": True,
                   "preexisting_untracked_files_preserved": bool(initial_status),
                   "pyd_sha256": digest(Path(triton.__file__)), "prior_source_lock_count": len(source_lock),
                   "selected_source_sha256": native_hashes},
        "scenarios": len(observed), "scenarios_by_architecture": dict(architecture_counts),
        "identical_native_runs_per_scenario": RUNS, "operations_per_run": sum(operations.values()),
        "operations": dict(sorted(operations.items())), "access_sizes_bytes": list(SIZES),
        "exact_errors": dict(sorted(errors.items())), "invalid_transport_requests": len(invalid),
        "original_tests": tests, "prior_native_replays": retained,
        "prior_native_replay_total": sum(retained.values()), "prior_artifacts_preserved": len(baseline),
        "ported_adapters": len(mapped["ports"]), "unported_adapter": candidate["id"],
        "rust_implementation_started": False,
    }
    save("validation.json", report)
    print(json.dumps({key: report[key] for key in (
        "passed", "scenarios", "operations_per_run", "identical_native_runs_per_scenario",
        "prior_native_replay_total", "prior_artifacts_preserved", "unported_adapter")}, indent=2))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--replay":
        print(replay_retained(sys.argv[2]))
    else:
        main()
