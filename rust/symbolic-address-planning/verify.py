"""Record and audit the bounded ARM effective-address planning checkpoint."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from corpus import implementation_workloads, workloads
import observe

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
SOURCES = (
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/includes/triton/symbolicEngine.hpp",
    "src/libtriton/arch/memoryAccess.cpp",
    "src/libtriton/arch/irBuilder.cpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/arch/arm/arm32/arm32Semantics.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
    "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
    "src/libtriton/bindings/python/objects/pyMemoryAccess.cpp",
    "src/testers/unittests/test_memory.py",
    "src/testers/unittests/test_only_symbolized_mode.py",
)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def save(name, value):
    path = HERE / name
    text = json.dumps(value, ensure_ascii=False, indent=2) + "\n"
    path.write_text(text, encoding="utf-8")


def save_lines(name, rows):
    text = "".join(compact(row) + "\n" for row in rows)
    path = HERE / name
    if path.exists():
        assert path.read_text(encoding="utf-8") == text, f"Native evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8")


def assert_contract(case, rows):
    assert len(rows) == len(case["ops"]), case["name"]
    assert all(set(row) == {"ok"} or set(row) == {"error"} for row in rows), case["name"]
    errors = [row["error"] for row in rows if "error" in row]
    if case["name"] == "malformed-effective-addresses":
        cpu = "Arm32Cpu" if case["arch"] == "arm32" else "AArch64Cpu"
        assert errors == [
            "MemoryAccess::MemoryAccess(): size cannot be zero.",
            "MemoryAccess::MemoryAccess(): size must be aligned.",
            f"{cpu}::getRegister(): Invalid register for this architecture.",
            f"{cpu}::disassembly(): Failed to disassemble the given code.",
        ]
    else:
        assert not errors, (case["name"], errors)
    if case["name"] == "lea-base-index-concrete":
        state = rows[3]["ok"]
        assert state["lea"]["value"] == "0x1070"
        assert state["lea"]["symbolized"] is False
        assert state["address"] == "0x1070"
    elif case["name"] == "lea-symbolic-index-and-live-variable":
        first, after, refreshed = rows[6]["ok"], rows[8]["ok"], rows[10]["ok"]
        assert first["lea"]["symbolized"] and after["lea"]["value"] == "0x1073"
        assert refreshed["lea"]["value"] == "0x1073"
    elif case["name"].startswith("array-"):
        processed = rows[7]["ok"]
        assert processed["disassembly"].split()[0] in {"ldr", "str"}
        assert processed["operands"][1]["memory"]["lea"]["symbolized"] is True
        assert len(processed["reads"]) >= 2
    elif case["name"] == "concrete-index-only-symbolized-filter":
        assert rows[3]["ok"]["reads"] == []
        reads = rows[6]["ok"]["reads"]
        assert len(reads) == 1 and reads[0][0]["name"] in {"r1", "x1"}
    elif case["name"] == "symbolic-base-load-default-memory-model":
        assert rows[3]["ok"]["operands"][1]["memory"]["lea"]["symbolized"] is True
    elif case["name"] == "post-index-writeback":
        processed = rows[2]["ok"]
        assert processed["writeback"] is True
        assert rows[3]["ok"] in {"0x1004", "0x1008"}
    elif case["name"] == "extended-or-negative-index":
        processed = rows[2]["ok"]
        assert processed["disassembly"].split()[0] == "ldr"
        expected = "0xff0" if case["arch"] == "arm32" else "0x1004"
        assert processed["operands"][1]["memory"]["lea"]["value"] == expected


def assert_implementation_contract(case, rows):
    assert all(set(row) == {"ok"} for row in rows), (case["name"], rows)
    if case["name"] == "lea-concrete-base-index":
        state = rows[-1]["ok"]
        assert state["lea"]["value"] == "0x1070"
        assert state["lea"]["width"] == (32 if case["arch"] == "arm32" else 64)
        assert not state["lea"]["symbolized"]
    elif case["name"] == "lea-symbolic-registers-are-live":
        initial, updated = rows[6]["ok"], rows[8]["ok"]
        assert initial["lea"]["symbolized"] and initial["lea"]["value"] == "0x1070"
        assert updated["lea"]["symbolized"] and updated["lea"]["value"] == "0x1073"
    else:
        state = rows[-1]["ok"]
        assert state["text"].startswith("(concat (select ") and state["width"] == (
            32 if case["arch"] == "arm32" else 64)
        if case["name"] == "array-read-symbolic-index":
            assert state["symbolized"] and "(bvadd " in state["text"]
            assert "ref!0" in state["text"] and "ref!1" in state["text"]
        else:
            assert not state["symbolized"] and "(_ bv4211 " in state["text"]


def main():
    assert ORIGINAL.joinpath(".git").exists()
    commit = subprocess.run(("git", "-C", str(ORIGINAL), "rev-parse", "HEAD"),
                            capture_output=True, text=True, check=True).stdout.strip()
    tracked_status = subprocess.run(("git", "-C", str(ORIGINAL), "status", "--porcelain=v1", "-uno"),
                                    capture_output=True, text=True, check=True).stdout
    full_status = subprocess.run(("git", "-C", str(ORIGINAL), "status", "--porcelain=v1"),
                                 capture_output=True, text=True, check=True).stdout
    assert commit == PIN and not tracked_status
    assert full_status == "?? doc/triton-aarch64-learning.html\n", full_status
    assert digest(observe.PICKLE) == observe.PICKLE_SHA256

    operations = Counter()
    architectures = Counter()
    observations = []
    inputs = []
    for case in workloads():
        request = compact({"arch": case["arch"], "ops": case["ops"]})
        first = observe.scenario(request)
        for _ in range(RUNS - 1):
            assert observe.scenario(request) == first, case["name"]
        rows = json.loads(first)
        assert_contract(case, rows)
        observations.append({**case, "actual": rows})
        inputs.append({"fn": "scenario", "args": [request]})
        operations.update(op["op"] for op in case["ops"])
        architectures[case["arch"]] += 1

    invalid = ("", "null", "[]", "{}", '{"arch":"x86","ops":[]}',
               '{"arch":"arm32","ops":[0]}')
    assert all(observe.scenario(request) == '"invalid request"' for request in invalid)
    inputs.extend({"fn": "scenario", "args": [request]} for request in invalid)

    bridge_inputs, bridge_observations = [], []
    bridge_operations = Counter()
    bridge_architectures = Counter()
    for case in implementation_workloads():
        request = compact({"arch": case["arch"], "ops": case["ops"]})
        first = observe.scenario(request)
        for _ in range(RUNS - 1):
            assert observe.scenario(request) == first, case["name"]
        rows = json.loads(first)
        assert_implementation_contract(case, rows)
        bridge_inputs.append({"fn": "scenario", "args": [request]})
        bridge_observations.append({**case, "actual": rows})
        bridge_operations.update(op["op"] for op in case["ops"])
        bridge_architectures[case["arch"]] += 1

    source_hashes = {source: digest(ORIGINAL / source) for source in SOURCES}
    save_lines("inputs.jsonl", inputs)
    save_lines("observations.jsonl", observations)
    save_lines("bridge-inputs.jsonl", bridge_inputs)
    save_lines("bridge-observations.jsonl", bridge_observations)
    source_inventory = {"commit": PIN, "sources": source_hashes,
                        "pyd_sha256": observe.PICKLE_SHA256}
    source_inventory_path = HERE / "source-inventory.json"
    if source_inventory_path.exists():
        assert json.loads(source_inventory_path.read_text(encoding="utf-8")) == source_inventory
    else:
        save("source-inventory.json", source_inventory)
    report = {
        "passed": True,
        "checkpoint": "ARM effective-address and symbolic-index planning",
        "oracle": {"commit": PIN, "pyd_sha256": observe.PICKLE_SHA256,
                    "tracked_worktree_clean": not tracked_status,
                    "preserved_untracked_status": full_status,
                    "source_count": len(SOURCES), "source_sha256": source_hashes},
        "scenarios": len(observations), "scenarios_by_architecture": dict(architectures),
        "identical_native_runs_per_scenario": RUNS,
        "operations_per_run": sum(operations.values()),
        "operations": dict(sorted(operations.items())),
        "invalid_transport_requests": len(invalid),
        "implementation_scope": {
            "scenarios": len(bridge_observations),
            "scenarios_by_architecture": dict(bridge_architectures),
            "operations_per_run": sum(bridge_operations.values()),
            "inputs": "bridge-inputs.jsonl",
            "scope": "MemoryAccess LEA construction and SYMBOLIZE_LOAD array reads only",
        },
        "original_tests": {
            "attempted": ["test_memory.TestMemory.test_initLeaAst",
                           "test_only_symbolized_mode.TestOnlySymbolizedMode.test_8"],
            "status": "not runnable in this native artifact",
            "reason": "both original fixtures initialize X86_64; the pinned oracle was built without Capstone and fails in setArchitecture before the test body",
            "replacement": "independent ARM32/AArch64 public-API observations and contract assertions in this corpus",
        },
        "scope": ["MemoryAccess::initLeaAst", "ARM symbolic base/index effective addresses",
                   "SYMBOLIZE_LOAD array indexing"],
        "excluded": ["full ARM instruction dispatch", "symbolic branch/path semantics",
                     "decoded shifts/extensions", "SYMBOLIZE_STORE", "writeback",
                     "implicit instruction effects", "engine copy/removal",
                     "taint/callbacks", "solver/LLVM"],
        "rust_implementation_started": False,
    }
    save("validation.json", report)
    print(json.dumps({key: report[key] for key in (
        "passed", "scenarios", "operations_per_run", "identical_native_runs_per_scenario",
        "invalid_transport_requests", "rust_implementation_started")}, indent=2))


if __name__ == "__main__":
    main()

