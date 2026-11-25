"""Validate F1 as one capability without modifying historical verification receipts."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from types import SimpleNamespace

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
FIXTURES = ROOT / "rust/aarch64-dataflow-fixtures"
AUDIT = ROOT / "rust/aarch64-dataflow-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def read(path):
    """Read one UTF-8 JSON evidence document."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    """Read JSONL using LF only, preserving Unicode line separators inside values."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8-sig").split("\n") if line]


def write(path, value):
    """Write a current milestone receipt without changing historical evidence."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Return the byte fingerprint of a source, recording or build artifact."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(name, path):
    """Load a retained helper under an isolated name; do not execute its main."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def run(*args, log):
    """Run a checked command, keeping its complete output in the new milestone."""
    if args[0] == "rust-anything":
        args = (TOOL, *args[1:])
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace")
    output = result.stdout + result.stderr
    destination = AUDIT / "logs" / (log + ".log")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(output, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{log}: exit {result.returncode}\n{output[-5000:]}")
    return result.stdout


def units():
    """Return the actual root verification packages, excluding archived copies."""
    return sorted(p.parent for p in (ROOT / "rust").glob("*-unit/rust-anything.json"))


def preserve():
    """Verify sealed recordings, generated bindings and native input/source pins."""
    assert sys.version.split()[0] == "3.14.6", "Use the retained isolated Python."
    before = read(FIXTURES / "native-baseline.json")["sha256"]
    for name, wanted in before.items():
        if name in ("rust/arm-context-core/src/lib.rs", "rust/reference/aarch64_dataflow.py"):
            continue
        assert digest(ROOT / name) == wanted, name
    refresh = read(FIXTURES / "recording-refresh.json")
    assert digest(FIXTURES / "adapter-before-helper-extraction.py") == refresh["old_adapter_sha256"] == before["rust/reference/aarch64_dataflow.py"]
    assert digest(ROOT / "rust/reference/aarch64_dataflow.py") == refresh["new_adapter_sha256"]
    assert digest(UNIT / "cases.jsonl") == refresh["cases_sha256_before_and_after"]
    seal = read(FIXTURES / "recording-seal.json")
    assert digest(UNIT / "cases.jsonl") == seal["rust/aarch64-dataflow-unit/cases.jsonl"]
    assert digest(UNIT / "src/lib.rs") == seal["rust/aarch64-dataflow-unit/src/lib.rs"]
    # The entry tree had only the ADR-112 documentation changes. Check tracked
    # historical artifacts directly against Git rather than copying the tree.
    changed = run("git", "diff", "--name-only", log="preservation-diff").splitlines()
    allowed = {"Cargo.toml", "Cargo.lock", "rust/arm-context-core/Cargo.toml", "rust/arm-context-core/src/lib.rs",
               "rust/DECISIONS.md", "rust/HANDOFF.md", "rust/MAP.md", "rust/semantics-plan.md"}
    assert set(changed) <= allowed, set(changed) - allowed


def legacy():
    """Reuse retained native/multi-export replay with the current preservation boundary."""
    previous = load("f1_retained_mechanics", ROOT / "rust/ir-nop-unit/verify.py")
    previous.preserve = preserve
    return previous.legacy()


def workspace():
    """Run the full integration milestone's locked workspace checks and builds."""
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "tests": ["test", "--workspace", "--locked", "--offline"],
        "debug": ["build", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    results = {}
    for name, command in commands.items():
        output = run("cargo", *command, log="workspace-" + name)
        results[name] = {"passed": True}
        if name == "tests":
            # Cargo writes status to stderr and test summaries to stdout.
            results[name]["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        print("Workspace " + name + " passed", flush=True)
    write(AUDIT / "workspace.json", results)


def retained():
    """Freshly replay all retained native and rebuilt Rust corpora at this milestone."""
    assert read(AUDIT / "workspace.json")["debug"]["passed"]
    helper = legacy()

    def replay(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log="native-" + name))
        count = helper.rust_replay(unit)
        assert native["native"] == count
        print(f"Retained {name}: {count}/{count}", flush=True)
        return name, native | {"rust": count}

    with ThreadPoolExecutor(max_workers=3) as pool:
        result = dict(pool.map(replay, [p for p in units() if p != UNIT]))
    write(AUDIT / "retained.json", {"adapters": len(result), "cases": sum(r["rust"] for r in result.values()), "replays": result})


def unit_check():
    """Require a fresh exact diff/gate and all four shadow modes for the capability."""
    diff = json.loads(run("rust-anything", "diff", UNIT, "--json", log="diff"))
    write(AUDIT / "diff.json", diff)
    assert diff["total"] == diff["passed"] and not diff["failed"]
    gate = json.loads(run("rust-anything", "gate", UNIT, "--json", log="gate"))
    write(AUDIT / "gate.json", gate)
    assert gate["passed"]
    run("rust-anything", "shadow", UNIT, log="shadow-generate")
    cases = rows(UNIT / "cases.jsonl")
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python"), str(ROOT / "rust/reference")]
    module_name = "ferriton_aarch64_dataflow_shadow"
    switch = "RUST_ANYTHING_UNIT_FERRITON_AARCH64_DATAFLOW"
    results = {}
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[switch] = "original"
        sys.modules.pop(module_name, None)
        shadow = importlib.import_module(module_name)
        assert all(getattr(shadow, c["fn"])(*c["args"]) == c["ok"] for c in cases)
        assert shadow.stats["mismatches"] == 0
        results[mode] = dict(cases=len(cases), **shadow.stats)
    write(AUDIT / "shadows.json", results)
    print(f"F1: {len(cases)} exact cases, gate and four shadow modes pass", flush=True)


def measured_map():
    """Reuse the map's source-pin recovery without rewriting historical originals."""
    helper = load("f1_map_mechanics", ROOT / "rust/memory-concretization-planning/verify.py")
    helper.HERE, helper.ROOT = AUDIT, ROOT
    helper.units = units
    helper.ADAPTERS = len(units())
    helper.CASES = sum(len(rows(p / "cases.jsonl")) for p in units())
    helper.run = run
    helper.freeze = lambda name, value: write(AUDIT / name, value)
    def stage(source, destination):
        """Hardlink read-only corpora; copy sources that need line-ending recovery."""
        source, destination = Path(source), Path(destination)
        if source.name in ("cases.jsonl", "recorded-from.json", "port.rs", "diff-history.jsonl"):
            if not destination.exists():
                os.link(source, destination)
            return destination
        return shutil.copyfile(source, destination)
    helper.shutil = SimpleNamespace(copyfile=stage)
    helper.measured_map()


def report():
    """Combine completed phase receipts and bind them to the current implementation."""
    preserve()
    sources = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/Cargo.toml",
               "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/execution.rs",
               "rust/arm-context-core/tests/aarch64_dataflow.rs", "rust/aarch64-dataflow-unit/src/port.rs",
               "rust/aarch64-dataflow-unit/src/lib.rs", "rust/aarch64-dataflow-unit/Cargo.toml",
               "rust/reference/aarch64_dataflow.py"]
    write(AUDIT / "validation.json", {"passed": True, "capability": "F1 AArch64 integer data-flow blocks",
        "cases": len(rows(UNIT / "cases.jsonl")), "gate": read(AUDIT / "gate.json"),
        "workspace": read(AUDIT / "workspace.json"), "retained": read(AUDIT / "retained.json"),
        "shadows": read(AUDIT / "shadows.json"), "bench": read(AUDIT / "bench.json"),
        "map_adapters": len(read(AUDIT / "measured-port-map.json")["ports"]),
        "source_sha256": {name: digest(ROOT / name) for name in sources}})


def main():
    """Run isolated phases so loaded DLLs never block subsequent compilation."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("workspace", "retained", "unit", "bench", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
        return
    preserve()
    if args.phase:
        if args.phase == "bench":
            write(AUDIT / "bench.json", json.loads(run("rust-anything", "bench", UNIT, "--json", log="bench")))
        else:
            {"workspace": workspace, "retained": retained, "unit": unit_check, "map": measured_map, "report": report}[args.phase]()
        return
    for phase in ("workspace", "retained", "unit", "bench", "map"):
        output = run(sys.executable, __file__, "--phase", phase, log="phase-" + phase)
        print(output, end="", flush=True)
    report()


if __name__ == "__main__":
    main()
