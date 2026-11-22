"""Rebuild and replay the memory-removal unit and the shared registry's consumers."""

from hashlib import sha256
import importlib
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
from time import perf_counter_ns

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
REFERENCE = ROOT / "rust/reference"
PLANNING = ROOT / "rust/symbolic-memory-removal-planning"
TOOL = ROOT.parent / "rust-anything/target/debug/rust-anything.exe"
NAME = "symbolic_memory_removal.py"
SHADOW = UNIT / "shadow/ferriton_symbolic_memory_removal_shadow.py"


def run(*command):
    result = subprocess.run(command, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=900)
    if result.returncode:
        raise RuntimeError(f"{command!r}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]


def gate(crate):
    outcome = json.loads(run(TOOL, "gate", crate, "--json"))
    assert outcome["passed"] and all(item["passed"] for item in outcome["checks"]), crate
    return {item["name"]: item["detail"] for item in outcome["checks"]}


def shadow(cases):
    sys.path.insert(0, str(UNIT / "shadow"))
    override = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_MEMORY_REMOVAL"
    name = "ferriton_symbolic_memory_removal_shadow"
    results = {}
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ["RUST_ANYTHING_MODE"] = mode if mode != "original-override" else "shadow"
        if mode == "original-override":
            os.environ[override] = "original"
        else:
            os.environ.pop(override, None)
        module = importlib.import_module(name)
        assert all(module.scenario(*case["args"]) == case["ok"] for case in cases)
        assert module.stats == {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
        results[mode] = {"passed": len(cases), **module.stats}
        del sys.modules[name]
    return results


def bench_observed(fixtures):
    from symbolic_memory_removal import scenario as original
    from ferriton_symbolic_memory_removal import scenario as rust

    prepared = [case["args"][0] for case in fixtures]
    rounds = 800

    def measure(scenario):
        for request in prepared:
            scenario(request)
        start = perf_counter_ns()
        for _ in range(rounds):
            for request in prepared:
                scenario(request)
        return (perf_counter_ns() - start) / (rounds * len(prepared))

    orig, port = [], []
    for _ in range(5):
        orig.append(measure(original))
        port.append(measure(rust))
    native_ns, rust_ns = statistics.median(orig), statistics.median(port)
    return {
        "cases": len(fixtures), "native_ns": native_ns, "rust_ns": rust_ns,
        "speedup": native_ns / rust_ns,
    }


def main():
    recorded_tool = json.loads((ROOT / "rust/path-constraint-integration/tool.json").read_text())
    tool_hash = sha256(TOOL.read_bytes()).hexdigest()
    assert tool_hash == recorded_tool["sha256"], "Unexpected rust-anything build"
    run(TOOL, "build", UNIT)
    diff = json.loads(run(TOOL, "diff", UNIT, "--json"))
    cases = rows(UNIT / "cases.jsonl")
    fixtures = rows(PLANNING / "observations.jsonl")
    assert diff["passed"] == diff["total"] == len(cases)
    by_request = {case["args"][0]: case["ok"] for case in cases}
    assert all(by_request[case["args"][0]] == case["ok"] for case in fixtures)
    print(f"New adapter: {len(cases)}/{len(cases)}", flush=True)

    mapped = json.loads(run(TOOL, "map", REFERENCE, "--crates", ROOT / "rust", "--check", "--json"))
    assert len(mapped["ports"]) == 23 and not mapped["not_ported"]
    retained, gates = {}, {}
    for entry in mapped["ports"]:
        name = entry["unit"]
        crate = Path(entry["crate"])
        manifest = (crate / "Cargo.toml").read_text(encoding="utf-8")
        port = (crate / "src/port.rs").read_text(encoding="utf-8")
        if name != NAME:
            run(TOOL, "build", crate)
            outcome = json.loads(run(TOOL, "diff", crate, "--json"))
            assert outcome["passed"] == outcome["total"] == entry["cases"], name
            retained[name] = outcome["passed"]
        if (
            name == "ast_foundation.py"
            or "ferriton-ast-foundation-" in manifest
            or "ast-foundation-unit/src/port.rs" in port
        ):
            gates[name] = gate(crate)
        print(f"Verified {name}", flush=True)

    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "tests": ["test", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
        "typed_core": ["test", "-p", "ferriton-ast-foundation-core", "--test", "symbolic_memory_removal", "--locked", "--offline"],
    }
    workspace = {}
    for name, args in commands.items():
        output = run("cargo", *args)
        workspace[name] = {"passed": True}
        if name in ("tests", "typed_core"):
            workspace[name]["tests_passed"] = sum(
                int(count) for count in re.findall(r"test result: ok\. (\d+) passed", output)
            )
        print(f"Workspace {name}: passed", flush=True)

    # On Windows, importing the extension locks its file until the process exits.
    if not SHADOW.is_file():
        run(TOOL, "shadow", UNIT)
    shadows = shadow(cases)
    print("Four shadow modes pass", flush=True)

    report = {
        "checkpoint": "ARM symbolic memory expression removal",
        "tool_sha256": tool_hash,
        "diff": {"passed": diff["passed"], "total": diff["total"], "frozen_native_observations": len(fixtures)},
        "retained": {"cases": sum(retained.values()), "units": retained},
        "gates": gates,
        "shadow": shadows,
        "workspace": workspace,
        "bench": json.loads(run(TOOL, "bench", UNIT, "--min-ms", "1000", "--json")),
        "bench_native_fixtures": bench_observed(fixtures),
    }
    (UNIT / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Retained {sum(retained.values())} cases. {len(gates)} gates pass.", flush=True)
    print(json.dumps({"bench": report["bench"], "bench_native_fixtures": report["bench_native_fixtures"]}, indent=2))


if __name__ == "__main__":
    main()
