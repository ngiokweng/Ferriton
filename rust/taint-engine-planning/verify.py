"""Freeze native taint evidence and replay every prior unit."""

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
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/engines/symbolic/symbolicExpression.cpp",
    "src/libtriton/arch/memoryAccess.cpp",
    "src/libtriton/arch/operandWrapper.cpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
    "src/testers/unittests/test_taint.py",
    "src/testers/unittests/test_only_tainted_mode.py",
)

sys.path.insert(0, str(HERE / "adapter"))
from taint_engine import scenario


def run(*args):
    process = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=180)
    assert process.returncode == 0, (args, process.stdout[-3000:], process.stderr[-3000:])
    return process.stdout


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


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
        assert digest(ROOT / name) == value, f"Preexisting file changed: {name}"


def addresses(base, size):
    return [(base + offset) % (1 << 64) for offset in range(size)]


def byte_layout(layout):
    source = addresses(0 if layout == "empty-source" else 0x2000,
                       {"narrow-source": 1, "empty-source": 0}.get(layout, 4))
    dest = addresses({"forward": 0x2001, "backward": 0x1fff, "wrapped-address": (1 << 64) - 2,
                      "empty-destination": 0}.get(layout, 0x1000),
                     {"narrow-destination": 1, "empty-destination": 0}.get(layout, 4))
    return source, dest


def layout_result(layout, union, seed_source, pointer):
    # Complete expected final sets for the asymmetric and overlapping fixtures.
    source, dest = byte_layout(layout)
    s, d = (source or [0])[0], (dest or [0])[0]
    if layout == "narrow-source":
        if not seed_source:
            return union, {d + 1}
        return True, {s, s + 2, d, d + 2} if union else {s, s + 2, d}
    if layout == "narrow-destination":
        if not seed_source:
            return union, {d} if union else set()
        return True, {s, s + 2, d} if union else {s, s + 2, d, d + 2}
    if layout == "forward":
        if seed_source:
            return True, set(range(s, s + 5))
        return union, set(range(s + 2, s + 5)) if union else set()
    if layout == "backward":
        if seed_source:
            return True, {s - 1, s, s + 1, s + 2} if union else {s - 1, s + 1}
        return True, {s - 1, s} if union else {s - 1}
    if layout == "wrapped-address":
        if seed_source:
            return True, {s, s + 2, dest[0], dest[2]}
        return union, {dest[1]} if union else set()
    if layout == "empty-source":
        if seed_source:
            return union, {0, 2, d, d + 2} if union else {0, 2}
        return union, {d + 1}
    assert layout == "empty-destination"
    if seed_source:
        return (not union or pointer), {s, s + 2} if union else {s, s + 2, 0, 2}
    return False, {0} if union else set()


def assert_contract(req, out):
    checks = 0

    def check(condition):
        nonlocal checks
        assert condition, (req, out)
        checks += 1

    kind = req["kind"]
    if kind == "storage":
        check(out["register"] == [False, True, True, False, 1, False, False, True, True, False])
        check(out["memory"] == [True, True, False, True, False, False, False, True, False, False,
                                True, False, False, True, False])
        check(out["immediate"] == [False, False])
        check(out["zero_register"] == ([True, True, 1, False] if req["arch"] == "aarch64" else None))
        check(out["errors"] == [
            "TaintEngine::taintAssignment(): Invalid operands.",
            "TaintEngine::taintUnion(): Invalid operands.",
            "TaintEngine::TaintEngine(): The symbolicEngine cannot be null.",
        ])
        check(out["final"]["registers"] == out["final"]["memory"] == [])
        check(out["final"]["next"] == [0, 0])
        return checks
    if kind == "pointer":
        nonempty = not req["empty"]
        check(out == [False, True, False, False, True, nonempty, nonempty, False])
        return checks

    check("native_error" not in out)
    before, after, result = (out[key] for key in ("before", "after", "result"))
    check(after["next"] == before["next"])
    check(after["register_owners"] == before["register_owners"])
    check(after["saved"] == before["saved"])
    check([row[0] if row else None for row in after["byte_owners"]] ==
          [row[0] if row else None for row in before["byte_owners"]])
    owners = after["byte_owners"] + after["saved"] + after["register_owners"] + [
        row[2] for row in after["aligned"]] + [after["array"]]
    check(after["tainted_expressions"] == sorted({row[0] for row in owners if row and row[1]}))

    register_prefix = "x" if req["arch"] == "aarch64" else "r"
    if kind == "direct":
        check(result == req["flag"])
        for field in ("byte_owners", "aligned", "array", "tainted_expressions"):
            check(after[field] == before[field])
        register = req["target"] == "register" and req["flag"]
        memory = req["target"] == "memory" and req["flag"]
        check(after["registers"] == ([register_prefix + "0"] if register else []))
        check(after["memory"] == (addresses(0x1000, 4) if memory else []))
        return checks

    union = req["operation"] == "union"
    target, source_kind = req["pair"].split("-")
    layout, pointer = req["layout"], req["pointer"]
    source, dest = byte_layout(layout)
    memory, registers = set(before["memory"]), set(before["registers"])
    target_reg, source_reg = register_prefix + "0", register_prefix + "1"
    src_flag = source_reg in registers if source_kind == "reg" else (
        source_kind == "mem" and (bool(memory.intersection(source)) or pointer in ("source", "both"))
    )
    if target == "reg":
        expected = src_flag or (union and target_reg in registers)
        if expected:
            registers.add(target_reg)
        else:
            registers.discard(target_reg)
    elif source_kind != "mem":
        if src_flag:
            memory.update(dest)
        elif not union:
            memory.difference_update(dest)
        # Both native memory union helpers return false for an untainted scalar source.
        expected = src_flag
    elif layout == "disjoint":
        load = {d for s, d in zip(source, dest) if s in memory}
        if pointer != "off" and src_flag:
            load = set(dest)
        expected = bool(load or (union and memory.intersection(dest)))
        memory = (memory if union else memory.difference(dest)) | load
    else:
        expected, memory = layout_result(layout, union, bool(req["seeds"] & 1), pointer != "off")
    check(result == expected)
    check(after["memory"] == sorted(memory))
    check(after["registers"] == sorted(registers))

    updated = {}
    for index, (old, new) in enumerate(zip(before["byte_owners"], after["byte_owners"])):
        if old is None:
            continue
        flag = old[1]
        if target == "mem":
            if source_kind == "mem":
                address = addresses((source or [0])[0], index + 1)[-1]
                flag = address in memory or (union and dest[index] in memory)
            else:
                flag = expected
            updated[old[0]] = flag
        check(new == [old[0], flag])
    for old, new in zip(before["aligned"], after["aligned"]):
        check(old[:2] == new[:2] and new[2] == [old[2][0], updated.get(old[2][0], old[2][1])])
    check(len(before["aligned"]) == len(after["aligned"]))
    old, new = before["array"], after["array"]
    check(new == ([old[0], updated.get(old[0], old[1])] if old else None))
    return checks


