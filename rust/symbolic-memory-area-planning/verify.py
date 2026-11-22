"""Freeze the native area contract and audit every retained adapter."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from corpus import BASE, workloads

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ORIGINAL = ROOT.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
SOURCES = (
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/includes/triton/symbolicEngine.hpp",
    "src/libtriton/engines/symbolic/symbolicExpression.cpp",
    "src/libtriton/includes/triton/symbolicExpression.hpp",
    "src/libtriton/engines/symbolic/symbolicVariable.cpp",
    "src/libtriton/ast/ast.cpp",
    "src/libtriton/ast/astContext.cpp",
    "src/libtriton/arch/memoryAccess.cpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
    "src/libtriton/includes/triton/modesEnums.hpp",
    "src/testers/unittests/test_symbolic.py",
    "src/testers/unittests/test_symbolic_array.py",
)
sys.path.insert(0, str(HERE / "adapter"))
from symbolic_memory_area import scenario


def run(*args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=300)
    assert result.returncode == 0, (args, result.stdout[-5000:], result.stderr[-5000:])
    return result.stdout


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def freeze(name, value, lines=False):
    content = ("".join(compact(row) + "\n" for row in value) if lines
               else json.dumps(value, ensure_ascii=False, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_text(encoding="utf-8") == content, f"Frozen evidence changed: {name}"
    else:
        path.write_text(content, encoding="utf-8")


def invalid_requests():
    good = dict(arch="arm32", mode="bitvector", fixture="read", base=BASE, size=3)
    yield from ("", "null", "[]", "{}", '"request"', '{"arch":')
    for key, value in (("arch", "x86"), ("arch", []), ("mode", "unknown"),
                       ("fixture", "unknown"), ("base", -1), ("base", 1 << 64),
                       ("base", True), ("base", "4096"), ("size", -1),
                       ("size", 130), ("size", True), ("size", 3.0),
                       ("fixture", "sparse"), ("fixture", "concretize-access-flags"),
                       ("fixture", "empty")):
        yield compact({**good, key: value})
    yield compact({**good, "extra": 0})


def assert_contract(request, rows):
    turns = {row["step"]: row for row in rows}
    fixture, mode, size, base = (request[key] for key in ("fixture", "mode", "size", "base"))
    array = mode.startswith("array")
    aligned = mode == "aligned"
    seed = [(i * 37 + 17) & 255 for i in range(size)]
    updated = [(0x80 + i) & 255 for i in range(size)]
    count = 0

    def check(condition):
        nonlocal count
        assert condition, (request, rows)
        count += 1

    check(len(turns) == len(rows))
    for row in rows:
        if "error" in row:
            check(row["error"] is None)
        if "next" not in row:
            continue
        check(row["read_error"] is None)
        check(not row["zero_symbolized"])
        check(len(row["values"]) == len(row["concrete"]) == size)
        check(row["bytes"] == sorted(row["bytes"]))
        check(row["expressions"] == sorted(row["expressions"]))
        check(row["variables"] == sorted(row["variables"]))
        check(row["after_read_next"][1] == row["next"][1])

    if fixture == "read":
        first, second = turns["concrete_only"], turns["second_read"]
        check(first["next"] == [0, 0] and not first["bytes"])
        check(first["concrete"] == seed and first["values"] == ([0] * size if array else seed))
        check(first["after_read_next"] == [int(array and size > 0), 0])
        check(second["next"] == first["after_read_next"] == second["after_read_next"])
        check(second["values"] == first["values"] and not second["symbolized"])
    elif fixture in ("symbolize", "resymbolize"):
        first = turns["symbolized"]
        expressions = size * (2 if aligned else 1) + int(array and size > 0)
        check(first["next"] == [expressions, size])
        check(first["values"] == first["concrete"] == seed)
        check(first["symbolized"] == (size > 0))
        check(not first["before_symbolized"] and not first["after_symbolized"])
        addresses = [(base + i) % (1 << 64) for i in range(size)]
        expected_metadata = [[i, address, 8, "", str(seed[i])] for i, address in enumerate(addresses)]
        check(first["variable_metadata"] == expected_metadata)
        by_address = {row[0]: row for row in first["bytes"]}
        check(sorted(by_address) == sorted(addresses))
        for i, address in enumerate(addresses):
            byte = by_address[address]
            expr_id = i + 1 if array else (2 * i + 1 if aligned else i)
            check(byte[1] == expr_id and byte[3] == (0 if array else 8))
            check(byte[5:] == [True, address, 1, "Byte reference"])
        check(len(first["aligned"]) == (size if aligned else 0))
        current = turns["current_variables_updated"]
        check(current["values"] == current["concrete"] == updated)
        multiplier = 2 if fixture == "resymbolize" else 1
        check(current["next"] == [size * multiplier * (2 if aligned else 1)
                                   + int(array and size > 0), size * multiplier])
        if size:
            expected_saved = 0xE0 if fixture == "resymbolize" else 0x80
            check(turns["retained_read"]["node"][2:] == [str(expected_saved), True])
        if fixture == "resymbolize":
            changed = turns["old_variables_updated"]
            check(changed["values"] == seed)
            check(changed["concrete"] == [(0xE0 + i) & 255 for i in range(size)])
            check(turns["old_read_updated"]["node"][2:] == ["224", True])
            check(current["bytes"] != first["bytes"])
    elif fixture == "sparse":
        check(turns["queries"]["values"] == [False, True, False, True, False])
        first = turns["sparse"]
        check(first["values"] == ([0, seed[1], 0, seed[3], 0] if array else seed))
        last = turns["last_symbolic_removed"]
        check(last["symbolized"] == array)
        check([row[0] for row in last["bytes"]] == [base + 1])
        check(last["bytes"][0][5] == array)
        check(last["values"][1] == 0x42)
    elif fixture.startswith("concretize-"):
        before = turns["physical_diverged"]
        erased, imported = turns["erased_without_array_store"], turns["imported_concrete"]
        physical = [0xC0 + i for i in range(size)]
        check(before["values"] == seed and before["concrete"] == physical)
        check(not erased["bytes"] and not erased["aligned"] and not erased["symbolized"])
        check(erased["next"] == before["next"] and erased["array"] == before["array"])
        check(erased["values"] == (seed if array else physical))
        check(imported["values"] == imported["concrete"] == physical)
        check(imported["next"] == [erased["next"][0] + (size if array else 0), size])
        check(turns["retained_after_erase"]["node"] == turns["retained_after_import"]["node"])
        check(turns["retained_after_import"]["node"][2:] == ["17", True])
    elif fixture == "empty":
        check(turns["empty_queries"] == dict(step="empty_queries", access=False, range=False, values_size=0))
        state = turns["empty_state"]
        check(state["next"] == state["after_read_next"] == [0, 0])
        check(state["array"] is None and state["bytes"] == state["variables"] == [])
    elif fixture == "mode-transition":
        old, in_array, mixed, repaired = (turns[key] for key in (
            "old_aligned", "array_area", "array_cells_in_bitvector_mode", "bitvector_area"))
        check(old["aligned"] == in_array["aligned"] == mixed["aligned"] == [[base, 4, 0]])
        check(old["next"] == [5, 1] and in_array["next"] == [9, 4])
        check(old["values"] == in_array["values"] == mixed["values"] == repaired["values"] == seed)
        check(mixed["next"] == in_array["next"])
        check(repaired["next"] == [15, 7])
        check(repaired["aligned"] == [[base, 1, 9], [base + 1, 1, 11], [base + 2, 1, 13]])
        check(repaired["array"] == in_array["array"])
    else:
        raise AssertionError(fixture)
    return count


def replay(row):
    unit = row["unit"].removesuffix(".py").replace("_", "-")
    checker = ROOT / "rust/symbolic-array-memory-planning/verify.py"
    native = int(run(sys.executable, checker, "--replay", unit))
    result = json.loads(run("rust-anything", "diff", ROOT / f"rust/{unit}-unit", "--json"))
    assert native == row["cases"] == result["passed"] == result["total"]
    assert result["failed"] == 0 and not result["mismatches"] and not result["missing"]
    return row["unit"], {"native": native, "rust": result["passed"]}


def preservation(baseline, status):
    for name, fingerprint in baseline["files"].items():
        assert digest(ROOT / name) == fingerprint, f"Preexisting file changed: {name}"
    assert run("git", "-C", ORIGINAL, "status", "--porcelain=v1") == status


def main():
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    status = run("git", "-C", ORIGINAL, "status", "--porcelain=v1")
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    preservation(baseline, status)
    source_lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, fingerprint in source_lock.items():
        assert digest(ORIGINAL / name) == fingerprint, name
    native = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
    assert digest(HERE / "native-build/Release/triton.dll") == digest(native)
    inputs, observations, fixtures, checks = [], [], Counter(), 0
    for request in workloads():
        text = compact(request)
        first = scenario(text)
        for _ in range(RUNS - 1):
            assert scenario(text) == first, request
        checks += assert_contract(request, json.loads(first))
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append({**case, "ok": first})
        fixtures[request["fixture"]] += 1
    invalid = list(invalid_requests())
    for request in invalid:
        assert scenario(request) == '"invalid request"', request
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": '"invalid request"'})
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    unit, = analysis["units"]
    assert unit["status"] == "ready" and unit["bridgeable"] == 1 and unit["bridge"] == "pyo3"
    assert not unit["external_deps"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    mapped = json.loads(run("rust-anything", "map", ROOT / "rust/reference", "--crates", ROOT / "rust", "--check", "--json"))
    assert len(mapped["ports"]) == 25 and not mapped["not_ported"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        retained = dict(pool.map(replay, mapped["ports"]))
    preservation(baseline, status)
    inventory = {
        "commit": PIN, "native_dll_sha256": digest(native),
        "sources": {name: digest(ORIGINAL / name) for name in SOURCES},
        "observer_sha256": digest(HERE / "native/observe.cpp"),
        "cmake_sha256": digest(HERE / "native/CMakeLists.txt"),
        "adapter_sha256": digest(HERE / "adapter/symbolic_memory_area.py"),
    }
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    freeze("analysis.json", analysis)
    freeze("port-map.json", mapped)
    freeze("source-inventory.json", inventory)
    report = {
        "passed": True, "checkpoint": "ADR-046 SymbolicEngine memory-area native planning",
        "rust_implementation_started": False, "native_scenarios": len(inputs) - len(invalid),
        "identical_native_runs_per_scenario": RUNS,
        "observation_rows_per_run": sum(len(json.loads(row["ok"])) for row in observations[:-len(invalid)]),
        "independent_assertions_per_run": checks, "invalid_requests": len(invalid),
        "fixtures": dict(sorted(fixtures.items())),
        "prior_native_and_rust_replays": dict(sorted(retained.items())),
        "prior_native_replay_total": sum(row["native"] for row in retained.values()),
        "prior_rust_replay_total": sum(row["rust"] for row in retained.values()),
        "prior_artifacts_preserved": len(baseline["files"]), "prior_source_lock_count": len(source_lock),
        "source_inventory": inventory,
        "artifacts_sha256": {name: digest(HERE / name) for name in (
            "baseline.json", "inputs.jsonl", "observations.jsonl", "analysis.json", "corpus.py",
            "port-map.json", "source-inventory.json", "verify.py")},
    }
    freeze("validation.json", report)
    print(json.dumps({key: report[key] for key in (
        "passed", "native_scenarios", "identical_native_runs_per_scenario", "observation_rows_per_run",
        "independent_assertions_per_run", "invalid_requests", "prior_native_replay_total",
        "prior_rust_replay_total", "prior_artifacts_preserved", "rust_implementation_started")}, indent=2))


if __name__ == "__main__":
    main()
