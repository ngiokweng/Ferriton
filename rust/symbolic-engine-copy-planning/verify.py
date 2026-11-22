"""Audit native engine copies; preserve existing Rust and recorded evidence."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ORIGINAL = ROOT.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
MISSING = "SymbolicEngine::getSymbolicExpression(): symbolic expression id not found"
EXPIRED = "SymbolicEngine::getSymbolicExpression(): symbolic expression is not available anymore"
DEAD_VARIABLE = "SymbolicEngine::getSymbolicVariable(): This symbolic variable is dead."
SOURCES = (
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/includes/triton/symbolicEngine.hpp",
    "src/libtriton/engines/symbolic/symbolicExpression.cpp",
    "src/libtriton/includes/triton/symbolicExpression.hpp",
    "src/libtriton/engines/symbolic/pathManager.cpp",
    "src/libtriton/includes/triton/pathManager.hpp",
    "src/libtriton/engines/symbolic/pathConstraint.cpp",
    "src/libtriton/includes/triton/pathConstraint.hpp",
    "src/libtriton/engines/symbolic/symbolicSimplification.cpp",
    "src/libtriton/includes/triton/symbolicSimplification.hpp",
    "src/libtriton/ast/ast.cpp",
    "src/libtriton/ast/astContext.cpp",
    "src/libtriton/modes/modes.cpp",
    "src/libtriton/includes/triton/modes.hpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
)
INVALID = (
    "", "null", "[]", "{}", '"request"',
    '{"arch":"x86","fixture":"copy-register"}',
    '{"arch":"arm32","fixture":"unknown"}',
    '{"arch":"arm32","fixture":"copy-register","extra":0}',
    '{"arch":[],"fixture":"copy-register"}',
    '{"arch":"arm32","fixture":{}}',
    '{"arch":"arm32","fixture":"copy-subregister"}',
    '{"arch":"arm32","fixture":"copy-register"',
)
sys.path.insert(0, str(HERE / "adapter"))
from symbolic_engine_copy import scenario, _FIXTURES


def run(*args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=300)
    assert result.returncode == 0, (args, result.stdout, result.stderr)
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


def assert_contract(architecture, fixture, rows):
    turns = {row["step"]: row for row in rows}
    checks = 0

    def check(condition):
        nonlocal checks
        assert condition, (architecture, fixture, rows)
        checks += 1

    check(len(turns) == len(rows))
    for row in rows:
        if "next" in row:
            check(row["expressions"] == sorted(row["expressions"]))
            check(row["variables"] == sorted(row["variables"]))
            check(row["bytes"] == sorted(row["bytes"]))
            check(row["registers"] == sorted(row["registers"]))

    if fixture in ("copy-register", "copy-subregister"):
        check(turns["identity"]["same_register"] and turns["identity"]["same_context"])
        check(turns["source_before"]["register"][2:] == [0x11223344, True])
        check(turns["source_mutated"]["register"][2:] == [0x55667788, True])
        check(turns["expression_metadata"]["source_comment"] == "shared mutation")
        check(turns["copy_detached"]["registers"] == [])
        check(len(turns["source_retained"]["registers"]) == 1)
        check(turns["copy_detached"]["register"][2:] == [0x55667788, False])
        if fixture == "copy-subregister":
            check(all(turns[key]["register"][1] == 32 for key in (
                "source_before", "copy_before", "source_mutated", "copy_detached")))
    elif fixture in ("copy-byte-memory", "copy-aligned-memory", "copy-array-memory"):
        check(turns["identity"]["same_low_byte"] and turns["identity"]["same_aligned"])
        check(turns["source_before"]["memory"][2:] == [0x2211, True])
        check(turns["copy_before"]["memory"] == turns["source_before"]["memory"])
        check(turns["source_mutated"]["memory"][2:] == [0x4433, True])
        check(turns["copy_mutated"]["memory"] == turns["source_mutated"]["memory"])
        check(turns["copy_replaced"]["memory"][2] == 0x6655)
        check(turns["source_retained"]["memory"][2] == 0x4433)
        check(turns["source_after_clear"]["memory"][2] == 0x4433)
        check(turns["retained_read"]["node"][2] == 0x4433)
        check(turns["copy_cleared"]["bytes"] == [])
        check(not turns["split_identity"]["same_low_byte"])
        if fixture == "copy-array-memory":
            check(turns["identity"]["same_array"])
            check(not turns["split_identity"]["same_array"])
            check(turns["copy_cleared"]["array_before_read"] is None)
            check(turns["copy_cleared"]["memory"][2:] == [0, False])
            check(turns["source_after_clear"]["array_before_read"] is not None)
        elif fixture == "copy-aligned-memory":
            check(len(turns["copy_before"]["aligned"]) == 1)
            check(turns["copy_cleared"]["aligned"] == [])
            check(len(turns["source_after_clear"]["aligned"]) == 1)
        else:
            check(turns["copy_cleared"]["memory"][2:] == [0x6655, False])
    elif fixture == "copy-independent-ids":
        collision = turns["collisions"]
        check(collision["variable_ids"] == collision["expression_ids"] == [1, 1])
        check(not collision["same_variable"] and not collision["same_expression"])
        check(collision["same_node"] and collision["right_value"] == 0x5A)
        check(turns["independent_removal"]["source_exists"])
        check(not turns["independent_removal"]["copy_exists"])
        check(turns["source_after"]["next"] == turns["copy_after"]["next"] == [2, 2])
    elif fixture == "copy-owner-lifetime":
        check(not turns["owner_alive"]["expired"])
        check(turns["copy_after_source_drop"]["register"][2:] == [0x11223344, True])
        check(turns["copy_after_source_drop"]["memory"][2:] == [0x2211, True])
        check(turns["owner_released"]["expired"])
        check(all(not live for _, live in turns["owner_released"]["expressions"]))
        check(all(not live for _, live in turns["owner_released"]["variables"]))
    elif fixture == "copy-expired-registry":
        check(turns["source_before"]["expressions"] == turns["copy_before"]["expressions"] == [[0, False]])
        check(turns["copy_expression_first"]["error"] == EXPIRED)
        check(turns["copy_expression_second"]["error"] == MISSING)
        check(turns["source_expression_first"]["error"] == EXPIRED)
        check(all(turns[step]["error"] == DEAD_VARIABLE for step in (
            "copy_variable_first", "copy_variable_second", "source_variable_after_copy_sweep")))
        check(turns["source_after"]["variables"] == [[0, False]])
        check(turns["copy_after"]["variables"] == [])
    elif fixture == "copy-path-state":
        check(turns["path_identity"]["same_predicate"])
        check(turns["source_mutated"]["paths"] == [["source path", 0xFFFFFFFF, 0]])
        check(turns["copy_mutated"]["paths"] == [["copy path", 0xFFFFFFFF, 0]])
        check(turns["source_retained"]["paths"] == turns["source_mutated"]["paths"])
        check(turns["copy_cleared"]["paths"] == [])
    elif fixture == "assign-self":
        check({k: v for k, v in turns["before"].items() if k != "step"}
              == {k: v for k, v in turns["after"].items() if k != "step"})
        check(turns["identity"]["same_array"])
    elif fixture.startswith("assign-"):
        identity = turns["assignment_identity"]
        check(identity["kept_destination_array"] and identity["old_register_expired"])
        check(identity["source_context"] and turns["identity"]["same_context"])
        check(turns["identity"]["same_register"] and turns["identity"]["same_low_byte"])
        check(turns["identity"]["same_aligned"])
        check(turns["destination_after"]["registers"] == turns["source_after"]["registers"])
        check(turns["destination_after"]["bytes"] == turns["source_after"]["bytes"])
        check(turns["destination_after"]["paths"] == [["source path", 0xFFFFFFFF, 1]])
        check(turns["physical_after_write"]["source_register"] == 0x12345678)
        check(turns["physical_after_write"]["target_register"] == 0xAABBCCDD)
        if fixture.startswith("assign-array-"):
            check(not identity["copied_source_array"])
            empty_destination = fixture == "assign-array-empty-destination"
            expected = 0 if empty_destination else 0x8877
            check(turns["destination_after"]["memory"][2] == expected)
            check(turns["destination_written"]["memory"][2] == ((expected & 0xFF00) | 0xAA))
            check(turns["physical_after_memory_write"]["target_memory"] == 0x8877)
            if fixture != "assign-array-empty-source":
                check(turns["source_after"]["memory"][2] == 0x2211)
                check(turns["source_after_variable"]["memory"][2] == 0x4433)
                check(turns["destination_after_variable"]["memory"][2] == expected)
                check(turns["source_after_write"]["memory"][2] == 0x4433)
            else:
                check(turns["destination_after"]["bytes"] == [])
                check(turns["source_after_write"]["memory"][2] == 0)
            if empty_destination:
                check(turns["destination_after"]["array_before_read"] is None)
                check(turns["destination_after"]["next"][0] == turns["source_after"]["next"][0] + 1)
            else:
                check(turns["destination_after"]["array_registry_match"] is False)
            check(turns["destination_written"]["array_registry_match"] is True)
        elif fixture == "assign-mode-context":
            check(turns["source_modes_enabled"]["memory"][2] == 0)
            check(len(turns["source_modes_enabled"]["paths"]) == 1)
            check([item[0] for item in turns["destination_modes_disabled"]["paths"]]
                  == ["destination path", "source modes used"])
            check(len(turns["source_paths_retained"]["paths"]) == 1)
        elif fixture == "assign-byte-state":
            check(len(turns["destination_after"]["aligned"]) == 1)
            check(turns["destination_after"]["aligned"] == turns["source_after"]["aligned"])
        elif fixture == "assign-cross-architecture":
            check(turns["destination_after"]["register"][1] == (32 if architecture == "arm32" else 64))
    else:
        raise AssertionError(fixture)
    return checks


def replay(row):
    name = row["unit"].removesuffix(".py").replace("_", "-")
    checker = ROOT / "rust/symbolic-array-memory-planning/verify.py"
    native = int(run(sys.executable, checker, "--replay", name))
    result = json.loads(run("rust-anything", "diff", ROOT / f"rust/{name}-unit", "--json"))
    assert native == row["cases"] == result["passed"] == result["total"]
    assert result["failed"] == 0 and not result["mismatches"] and not result["missing"]
    return row["unit"], {"native": native, "rust": result["passed"]}


def main():
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    original_status = run("git", "-C", ORIGINAL, "status", "--porcelain=v1")
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    for name, fingerprint in baseline["files"].items():
        assert digest(ROOT / name) == fingerprint, f"Preexisting file changed: {name}"
    source_lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, fingerprint in source_lock.items():
        assert digest(ORIGINAL / name) == fingerprint, name
    native = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
    assert digest(HERE / "native-build/Release/triton.dll") == digest(native)

    inputs, observations, errors = [], [], Counter()
    checks = 0
    for architecture in ("arm32", "aarch64"):
        for fixture in _FIXTURES:
            if architecture == "arm32" and fixture == "copy-subregister":
                continue
            request = compact({"arch": architecture, "fixture": fixture})
            first = scenario(request)
            for _ in range(RUNS - 1):
                assert scenario(request) == first, request
            rows = json.loads(first)
            checks += assert_contract(architecture, fixture, rows)
            errors.update(row["error"] for row in rows if "error" in row)
            case = {"fn": "scenario", "args": [request]}
            inputs.append(case)
            observations.append({**case, "ok": first})
    for request in INVALID:
        assert scenario(request) == '"invalid request"', request
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": '"invalid request"'})
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    unit, = analysis["units"]
    assert unit["status"] == "ready" and unit["bridge"] == "pyo3" and unit["bridgeable"] == 1
    assert not unit["external_deps"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    mapped = json.loads(run("rust-anything", "map", ROOT / "rust/reference", "--crates", ROOT / "rust", "--check", "--json"))
    assert len(mapped["ports"]) == 24 and not mapped["not_ported"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        retained = dict(pool.map(replay, mapped["ports"]))
    for name, fingerprint in baseline["files"].items():
        assert digest(ROOT / name) == fingerprint, f"Replay modified evidence: {name}"
    assert run("git", "-C", ORIGINAL, "status", "--porcelain=v1") == original_status
    inventory = {
        "commit": PIN, "native_dll_sha256": digest(native),
        "sources": {name: digest(ORIGINAL / name) for name in SOURCES},
        "observer_sha256": digest(HERE / "native/observe.cpp"),
        "cmake_sha256": digest(HERE / "native/CMakeLists.txt"),
        "adapter_sha256": digest(HERE / "adapter/symbolic_engine_copy.py"),
    }
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    freeze("analysis.json", analysis)
    freeze("port-map.json", mapped)
    freeze("source-inventory.json", inventory)
    report = {
        "passed": True, "checkpoint": "ADR-044 SymbolicEngine copy/assignment native planning",
        "rust_implementation_started": False, "native_scenarios": len(inputs) - len(INVALID),
        "identical_native_runs_per_scenario": RUNS,
        "observations_per_run": sum(len(json.loads(row["ok"])) for row in observations[:-len(INVALID)]),
        "independent_assertions_per_run": checks, "invalid_requests": len(INVALID),
        "exact_errors": dict(sorted(errors.items())),
        "prior_native_and_rust_replays": dict(sorted(retained.items())),
        "prior_native_replay_total": sum(row["native"] for row in retained.values()),
        "prior_rust_replay_total": sum(row["rust"] for row in retained.values()),
        "prior_artifacts_preserved": len(baseline["files"]),
        "prior_source_lock_count": len(source_lock), "source_inventory": inventory,
        "adapter_analysis": unit,
        "artifacts_sha256": {name: digest(HERE / name) for name in (
            "baseline.json", "inputs.jsonl", "observations.jsonl", "analysis.json",
            "port-map.json", "source-inventory.json", "verify.py")},
    }
    freeze("validation.json", report)
    print(json.dumps({key: report[key] for key in (
        "passed", "native_scenarios", "identical_native_runs_per_scenario", "observations_per_run",
        "independent_assertions_per_run", "invalid_requests", "prior_native_replay_total",
        "prior_rust_replay_total", "prior_artifacts_preserved", "rust_implementation_started")}, indent=2))


if __name__ == "__main__":
    main()
