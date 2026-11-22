"""Freeze native register-expression removal observations before the Rust port."""

from collections import Counter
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
SOURCES = (
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/includes/triton/symbolicEngine.hpp",
    "src/libtriton/engines/symbolic/symbolicExpression.cpp",
    "src/libtriton/includes/triton/symbolicExpression.hpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
)
CASES = (
    ("arm32", "single-register"),
    ("arm32", "replacement-owner"),
    ("arm32", "changed-origin"),
    ("arm32", "unassigned-volatile"),
    ("arm32", "repeat-removal"),
    ("aarch64", "single-register"),
    ("aarch64", "replacement-owner"),
    ("aarch64", "changed-origin"),
    ("aarch64", "unassigned-volatile"),
    ("aarch64", "repeat-removal"),
    ("aarch64", "subregister-view"),
    ("arm32", "foreign-engine-owner"),
    ("aarch64", "foreign-engine-owner"),
)
INVALID = (
    "", "null", "[]", "{}", '{"arch":"x86","fixture":"single-register"}',
    '{"arch":"arm32","fixture":"unknown"}',
    '{"arch":"arm32","fixture":"single-register","extra":0}',
    '{"arch":"arm32","fixture":"single-register"',
)
sys.path.insert(0, str(HERE / "adapter"))
from symbolic_register_removal import scenario


def run(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8", timeout=300)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def check(architecture, fixture, rows):
    by_step = {row["step"]: row for row in rows}
    before = by_step["before"]
    parent = "r0" if architecture == "arm32" else "x0"
    if fixture == "unassigned-volatile":
        before = by_step["before"]
        after = by_step["after"]
        assert before["current"] == after["current"] is None
        assert after["lookup"] == MISSING and after["ids"] == []
        assert before["concrete"] == after["concrete"]
        assert before["retained_ast"][2:] == after["retained_ast"][2:]
    elif fixture == "changed-origin":
        after = by_step["after"]
        assert after["lookup"] == MISSING
        assert after["current"] == before["target"]
        assert after["ids"] == []
        other = by_step["other_register"]
        assert other["current"] is None and other["ids"] == []
    elif fixture == "replacement-owner":
        replacement, after = by_step["replacement"], by_step["after"]
        assert replacement["current"] == replacement["target"]
        assert replacement["lookup"] == replacement["target"]
        assert after["lookup"] == MISSING and after["current"] is None
        assert replacement["target"] in after["ids"]
        assert after["concrete"] == replacement["concrete"]
        assert by_step["replacement_lookup"]["lookup"] == replacement["target"]
    elif fixture == "repeat-removal":
        after, repeated = by_step["after"], by_step["repeat"]
        assert after["lookup"] == repeated["lookup"] == MISSING
        assert after["current"] == repeated["current"] is None
        assert after["ids"] == repeated["ids"] == []
        assert after["concrete"] == repeated["concrete"]
    elif fixture == "foreign-engine-owner":
        after, foreign_origin = by_step["after"], by_step["foreign_origin"]
        assert before["target"] == after["target"] == 0
        assert after["lookup"] == MISSING and after["ids"] == []
        assert after["current"] == before["current"] == 0
        assert after["retained_ast"] == before["retained_ast"]
        assert foreign_origin["current"] is None
    else:
        after = by_step["after"]
        assert before["current"] == before["target"]
        assert after["lookup"] == MISSING and after["current"] is None
        assert after["concrete"] == before["concrete"]
        assert after["ids"] == []
        assert after["retained_ast"] == before["retained_ast"]
        if fixture == "subregister-view":
            assert before["retained_ast"][1] == 32
            assert after["current_ast"][1] == 32
        elif architecture == "arm32":
            assert parent == "r0"


def main():
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    dll = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
    inputs, observations, errors = [], [], Counter()
    for architecture, fixture in CASES:
        request = compact({"arch": architecture, "fixture": fixture})
        first = scenario(request)
        for _ in range(RUNS - 1):
            assert scenario(request) == first, request
        rows = json.loads(first)
        check(architecture, fixture, rows)
        errors.update(row["lookup"] for row in rows if isinstance(row.get("lookup"), str))
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": first})
    assert all(scenario(request) == '"invalid request"' for request in INVALID)

    analysis = json.loads(run(
        "rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    adapter, = (item for item in analysis["units"] if item["id"] == "symbolic_register_removal.py")
    assert adapter["status"] == "ready" and adapter["bridge"] == "pyo3"
    assert adapter["bridgeable"] == 1 and not adapter["external_deps"]

    source_inventory = {
        "commit": PIN,
        "native_dll_sha256": digest(dll),
        "sources": {name: digest(ORIGINAL / name) for name in SOURCES},
        "planning_observer_sha256": digest(HERE / "native/observe.cpp"),
        "planning_cmake_sha256": digest(HERE / "native/CMakeLists.txt"),
        "adapter_sha256": digest(HERE / "adapter/symbolic_register_removal.py"),
    }
    mapped = json.loads(run(
        "rust-anything", "map", ROOT / "rust/reference", "--crates",
        ROOT / "rust", "--check", "--json"))
    assert len(mapped["ports"]) == 23 and not mapped["not_ported"]
    assert all(row["last_diff"][0] == row["last_diff"][1] for row in mapped["ports"])
    mapped_cases = sum(row["cases"] for row in mapped["ports"])
    (HERE / "inputs.jsonl").write_text("".join(compact(row) + "\n" for row in inputs), encoding="utf-8")
    (HERE / "observations.jsonl").write_text("".join(compact(row) + "\n" for row in observations), encoding="utf-8")
    (HERE / "source-inventory.json").write_text(json.dumps(source_inventory, indent=2) + "\n", encoding="utf-8")
    report = {
        "checkpoint": "SymbolicEngine register-expression removal native planning",
    "native_scenarios": len(CASES), "identical_native_runs_per_scenario": RUNS,
        "observations_per_run": sum(len(json.loads(row["ok"])) for row in observations),
        "architectures": ["arm32", "aarch64"], "exact_missing_id_error": MISSING,
        "invalid_requests": len(INVALID), "observed_error_strings": dict(errors),
        "adapter_analysis": {
            "status": adapter["status"], "readiness": adapter["readiness"],
            "bridge": adapter["bridge"], "bridgeable": adapter["bridgeable"],
            "risks": adapter["risks"], "external_deps": adapter["external_deps"],
            "direct_tests": adapter["direct_tests"],
        },
        "retained_rust_map": {
            "ported_units": len(mapped["ports"]), "unported_units": 0,
            "recorded_cases": mapped_cases,
            "all_last_diffs_match": True,
        },
        "source_inventory": source_inventory, "rust_implementation_started": False,
    }
    (HERE / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in (
        "native_scenarios", "identical_native_runs_per_scenario", "invalid_requests",
        "exact_missing_id_error", "rust_implementation_started",
    )}, indent=2))


if __name__ == "__main__":
    main()
