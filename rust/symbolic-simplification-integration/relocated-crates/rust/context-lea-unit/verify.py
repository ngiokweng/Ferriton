"""Verify the approved Context LEA unit without changing historical recordings."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import importlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/context-lea-integration"
PLAN = ROOT / "rust/context-lea-planning"
TOOL = AUDIT / "tool-target/debug/rust-anything.exe"
MIRROR = AUDIT / "relocated-crates"
SOURCES = AUDIT / "relocated-reference"
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_CONTEXT_LEA"


def read(path):
    """Decode an evidence document, including historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    """Decode JSONL using LF alone; recorded strings may contain Unicode line separators."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def write(path, value):
    """Write current implementation evidence as UTF-8 JSON."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def digest(path):
    """Return the actual byte fingerprint of an artifact."""
    return sha256(path.read_bytes()).hexdigest()


def run(*args, log=None, env=None):
    """Run a checked command and retain stdout and stderr for diagnosis."""
    result = subprocess.run([str(arg) for arg in args], cwd=ROOT, env=env,
                            capture_output=True, encoding="utf-8", errors="replace", timeout=1200)
    if log:
        path = AUDIT / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args!r}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def planner():
    """Load frozen replay helpers; replace only their obsolete production-preservation boundary."""
    spec = importlib.util.spec_from_file_location("lea_planner", PLAN / "verify.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.preserve = preserve
    return module


def preserve():
    """Check approved before-images, immutable recordings and the exact pinned native rebuild."""
    assert sys.version_info[:2] == (3, 14), "Use the isolated Python 3.14 runtime."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved_existing_paths"])
    for name, expected in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == expected, f"Prior artifact changed: {name}"
    recording = read(AUDIT / "recording.json")
    manifest_name = "rust/context-lea-unit/rust-anything.json"
    for name, expected in recording["sha256"].items():
        path = AUDIT / "recorded-manifest.json" if name == manifest_name else ROOT / name
        assert digest(path) == expected, f"Recording changed: {name}"
    manifest = read(UNIT / "rust-anything.json")
    size_sources = manifest.pop("size_sources")
    assert manifest == read(AUDIT / "recorded-manifest.json")
    assert size_sources == ["../reference/context_lea.py", "../context-lea-planning/native/observe.cpp"]
    native = read(PLAN / "source-inventory.json")
    source = ROOT / native["source_checkout"]
    assert run("git", "-C", source, "rev-parse", "HEAD").strip() == native["commit"]
    assert not run("git", "-C", source, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    for name, expected in (lock | native["sources"]).items():
        assert digest(source / name) == expected, name
    for path in (PLAN / "native-build/Release/triton.dll",
                 ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll",
                 ROOT / "rust/oracle-native/triton.pyd"):
        assert digest(path) == native["native_dll_sha256"]
    sibling = ROOT.parent / "Triton"
    assert run("git", "-C", sibling, "rev-parse", "HEAD").strip().startswith("3f8f04dc")
    assert not run("git", "-C", sibling, "status", "--porcelain=v1", "-uno")
    tool = read(AUDIT / "tool.json")
    build = read(AUDIT / "tool-build.json")
    assert digest(TOOL) == build["executable_sha256"]
    assert build["patch_sha256"] == tool["patch_sha256"]
    for name, hashes in tool["sources"].items():
        assert digest(AUDIT / "tool-source" / name) == hashes["patched"]
    assert digest(AUDIT / "tool.patch") == tool["patch_sha256"]
    return {"prior_files_preserved": len(baseline["files"]) - len(approved),
            "approved_paths_archived": sorted(approved), "source_lock_entries": len(lock),
            "frozen_plan_preserved": True, "recorded_before_production_edits": True}


def units():
    """Return all thirty verification units in this checkpoint."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == 30
    return found


def relocate():
    """Copy the workspace for gates, preserving every old manifest and generated evidence."""
    MIRROR.mkdir(parents=True, exist_ok=True)
    SOURCES.mkdir(parents=True, exist_ok=True)
    members = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))["workspace"]["members"]
    files = run("git", "ls-files", "--cached", "--others", "--exclude-standard", "-z").split("\0")
    for name in files:
        if name in ("Cargo.toml", "Cargo.lock") or name.startswith("rust/vendor/") or any(
                name.startswith(member + "/") for member in members):
            target = MIRROR / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
    relocation = []
    crlf = {"arm32.py", "symbolic_engine_copy.py", "symbolic_memory_area.py"}
    for unit in units():
        manifest = read(unit / "rust-anything.json")
        path = ROOT / "rust/reference" / manifest["unit"]
        content = path.read_bytes().replace(b"\r\n", b"\n")
        if path.name in crlf:
            content = content.replace(b"\n", b"\r\n")
        (SOURCES / path.name).write_bytes(content)
        copied = MIRROR / unit.relative_to(ROOT) / "rust-anything.json"
        manifest["size_sources"] = [str((unit / name).resolve()) for name in manifest.get("size_sources", [])]
        if not manifest["size_sources"]:
            del manifest["size_sources"]
        write(copied, manifest)
        relocation.append({"unit": path.name, "source_manifest_sha256": digest(unit / "rust-anything.json"),
                           "reference_sha256": digest(SOURCES / path.name),
                           "line_endings": "CRLF" if path.name in crlf else "LF"})
    write(AUDIT / "manifest-relocations.json", relocation)
    return os.environ | {"RUST_ANYTHING_SOURCE_ROOT": str(SOURCES),
                         "CARGO_TARGET_DIR": str(MIRROR / "target"), "CARGO_NET_OFFLINE": "true"}


def retained():
    """Replay all old cases in native code and freshly built Rust without rewriting their evidence."""
    helper = planner()
    run("cargo", "build", "--workspace", "--locked", "--offline", log="workspace-debug")
    prior = [path for path in units() if path != UNIT]

    def replay(path):
        name = path.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log=f"native-{name}"))
        rust = helper.rust_replay(path)
        assert rust == native["native"]
        print(f"Retained {name}: native and Rust {rust}/{rust}", flush=True)
        return name, native | {"rust": rust}

    with ThreadPoolExecutor(max_workers=3) as pool:
        result = dict(pool.map(replay, prior))
    assert len(result) == 29 and sum(row["rust"] for row in result.values()) == 33577
    return result


def gates():
    """Gate all old ports using isolated copies and byte-matched relocated source references."""
    env = relocate()
    mapped = json.loads(run(TOOL, "map", SOURCES, "--crates", MIRROR / "rust", "--check", "--json", env=env, log="map"))
    assert len(mapped["ports"]) == 30 and not mapped["not_ported"]
    write(AUDIT / "port-map.json", mapped)
    result = {}
    for unit in units():
        if unit == UNIT:
            continue
        copy = MIRROR / unit.relative_to(ROOT)
        report = json.loads(run(TOOL, "gate", copy, "--json", env=env, log=f"gate-{unit.name}"))
        write(AUDIT / "gates" / f"{unit.name}.json", report)
        assert report["passed"] and len(report["checks"]) == 12, unit.name
        result[unit.name] = {"passed": True, "checks": len(report["checks"])}
        print(f"Gate {unit.name}: 12/12", flush=True)
    preserve()
    return result


def shadows(cases):
    """Replay every call in old, shadow, new and per-unit original override modes."""
    sys.path.insert(0, str(UNIT / "shadow"))
    # The frozen helper imports its adapter with the same module name as the current one.
    sys.modules.pop("context_lea", None)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    result = {}
    saved = {key: os.environ.get(key) for key in (SWITCH, "RUST_ANYTHING_MODE")}
    try:
        for mode in ("old", "shadow", "new", "original-override"):
            os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
            if mode == "original-override":
                os.environ[SWITCH] = "original"
            else:
                os.environ.pop(SWITCH, None)
            module = importlib.import_module("ferriton_context_lea_shadow")
            assert all(module.scenario(*case["args"]) == case["ok"] for case in cases)
            assert module.stats == {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
            result[mode] = {"passed": len(cases), **module.stats}
            del sys.modules["ferriton_context_lea_shadow"]
    finally:
        for key, value in saved.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
    return result


def unit_check():
    """Verify the new native/Rust corpus, independent native expectations and complete gate."""
    helper = planner()
    cases = rows(UNIT / "cases.jsonl")
    frozen = rows(PLAN / "observations.jsonl")
    assert len(cases) == 471 and len(frozen) == 260 and all(row in cases for row in frozen)
    native = helper.native_cases()
    assert all(helper.scenario(*case["args"]) == case["ok"] for case in cases)
    run(TOOL, "build", UNIT, log="build")
    report = json.loads(run(TOOL, "diff", UNIT, "--json", log="diff"))
    assert report["passed"] == report["total"] == len(cases) and not report["failed"]
    write(AUDIT / "diff.json", report)
    gate = json.loads(run(TOOL, "gate", UNIT, "--json", log="gate"))
    assert gate["passed"] and len(gate["checks"]) == 12
    write(AUDIT / "gate.json", gate)
    if not (UNIT / "shadow/ferriton_context_lea_shadow.py").is_file():
        run(TOOL, "shadow", UNIT, log="shadow")
    shadow = shadows(cases)
    print("New unit: 471/471 native/Rust, 260 frozen, four shadow modes, gate 12/12", flush=True)
    return {"new_cases": len(cases), "frozen_cases": len(frozen), "native": native,
            "gate_checks": len(gate["checks"]), "shadows": shadow}


def workspace():
    """Run locked workspace verification and confirm the typed Context is binding-free."""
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
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="core-tree")
    assert not any(name in tree.lower() for name in ("pyo3", "oracle", "ferriton-context-lea"))
    return result


def main():
    """Run verification parts or assemble their evidence into the checkpoint report."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("retained", "unit", "gates", "workspace", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserved = preserve()
    if args.replay:
        print(json.dumps(planner().native_replay(args.replay)))
        return
    for name, action in (("retained", retained), ("unit", unit_check), ("gates", gates), ("workspace", workspace)):
        if args.part in (None, name):
            write(AUDIT / f"{name}.json", action())
    if args.part in (None, "report"):
        history = MIRROR / "rust/context-lea-unit/.rust-anything/diff-history.jsonl"
        history.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(UNIT / ".rust-anything/diff-history.jsonl", history)
        env = os.environ | {"RUST_ANYTHING_SOURCE_ROOT": str(SOURCES)}
        mapped = json.loads(run(TOOL, "map", SOURCES, "--crates", MIRROR / "rust",
                                "--check", "--json", env=env, log="map-final"))
        assert len(mapped["ports"]) == 30 and not mapped["not_ported"]
        assert all(port["last_diff"] == [port["cases"], port["cases"]] for port in mapped["ports"])
        write(AUDIT / "port-map.json", mapped)
        run(TOOL, "map", SOURCES, "--crates", MIRROR / "rust", "--check", "--write", env=env, log="map-write")
        shutil.copyfile(SOURCES / "rust/PORT_MAP.md", AUDIT / "PORT_MAP.md")
        bench_output = run(TOOL, "bench", UNIT, "--min-ms", "1000", log="bench")
        (AUDIT / "bench.txt").write_text(bench_output, encoding="utf-8", newline="\n")
        bench = read(UNIT / ".rust-anything/bench.json")
        write(AUDIT / "bench.json", bench)
        assert preserve() == preserved
        report = {"passed": True, "checkpoint": "ADR-055 Context LEA and memory-read callback refresh",
                  **read(AUDIT / "unit.json"), "retained": read(AUDIT / "retained.json"),
                  "retained_cases": 33577, "retained_gates": read(AUDIT / "gates.json"),
                  "workspace": read(AUDIT / "workspace.json"), "bench": bench,
                  "bench_verdict": bench_output.strip().split("\n")[-1],
                  "preservation": preserved, "gate_tool": read(AUDIT / "tool.json"),
                  "gate_tool_build": read(AUDIT / "tool-build.json"), "mapped_adapters": 30,
                  "binding_free_context_core": True, "known_behavior_differences": []}
        paths = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
                 "rust/ast-foundation-unit/src/port.rs", "rust/arm-context-core/tests/lea.rs",
                 "rust/context-lea-unit/src/port.rs", "rust/context-lea-unit/src/lib.rs",
                 "rust/context-lea-unit/Cargo.toml"]
        report["production_and_tests_sha256"] = {name: digest(ROOT / name) for name in paths}
        write(UNIT / "validation.json", report)
        print(json.dumps({key: value for key, value in report.items()
                          if key not in ("retained", "retained_gates", "gate_tool")}, indent=2))


if __name__ == "__main__":
    main()
