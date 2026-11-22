"""Verify the bounded native copy contract and preserve the ADR-049 workspace."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from corpus import invalid_requests, workloads

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ORIGINAL = ROOT.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
DLL = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
RUNS = 10
SOURCES = (
    "src/libtriton/engines/taint/taintEngine.cpp",
    "src/libtriton/includes/triton/taintEngine.hpp",
    "src/libtriton/includes/triton/cpuInterface.hpp",
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/engines/symbolic/symbolicExpression.cpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
    "src/libtriton/modes/modes.cpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/callbacks/callbacks.cpp",
    "src/libtriton/includes/triton/callbacks.hpp",
    "src/testers/unittests/test_taint.py",
)

sys.path.insert(0, str(HERE / "adapter"))
from taint_engine_copy import scenario


def run(*args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=300)
    if result.returncode:
        raise RuntimeError(f"{args!r}: {result.returncode}\n{(result.stdout + result.stderr)[-5000:]}")
    return result.stdout


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def freeze(name, data, lines=False):
    text = "".join(compact(row) + "\n" for row in data) if lines else json.dumps(data, indent=2) + "\n"
    path = HERE / name
    if path.exists():
        assert path.read_text(encoding="utf-8") == text, f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def preserved(baseline):
    assert run("git", "-C", ORIGINAL, "status", "--porcelain=v1") == baseline["native_status"]
    for name, value in baseline["files"].items():
        original = HERE / "before" / name if name in baseline["approved_paths"] else ROOT / name
        assert digest(original) == value, f"Preexisting artifact changed: {name}"


def assert_contract(req, rows):
    checks = 0

    def check(condition):
        nonlocal checks
        assert condition, (req, rows)
        checks += 1

    check(isinstance(rows, list))
    by_step = {row["step"]: row for row in rows}
    check(len(by_step) == len(rows))
    initial = by_step["before"]
    copied = by_step["after_copy"]
    local = by_step["independent_sets"]
    final = by_step["after_propagation"]
    arch, action, seed = (req[key] for key in ("arch", "action", "seed"))
    base_id = 1285 if arch == "arm32" else 288
    target_arch = ("aarch64" if arch == "arm32" else "arm32") if action == "assign-cross" else arch
    target_id = 1285 if target_arch == "arm32" else 288
    address = (1 << 64) - 1 if req["wrapping"] else 0x1000
    registers = {base_id + i for i in range(2) if seed & (1 << i)}
    memory = {(address + 2 * i) % (1 << 64) for i in range(2) if seed & (1 << i)}
    assigned = action in ("assign", "assign-cross")
    owner = "target" if assigned else "source"

    def state(value, regs, mem, cpu_arch, cpu_owner, foreign=False):
        check(value["registers"] == sorted(regs))
        check(value["memory"] == sorted(mem))
        if foreign and regs:
            prefix = "Arm32Cpu" if cpu_arch == "arm32" else "AArch64Cpu"
            check(value["cpu_error"] == f"{prefix}::getRegister(): Invalid register for this architecture.")
            check(value["cpu_registers"] is None)
        else:
            check(value["cpu_error"] is None)
            first = 1285 if cpu_arch == "arm32" else 288
            prefix = "r" if cpu_arch == "arm32" else "x"
            check(value["cpu_registers"] == [[reg, prefix + str(reg - first), cpu_owner] for reg in sorted(regs)])

    check(initial["result"] is None)
    state(initial["source"], registers, memory, arch, "source")
    state(initial["target"], {target_id + 2}, {0x1001, 0x4000}, target_arch, "target")
    state(copied["result"], registers, memory, target_arch if assigned else arch, owner,
          action == "assign-cross")
    check(copied["source"] == (None if action == "source-destroyed" else initial["source"]))
    check(copied["target"] == (copied["result"] if assigned else initial["target"]))
    check(by_step["mode_alias"]["queries"] == [False, True, False])

    local_registers = registers | {base_id}
    local_memory = (memory - {address}) | {0x5000}
    state(local["result"], local_registers, local_memory, target_arch if assigned else arch,
          owner, action == "assign-cross")
    if action == "source-destroyed":
        check(local["source"] is None)
    elif action == "self-assign":
        check(local["source"] == local["result"])
    else:
        state(local["source"], registers | {base_id + 3}, memory | {0x6000}, arch, "source")
    check(local["target"] == (local["result"] if assigned else initial["target"]))
    check(by_step["propagate_source_registry"]["return"] is False)
    for field in ("result", "source", "target"):
        check(final[field] == local[field])

    snapshots = [row for row in rows if "source_graph" in row]
    for row in snapshots:
        check(row["target_graph"] == initial["target_graph"])
        check(row["source_graph"]["physical"] == [0x11223344, 0x44332211])
        check(row["source_graph"]["register"] == initial["source_graph"]["register"])
        check(row["target_graph"]["physical"] == [0xaabbccdd, 0x88776655])
    for row in (copied, local):
        check(row["source_graph"] == initial["source_graph"])

    before_graph, after_graph = initial["source_graph"], final["source_graph"]
    if req["graph"] == "none":
        check(before_graph == after_graph)
        check(before_graph["bytes"] == [None] * 4)
        check(before_graph["saved"] is before_graph["register"] is before_graph["array"] is None)
        check(before_graph["next"] == [0, 0])
        check(len(rows) == 6)
        return checks

    check(before_graph["saved_is_current"] is True)
    check(before_graph["saved"] == before_graph["bytes"][0])
    check(all(value[1] is True for value in before_graph["bytes"]))
    check(after_graph["bytes"] == [[value[0], False] for value in before_graph["bytes"]])
    check(after_graph["saved"] == [before_graph["saved"][0], False])
    check(after_graph["next"] == before_graph["next"])
    check(after_graph["aligned"] == before_graph["aligned"])
    check(after_graph["array"] == ([before_graph["array"][0], False] if before_graph["array"] else None))
    check(initial["target_graph"]["register"] == [0, True])
    check(before_graph["register"] == [0, False])

    replacement = by_step["replaced_source_owner"]["source_graph"]
    last = by_step["after_replacement_propagation"]
    check(by_step["propagate_replaced_registry"]["return"] is False)
    check(replacement["saved_is_current"] is False)
    check(replacement["saved"] == after_graph["saved"])
    check(replacement["bytes"][1:] == after_graph["bytes"][1:])
    check(replacement["bytes"][0][1] is True)
    check(replacement["bytes"][0][0] >= before_graph["next"][0])
    check(replacement["next"][1] == before_graph["next"][1] + 1)
    check(last["source_graph"]["bytes"] == [[value[0], False] for value in replacement["bytes"]])
    check(last["source_graph"]["saved"] == replacement["saved"])
    check(last["source_graph"]["next"] == replacement["next"])
    check(last["source_graph"]["aligned"] == replacement["aligned"])
    check(last["source_graph"]["array"] == ([replacement["array"][0], False] if replacement["array"] else None))
    for field in ("result", "source", "target"):
        check(last[field] == local[field])
    check(len(rows) == 9)
    return checks


def replay(port):
    unit = port["unit"].removesuffix(".py").replace("_", "-")
    native = int(run(sys.executable, ROOT / "rust/symbolic-array-memory-planning/verify.py", "--replay", unit))
    result = json.loads(run("rust-anything", "diff", ROOT / "rust" / f"{unit}-unit", "--json"))
    assert native == port["cases"] == result["total"] == result["passed"], (unit, result)
    assert not (result["failed"] or result["missing"] or result["mismatches"]), unit
    print(f"Retained {unit}: native/Rust {native}/{native}", flush=True)
    return port["unit"], {"native": native, "rust": result["passed"]}


def main():
    baseline = read(HERE / "baseline.json")
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    preserved(baseline)
    lock = read(ROOT / "rust/source-lock.json")
    assert all(digest(ORIGINAL / name) == value for name, value in lock.items())
    assert digest(DLL) == digest(HERE / "native-build/Release/triton.dll")

    inputs, observations, fixtures, checks, native_rows = [], [], Counter(), 0, 0
    for req in workloads():
        request = compact(req)
        output = scenario(request)
        assert all(scenario(request) == output for _ in range(RUNS - 1)), req
        rows = json.loads(output)
        checks += assert_contract(req, rows)
        native_rows += len(rows)
        fixtures[req["action"]] += 1
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": output})
    invalid = list(invalid_requests(compact))
    for request in invalid:
        assert all(scenario(request) == '"invalid request"' for _ in range(RUNS)), request
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": '"invalid request"'})
    print(f"Native {sum(fixtures.values())} scenarios x {RUNS}; {checks} assertions/pass", flush=True)

    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    unit, = analysis["units"]
    assert analysis["start_here"] == ["taint_engine_copy.py"]
    assert unit["bridgeable"] == 1 and unit["status"] == "ready" and unit["bridge"] == "pyo3"
    assert not analysis["dependencies"] and not analysis["summary"]["keep"] and not analysis["summary"]["blocked"]
    port_map = json.loads(run("rust-anything", "map", ROOT / "rust/reference", "--crates", ROOT / "rust", "--check", "--json"))
    assert len(port_map["ports"]) == 27 and not port_map["not_ported"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        retained = dict(pool.map(replay, port_map["ports"]))
    preserved(baseline)

    inventory = {"commit": PIN, "native_dll_sha256": digest(DLL),
                 "sources": {name: digest(ORIGINAL / name) for name in SOURCES},
                 "observer_sha256": digest(HERE / "native/observe.cpp"),
                 "cmake_sha256": digest(HERE / "native/CMakeLists.txt"),
                 "adapter_sha256": digest(HERE / "adapter/taint_engine_copy.py")}
    summary = {"passed": True, "checkpoint": "ADR-050 TaintEngine copy native planning",
               "native_scenarios": sum(fixtures.values()), "observation_rows_per_pass": native_rows,
               "invalid_requests": len(invalid), "identical_native_runs_per_scenario": RUNS,
               "independent_assertions_per_pass": checks, "retained_adapters": len(retained),
               "prior_native_replay_total": sum(row["native"] for row in retained.values()),
               "prior_rust_replay_total": sum(row["rust"] for row in retained.values()),
               "prior_artifacts_preserved": len(baseline["files"]) - len(baseline["approved_paths"]),
               "approved_before_images_preserved": len(baseline["approved_paths"]),
               "prior_source_lock_count": len(lock), "production_rust_changed": False,
               "bridge_or_record_started": False}
    assert summary["prior_native_replay_total"] == summary["prior_rust_replay_total"] == 32708
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    freeze("analysis.json", analysis)
    freeze("source-inventory.json", inventory)
    freeze("port-map.json", port_map)
    freeze("validation.json", {**summary, "fixtures": dict(sorted(fixtures.items())),
                               "prior_native_and_rust_replays": dict(sorted(retained.items())),
                               "artifacts_sha256": {name: digest(HERE / name) for name in (
                                   "baseline.json", "inputs.jsonl", "observations.jsonl", "analysis.json",
                                   "corpus.py", "source-inventory.json", "port-map.json", "verify.py")}})
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
