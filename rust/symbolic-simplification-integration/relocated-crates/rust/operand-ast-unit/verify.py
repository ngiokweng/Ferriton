"""Reproduce the decorated operand checkpoint without rewriting prior evidence."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import importlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/operand-ast-integration"
PLAN = ROOT / "rust/operand-ast-planning"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
MIRROR = AUDIT / "relocated-crates"
SOURCES = AUDIT / "relocated-reference"
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_OPERAND_AST"
SIZE_SOURCES = ["../reference/operand_ast.py", "../operand-ast-planning/native/observe.cpp",
                "../operand-ast-planning/native/witness.cpp"]


def load(name, path):
    """Load a frozen helper under a unique name without modifying its source."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def read(path):
    """Decode JSON, allowing historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    """Split recordings only at LF, preserving Unicode separators in string inputs."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def write(path, value):
    """Write current implementation measurements separately from frozen evidence."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def digest(path):
    """Return an artifact's SHA-256 over its original bytes."""
    return sha256(path.read_bytes()).hexdigest()


def run(*args, log=None, env=None):
    """Run a checked process and preserve its complete output for diagnosis."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, env=env, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    if log:
        path = AUDIT / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6500:]}")
    return result.stdout


def preserve():
    """Check archived approved paths, all other old files, source pins and recordings."""
    assert sys.version_info[:2] == (3, 14), "Use the retained isolated Python 3.14 runtime."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    recording = read(AUDIT / "recording.json")
    for name, wanted in recording["sha256"].items():
        assert digest(ROOT / name) == wanted, name
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    native = read(PLAN / "source-inventory.json")
    source = ROOT / native["source_checkout"]
    assert run("git", "-C", source, "rev-parse", "HEAD").strip() == native["commit"]
    assert not run("git", "-C", source, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | native["sources"]).items():
        assert digest(source / name) == wanted, name
    for path in (PLAN / "native-build/Release/triton.dll",
                 ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll",
                 ROOT / "rust/oracle-native/triton.pyd"):
        assert digest(path) == native["native_dll_sha256"]
    assert digest(PLAN / "native-build/Release/operand_ast_oracle.dll") == native["observer_dll_sha256"]
    assert digest(PLAN / "native-build/Release/operand_ast_witness_oracle.dll") == read(PLAN / "supplemental-results.json")["observer_dll_sha256"]
    sibling = ROOT.parent / "Triton"
    assert run("git", "-C", sibling, "rev-parse", "HEAD").strip().startswith("3f8f04dc")
    assert not run("git", "-C", sibling, "status", "--porcelain=v1", "-uno")
    tool, build = read(TOOL_AUDIT / "tool.json"), read(TOOL_AUDIT / "tool-build.json")
    assert digest(TOOL) == build["executable_sha256"]
    assert digest(TOOL_AUDIT / "tool.patch") == build["patch_sha256"] == tool["patch_sha256"]
    for name, hashes in tool["sources"].items():
        assert digest(TOOL_AUDIT / "tool-source" / name) == hashes["patched"]
    return {"prior_files_preserved": len(baseline["files"]) - len(approved),
            "approved_before_images": len(approved), "source_lock_entries": len(lock),
            "recorded_before_production_edits": True, "generated_wrappers_preserved": True}


def units():
    """Return the thirty retained bridges and this one new bridge."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == 31
    return found


def common():
    """Reuse audited workspace/relocation routines with this checkpoint's own paths."""
    module = load("operand_common", ROOT / "rust/context-lea-unit/verify.py")
    for name in ("UNIT", "ROOT", "AUDIT", "PLAN", "TOOL", "MIRROR", "SOURCES"):
        setattr(module, name, globals()[name])
    module.units = units
    module.preserve = preserve
    return module


def legacy():
    """Retain the verified native replay logic, replacing only the preservation boundary."""
    module = load("operand_retained", ROOT / "rust/context-lea-planning/verify.py")
    module.preserve = preserve
    return module


