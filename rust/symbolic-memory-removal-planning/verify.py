"""Verify the frozen native scenarios and replay the existing reference adapters."""

from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REFERENCE = ROOT / "rust/reference"
ORIGINAL = ROOT.parent / "Triton"
ORACLE = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
UNIT = "symbolic_memory_removal.py"
MISSING = "SymbolicEngine::getSymbolicExpression(): symbolic expression id not found"
SOURCES = (
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/includes/triton/symbolicEngine.hpp",
    "src/libtriton/engines/symbolic/symbolicExpression.cpp",
    "src/libtriton/arch/irBuilder.cpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
)
FIXTURES = (
    "single-byte",
    "stale-owner",
    "aligned-owner",
    "array-owners",
    "aligned-owner-in-array-mode",
    "changed-origin",
)
INVALID = (
    "", "null", "[]", "{}",
    '{"arch":"x86","fixture":"single-byte","base":0}',
    '{"arch":"arm32","fixture":"unknown","base":0}',
    '{"arch":"arm32","fixture":"single-byte","base":true}',
    '{"arch":"arm32","fixture":"single-byte","base":1.0}',
    '{"arch":"aarch64","fixture":"single-byte","base":-1}',
    '{"arch":"aarch64","fixture":"single-byte","base":18446744073709551616}',
    '{"arch":"arm32","fixture":"array-owners","base":4294967295}',
)

sys.path.insert(0, str(REFERENCE))
from symbolic_memory_removal import scenario


def run(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8", timeout=180)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def freeze(name, content):
    path = HERE / name
    if path.exists():
        assert path.read_text(encoding="utf-8") == content, f"Frozen evidence differs: {name}"
    else:
        path.write_text(content, encoding="utf-8")


def assert_contract(fixture, rows):
    turns = {row["step"]: row for row in rows}
    before, after = turns["before"], turns["after"]
    assert before["lookup"] == before["target"] and after["lookup"] == MISSING
    assert before["read"][1:3] == [0x2211, True]
    assert all(row["retained"] == before["retained"] for row in rows)
    assert all(row["concrete"] == 0x4433 for row in rows)
    low, high = before["byte_ids"]
    assert low is not None and high is not None and low != high

    if fixture == "single-byte":
        replacement, repeated = turns["replacement"], turns["repeat"]
        assert after["byte_ids"] == [None, high] and after["read"][1:3] == [0x2233, True]
        assert replacement["byte_ids"][0] not in (None, low, high)
        assert repeated["byte_ids"] == replacement["byte_ids"] and repeated["lookup"] == MISSING
    elif fixture == "stale-owner":
        replacement, detached = turns["replacement"], turns["replacement_lookup"]
        assert replacement["byte_ids"] == [replacement["target"], high]
        assert replacement["lookup"] == replacement["target"] != low
        assert after["byte_ids"] == detached["byte_ids"] == [None, high]
        assert detached["lookup"] == replacement["target"]
    elif fixture == "aligned-owner":
        assert before["same_aligned_ast"] and not after["same_aligned_ast"]
        assert after["byte_ids"] == [None, None] and not after["byte_symbolized"]
        assert after["read"][1:3] == [0x4433, False]
        assert turns["covered_byte_lookup"]["lookup"] == high
    elif fixture == "array-owners":
        previous, explicit = turns["after_previous"], turns["explicit_concretization"]
        assert before["target"] == low and after["byte_ids"] == [None, high]
        assert previous["lookup"] == MISSING and previous["target"] == high
        assert previous["byte_ids"] == [None, None] and not previous["byte_symbolized"]
        assert before["read"] == after["read"] == previous["read"]
        assert explicit["read"][1] == 0x2233 and explicit["read"] != previous["read"]
    elif fixture == "aligned-owner-in-array-mode":
        assert after["byte_ids"] == [None, high]
        assert before["same_aligned_ast"] and after["same_aligned_ast"]
        assert before["read"] == after["read"]
    elif fixture == "changed-origin":
        assert after["byte_ids"] == [low, None] and after["read"][1:3] == [0x4411, True]
        assert turns["erased_byte_lookup"]["lookup"] == high


def replay(row):
    name = row["unit"].removesuffix(".py").replace("_", "-")
    checker = ROOT / "rust/symbolic-array-memory-planning/verify.py"
    count = int(run(sys.executable, str(checker), "--replay", name))
    assert count == row["cases"], (name, count, row["cases"])
    return name, count


def main():
    assert run("git", "-C", str(ORIGINAL), "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", str(ORIGINAL), "status", "--porcelain=v1", "-uno")
    initial_status = run("git", "-C", str(ORIGINAL), "status", "--porcelain=v1")
    copied = HERE / "native-build/Release/triton.dll"
    assert digest(copied) == digest(ORACLE)

    inputs, observations = [], []
    for arch in ("arm32", "aarch64"):
        for fixture in FIXTURES:
            array = fixture in ("array-owners", "aligned-owner-in-array-mode")
            for base in (0x1000, (1 << 32) - 2 if array else (1 << 64) - 1):
                request = compact({"arch": arch, "fixture": fixture, "base": base})
                first = scenario(request)
                for _ in range(RUNS - 1):
                    assert scenario(request) == first, request
                rows = json.loads(first)
                assert_contract(fixture, rows)
                case = {"fn": "scenario", "args": [request]}
                inputs.append(case)
                observations.append({**case, "ok": first})
    for request in INVALID:
        assert scenario(request) == '"invalid request"'
        inputs.append({"fn": "scenario", "args": [request]})

    analysis = json.loads(run("rust-anything", "analyze", str(REFERENCE), "--lang", "python", "--json"))
    unit, = (unit for unit in analysis["units"] if unit["id"] == UNIT)
    assert unit["bridge"] == "pyo3" and unit["bridgeable"] == 1
    mapped = json.loads(run("rust-anything", "map", str(REFERENCE), "--crates", "rust", "--check", "--json"))
    native_only = {item["unit"] for item in mapped["not_ported"]}
    assert native_only <= {UNIT}
    retained = [item for item in mapped["ports"] if item["unit"] != UNIT]
    assert len(retained) == 22
    with ThreadPoolExecutor(max_workers=4) as pool:
        prior = dict(pool.map(replay, retained))
    assert initial_status == run("git", "-C", str(ORIGINAL), "status", "--porcelain=v1")

    freeze("inputs.jsonl", "".join(compact(row) + "\n" for row in inputs))
    freeze("observations.jsonl", "".join(compact(row) + "\n" for row in observations))
    source_inventory = {
        "commit": PIN,
        "native_dll_sha256": digest(ORACLE),
        "sources": {name: digest(ORIGINAL / name) for name in SOURCES},
    }
    freeze("source-inventory.json", json.dumps(source_inventory, indent=2) + "\n")
    report = {
        "checkpoint": "ADR-040 native planning",
        "native_scenarios": len(observations),
        "observations_per_run": sum(len(json.loads(row["ok"])) for row in observations),
        "identical_native_runs_per_scenario": RUNS,
        "architectures": ["arm32", "aarch64"],
        "exact_lookup_error": MISSING,
        "invalid_requests": len(INVALID),
        "prior_native_replays": prior,
        "prior_native_replay_total": sum(prior.values()),
        "analyzer_unit": unit,
        "rust_implementation_started": False,
    }
    freeze("validation.json", json.dumps(report, indent=2) + "\n")
    print(json.dumps({key: report[key] for key in (
        "native_scenarios", "observations_per_run", "identical_native_runs_per_scenario",
        "invalid_requests", "prior_native_replay_total",
    )}, indent=2))


if __name__ == "__main__":
    main()