def replay(row):
    unit = row["unit"].removesuffix(".py").replace("_", "-")
    native = int(run(sys.executable, ROOT / "rust/symbolic-array-memory-planning/verify.py", "--replay", unit))
    result = json.loads(run("rust-anything", "diff", ROOT / "rust" / f"{unit}-unit", "--json"))
    assert native == row["cases"] == result["total"] == result["passed"], (unit, result)
    assert not (result["failed"] or result["missing"] or result["mismatches"]), unit
    return row["unit"], {"native": native, "rust": result["passed"]}


def main():
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    preserved(baseline)
    lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8"))
    assert all(digest(ORIGINAL / name) == value for name, value in lock.items())
    assert digest(DLL) == digest(HERE / "native-build/Release/triton.dll")

    inputs, observations, fixtures, checks = [], [], Counter(), 0
    native = {}
    for req in workloads():
        request = compact(req)
        assert request not in native
        output = scenario(request)
        assert all(scenario(request) == output for _ in range(RUNS - 1)), req
        checks += assert_contract(req, json.loads(output))
        native[request] = output
        fixtures[req["kind"]] += 1
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": output})
    for req in workloads():
        if req["kind"] == "propagation" and req["wrapped"] and req["graph"] == "none":
            assert native[compact(req)] == native[compact({**req, "wrapped": False})], req
            checks += 1
    invalid = list(invalid_requests(compact))
    for request in invalid:
        assert all(scenario(request) == '"invalid request"' for _ in range(RUNS)), request
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": '"invalid request"'})

    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    unit, = analysis["units"]
    assert analysis["start_here"] == ["taint_engine.py"]
    assert unit["bridgeable"] == 1 and unit["status"] == "ready" and unit["bridge"] == "pyo3"
    assert not analysis["dependencies"] and not analysis["summary"]["keep"] and not analysis["summary"]["blocked"]
    port_map = json.loads(run("rust-anything", "map", ROOT / "rust/reference", "--crates", ROOT / "rust",
                              "--check", "--json"))
    assert len(port_map["ports"]) == 26 and not port_map["not_ported"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        retained = dict(pool.map(replay, port_map["ports"]))
    preserved(baseline)

    inventory = {"commit": PIN, "native_dll_sha256": digest(DLL),
                 "sources": {name: digest(ORIGINAL / name) for name in SOURCES},
                 "observer_sha256": digest(HERE / "native/observe.cpp"),
                 "cmake_sha256": digest(HERE / "native/CMakeLists.txt"),
                 "adapter_sha256": digest(HERE / "adapter/taint_engine.py")}
    summary = {"passed": True, "checkpoint": "ADR-048 TaintEngine native planning",
               "native_scenarios": len(native), "invalid_requests": len(invalid),
               "identical_native_runs_per_scenario": RUNS, "independent_assertions_per_run": checks,
               "retained_adapters": len(retained),
               "prior_native_replay_total": sum(row["native"] for row in retained.values()),
               "prior_rust_replay_total": sum(row["rust"] for row in retained.values()),
               "prior_artifacts_preserved": len(baseline["files"]), "prior_source_lock_count": len(lock)}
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