def retained():
    """Freshly rebuild and replay all 34,048 retained native/Rust cases."""
    run("cargo", "build", "--workspace", "--locked", "--offline", log="workspace-debug")
    helper = legacy()

    def replay(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log="native-" + name))
        count = helper.rust_replay(unit)
        assert count == native["native"]
        print(f"Retained {name}: native/Rust {count}/{count}", flush=True)
        return name, native | {"rust": count}

    with ThreadPoolExecutor(max_workers=3) as pool:
        result = dict(pool.map(replay, [unit for unit in units() if unit != UNIT]))
    assert len(result) == 30 and sum(row["rust"] for row in result.values()) == 34048
    return {"adapters": 30, "native_cases": 34048, "rust_cases": 34048, "replays": result}


def shadows(cases):
    """Replay the entire corpus in old, shadow, new and per-unit original modes."""
    sys.path[:0] = [str(UNIT / "shadow"), str(ROOT / "rust/reference")]
    sys.modules.pop("operand_ast", None)
    result = {}
    saved = {key: os.environ.get(key) for key in (SWITCH, "RUST_ANYTHING_MODE")}
    try:
        for mode in ("old", "shadow", "new", "original-override"):
            os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
            if mode == "original-override":
                os.environ[SWITCH] = "original"
            else:
                os.environ.pop(SWITCH, None)
            module = importlib.import_module("ferriton_operand_ast_shadow")
            assert all(module.scenario(*case["args"]) == case["ok"] for case in cases)
            assert module.stats == {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
            result[mode] = {"passed": len(cases), **module.stats}
            del sys.modules["ferriton_operand_ast_shadow"]
    finally:
        for key, value in saved.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
    return result


def unit_check():
    """Check frozen native/model expectations, exact Rust diff, shadows and gate."""
    planner = load("operand_planner", PLAN / "verify.py")
    planner.preserve = preserve
    planner.native_cases()
    planner.supplemental()
    cases = rows(UNIT / "cases.jsonl")
    assert cases == rows(PLAN / "observations.jsonl") + rows(PLAN / "supplemental-observations.jsonl")
    assert len(cases) == 4917
    run(TOOL, "build", UNIT, log="build")
    diff = json.loads(run(TOOL, "diff", UNIT, "--json", log="diff"))
    assert diff["passed"] == diff["total"] == 4917 and not diff["failed"]
    write(AUDIT / "diff.json", diff)
    gate = json.loads(run(TOOL, "gate", UNIT, "--json", log="gate"))
    assert gate["passed"] and len(gate["checks"]) == 12
    write(AUDIT / "gate.json", gate)
    run(TOOL, "shadow", UNIT, log="shadow")
    shadow = shadows(cases)
    print("New unit: 4917/4917, gate 12/12, four shadow modes", flush=True)
    return {"cases": 4917, "gate_checks": 12, "shadows": shadow}


def benchmark():
    """Measure the fixture after compilation and replay processes have exited."""
    bench_text = run(TOOL, "bench", UNIT, "--min-ms", 1000, log="bench")
    bench = read(UNIT / ".rust-anything/bench.json")
    (AUDIT / "bench.txt").write_text(bench_text, encoding="utf-8", newline="\n")
    print(bench_text, flush=True)
    return {"measurements": bench, "verdict": bench_text.strip().split("\n")[-1]}


def gates():
    """Run every retained gate on copies with byte-matched relocated references."""
    env = common().relocate()
    result = {}
    for unit in units():
        if unit == UNIT:
            continue
        report = json.loads(run(TOOL, "gate", MIRROR / unit.relative_to(ROOT), "--json",
                                env=env, log="gate-" + unit.name))
        write(AUDIT / "gates" / f"{unit.name}.json", report)
        assert report["passed"] and len(report["checks"]) == 12, unit.name
        result[unit.name] = {"passed": True, "checks": 12}
        print(f"Gate {unit.name}: 12/12", flush=True)
    return result


def report():
    """Assemble the final measured checkpoint, preserving all earlier evidence."""
    # The new gate's diff ran in the real workspace; copy its receipt for map inspection.
    history = MIRROR / "rust/operand-ast-unit/.rust-anything/diff-history.jsonl"
    history.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(UNIT / ".rust-anything/diff-history.jsonl", history)
    env = os.environ | {"RUST_ANYTHING_SOURCE_ROOT": str(SOURCES)}
    mapped = json.loads(run(TOOL, "map", SOURCES, "--crates", MIRROR / "rust", "--check", "--json",
                            env=env, log="map"))
    assert len(mapped["ports"]) == 31 and not mapped["not_ported"]
    assert sum(port["cases"] for port in mapped["ports"]) == 38965
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert all(port["last_diff"] == [port["cases"], port["cases"]] for port in mapped["ports"])
    write(AUDIT / "port-map.json", mapped)
    run(TOOL, "map", SOURCES, "--crates", MIRROR / "rust", "--check", "--write", env=env, log="map-write")
    shutil.copyfile(SOURCES / "rust/PORT_MAP.md", AUDIT / "PORT_MAP.md")
    result = {"passed": True, "checkpoint": "ADR-057 decorated ARM operand AST implementation",
              "unit": read(AUDIT / "unit.json"), "retained": read(AUDIT / "retained.json"),
              "retained_gates": read(AUDIT / "gates.json"), "workspace": read(AUDIT / "workspace.json"),
              "bench": read(AUDIT / "bench.json"),
              "preservation": preserve(), "mapped_adapters": 31, "total_recorded_cases": 38965,
              "native_scenarios": 4744, "independent_semantic_rows_per_pass": 6933,
              "exact_printer_rows_per_pass": 13656, "native_runs_per_request": 10,
              "known_behavior_differences": [], "binding_free_production": True,
              "gate_tool": read(TOOL_AUDIT / "tool.json"), "gate_tool_build": read(TOOL_AUDIT / "tool-build.json")}
    names = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
             "rust/ast-foundation-unit/src/port.rs", "rust/arm-context-core/tests/operand_ast.rs",
             "rust/ast-foundation-core/tests/operand_ast.rs", "rust/operand-ast-unit/src/port.rs",
             "rust/operand-ast-unit/src/lib.rs", "rust/operand-ast-unit/Cargo.toml",
             "rust/operand-ast-unit/.gitattributes",
             "rust/operand-ast-unit/verify.py", "rust/reference/operand_ast.py",
             "rust/operand-ast-unit/shadow/ferriton_operand_ast_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md",
            "rust/operand-ast-unit/CHECKPOINT.md", "rust/operand-ast-integration/AUDIT.md"]
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in docs}
    evidence = sorted(path for path in AUDIT.rglob("*") if path.is_file()
                      and not {"before", "logs", "relocated-crates", "relocated-reference", "__pycache__"}.intersection(path.relative_to(AUDIT).parts)
                      and path.suffix != ".log")
    result["evidence_sha256"] = {path.relative_to(AUDIT).as_posix(): digest(path) for path in evidence}
    write(UNIT / "validation.json", result)
    print(json.dumps({key: value for key, value in result.items()
                      if key not in ("retained", "retained_gates", "sources_and_tests_sha256", "gate_tool")}, indent=2))


def main():
    """Run parts in separate processes so Windows DLL loading cannot block later builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("workspace", "retained", "unit", "gates", "bench", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
        return
    if args.part is None:
        for part in ("workspace", "retained", "unit", "gates", "bench", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)
        return
    actions = {"workspace": lambda: common().workspace(), "retained": retained,
               "unit": unit_check, "gates": gates, "bench": benchmark, "report": report}
    result = actions[args.part]()
    if result is not None:
        write(AUDIT / f"{args.part}.json", result)


if __name__ == "__main__":
    main()
