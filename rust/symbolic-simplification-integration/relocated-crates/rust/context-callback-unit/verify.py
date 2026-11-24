"""Verify the ARM Context unit and replay the retained Rust ports."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import importlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from time import sleep

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
PLAN = ROOT / "rust/context-callback-planning"
AUDIT = ROOT / "rust/context-callback-integration"
ORIGINAL = ROOT.parent / "Triton"
TOOL = ROOT.parent / "rust-anything/target/debug/rust-anything.exe"
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_CONTEXT_CALLBACK"


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def run(*args, log=None):
    def invoke():
        return subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=1200)

    result = invoke()
    output = result.stdout + result.stderr
    if result.returncode and os.name == "nt" and "installing " in output and "(os error 5)" in output:
        sleep(1)
        result = invoke()
        output = result.stdout + result.stderr
    if log:
        path = AUDIT / log
        path.parent.mkdir(parents=True, exist_ok=True)
        path.with_suffix(".log").write_text(output, encoding="utf-8", newline="\n")
        if "--json" in args:
            path.with_suffix(".json").write_text(result.stdout, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args!r}: {result.returncode}\n{output[-6000:]}")
    return result.stdout


def preserve():
    baseline = read(PLAN / "baseline.json")
    recording = read(AUDIT / "recording.json")
    changed = set(recording["approved_existing_paths"])
    for name, expected in baseline["files"].items():
        path = ROOT / name
        if name in baseline["docs"]:
            path = PLAN / "before" / name
            assert (AUDIT / "before" / name).is_file()
        elif name in changed:
            path = AUDIT / "before" / name
        assert digest(path) == expected, name
    for name, expected in recording["sha256"].items():
        assert digest(ROOT / name) == expected, name
    native = read(PLAN / "source-inventory.json")
    lock = read(ROOT / "rust/source-lock.json")
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == native["commit"]
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    for name, expected in (lock | native["sources"]).items():
        assert digest(ORIGINAL / name) == expected, name
    for dll in (PLAN / "native-build/Release/triton.dll",
                ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"):
        assert digest(dll) == native["native_dll_sha256"]
    for name, expected in read(PLAN / "validation.json")["artifacts_sha256"].items():
        assert digest(PLAN / name) == expected, name
    return {"prior_files": len(baseline["files"]) - len(changed),
            "archived_paths": sorted(changed), "source_lock_entries": len(lock)}


def diff(crate, count, log):
    report = json.loads(run(TOOL, "diff", crate, "--json", log=log))
    assert report["passed"] == report["total"] == count
    assert not (report["failed"] or report["missing"] or report["mismatches"])
    return report["passed"]


def native_replay(unit):
    verifier = ROOT / "rust/symbolic-array-memory-planning/verify.py"
    return int(run(sys.executable, verifier, "--replay", unit))


def retained():
    mapped = json.loads(run(TOOL, "map", ROOT / "rust/reference", "--crates", ROOT / "rust",
                            "--check", "--json", log="map"))
    assert len(mapped["ports"]) == 29 and not mapped["not_ported"]
    prior = [port for port in mapped["ports"] if port["unit"] != "context_callback.py"]

    def replay(port):
        name = port["unit"]
        unit = name.removesuffix(".py").replace("_", "-")
        crate = ROOT / "rust" / f"{unit}-unit"
        native = native_replay(unit)
        assert native == port["cases"], name
        run(TOOL, "build", crate, log=f"retained/build-{unit}")
        rust = diff(crate, native, f"retained/diff-{unit}")
        print(f"{name} native and Rust {rust}/{native}", flush=True)
        return name, {"native": native, "rust": rust}

    with ThreadPoolExecutor(max_workers=4) as pool:
        items = dict(pool.map(replay, prior))
    assert sum(row["native"] for row in items.values()) == 33124
    return items


def shadows(cases):
    sys.path.insert(0, str(UNIT / "shadow"))
    name = "ferriton_context_callback_shadow"
    result = {}
    try:
        for mode in ("old", "shadow", "new", "original-override"):
            os.environ["RUST_ANYTHING_MODE"] = "shadow" if mode == "original-override" else mode
            if mode == "original-override":
                os.environ[SWITCH] = "original"
            else:
                os.environ.pop(SWITCH, None)
            module = importlib.import_module(name)
            assert all(module.scenario(*case["args"]) == case["ok"] for case in cases)
            assert module.stats == {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
            result[mode] = {"passed": len(cases), **module.stats}
            del sys.modules[name]
    finally:
        os.environ.pop(SWITCH, None)
        os.environ.pop("RUST_ANYTHING_MODE", None)
    return result


def unit():
    cases = rows(UNIT / "cases.jsonl")
    frozen = rows(PLAN / "observations.jsonl")
    assert len(cases) == 453 and len(frozen) == 242 and all(row in cases for row in frozen)
    assert native_replay("context-callback") == len(cases)
    run(TOOL, "build", UNIT, log="build")
    passed = diff(UNIT, len(cases), "diff")
    run(TOOL, "shadow", UNIT, log="shadow")
    gate = json.loads(run(TOOL, "gate", UNIT, "--json", log="gate"))
    assert gate["passed"] and len(gate["checks"]) == 12
    shadow = shadows(cases)
    print(f"Unit {passed}/{len(cases)}, four shadow modes and 12 gate checks", flush=True)
    return {"new_diff": {"passed": passed, "total": len(cases)}, "frozen_cases": len(frozen),
            "shadows": shadow, "gate": {check["name"]: check["detail"] for check in gate["checks"]}}


def workspace():
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "test": ["test", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    result = {}
    for name, args in commands.items():
        output = run("cargo", *args, log=f"workspace-{name}")
        result[name] = {"passed": True}
        if name == "test":
            result[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        print(f"Workspace {name} passed", flush=True)
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal",
               "--locked", "--offline", log="context-core-tree")
    assert not any(name in tree.lower() for name in ("pyo3", "oracle", "ferriton-context-callback"))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("retained", "unit", "workspace", "report"))
    selected = parser.parse_args().part
    tool = read(ROOT / "rust/path-constraint-integration/tool.json")
    assert digest(TOOL) == tool["sha256"]
    preserved = preserve()
    actions = {"retained": retained, "workspace": workspace, "unit": unit}
    for name, action in actions.items():
        if selected in (None, name):
            write(AUDIT / f"{name}.json", action())
    if selected in (None, "report"):
        bench = json.loads(run(TOOL, "bench", UNIT, "--min-ms", "1000", "--json", log="bench"))
        assert preserve() == preserved
        report = {
            "passed": True, "checkpoint": "ARM Context lifecycle and direct concrete callbacks",
            **read(AUDIT / "unit.json"),
            "retained": read(AUDIT / "retained.json"), "retained_cases": 33124,
            "workspace": read(AUDIT / "workspace.json"), "bench": bench,
            "preservation": preserved, "gate_tool": tool["version"],
            "binding_free_context_core": True,
        }
        write(UNIT / "validation.json", report)


if __name__ == "__main__":
    main()
