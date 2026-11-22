"""Reproduce the ADR-039 port, retained adapters, gates, shadow, and workspace checks."""
from hashlib import sha256
import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
UNIT = ROOT / "rust/symbolic-address-unit"
REFERENCE = ROOT / "rust/reference"
TOOL = ROOT.parent / "rust-anything/target/debug/rust-anything.exe"
RETAINED = [
    row["unit"].removesuffix(".py").replace("_", "-")
    for row in json.loads(
        (ROOT / "rust/symbolic-array-memory-planning/port-map.json").read_text(
            encoding="utf-8"
        )
    )["ports"]
]
DIRECT = [
    "architecture-values", "aarch64", "arm32", "concrete-cpu",
    "ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate",
    "ast-statement", "ast-array", "path-constraint", "instruction",
    "path-manager", "symbolic-registry", "symbolic-register",
    "symbolic-memory", "symbolic-array-memory",
]


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def save(name, value):
    (HERE / name).write_text(
        json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


def run(name, args):
    started = time.monotonic()
    result = subprocess.run(
        args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=900
    )
    output = result.stdout + result.stderr
    (HERE / f"{name}.log").write_text(output, encoding="utf-8")
    value = None
    try:
        value = json.loads(result.stdout)
    except ValueError:
        pass
    commands = read(HERE / "commands.json") if (HERE / "commands.json").exists() else {}
    commands[name] = {
        "command": args,
        "exit_code": result.returncode,
        "seconds": round(time.monotonic() - started, 3),
    }
    save("commands.json", commands)
    if result.returncode:
        raise RuntimeError(f"{name} failed ({result.returncode}): {output[-6000:]}")
    return value, output


def adapter():
    sys.path.insert(0, str(UNIT / "python"))
    port = importlib.import_module("ferriton_symbolic_address").scenario
    cases = [
        json.loads(row)
        for row in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()
        if row
    ]
    for number, case in enumerate(cases, 1):
        actual = port(*case["args"])
        assert actual == case["ok"], (number, case["args"][0][:200])
    return {"cases": len(cases), "passed": len(cases), "mismatches": 0}


def shadow():
    sys.path.insert(0, str(UNIT / "shadow"))
    cases = [
        json.loads(row)
        for row in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()
        if row
    ]
    results = {}
    for mode, override in (
        ("old", False), ("shadow", False), ("new", False), ("shadow", True)
    ):
        os.environ["RUST_ANYTHING_MODE"] = mode
        if override:
            os.environ["RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_ADDRESS"] = "original"
        else:
            os.environ.pop("RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_ADDRESS", None)
        sys.modules.pop("ferriton_symbolic_address_shadow", None)
        module = importlib.import_module("ferriton_symbolic_address_shadow")
        passed = sum(module.scenario(*case["args"]) == case["ok"] for case in cases)
        assert passed == len(cases)
        assert module.stats["mismatches"] == 0
        key = "original-override" if override else mode
        results[key] = {
            "passed": passed, "total": len(cases),
            "comparisons": module.stats["calls"],
            "mismatches": module.stats["mismatches"],
        }
        del sys.modules["ferriton_symbolic_address_shadow"]
    return results


def retained():
    results = {}
    total = 0
    for unit in RETAINED:
        crate = ROOT / f"rust/{unit}-unit"
        _, _ = run(f"build-{unit}", [str(TOOL), "build", str(crate)])
        diff, _ = run(f"diff-{unit}", [str(TOOL), "diff", str(crate), "--json"])
        assert diff["passed"] == diff["total"], (unit, diff)
        results[unit] = [diff["passed"], diff["total"]]
        total += diff["passed"]
        print(f"retained {unit}: {diff['passed']}/{diff['total']}", flush=True)
    return {"units": results, "cases": total}


def gates():
    recorded_tool = read(ROOT / "rust/path-constraint-integration/tool.json")
    assert sha256(TOOL.read_bytes()).hexdigest() == recorded_tool["sha256"]
    units = ["symbolic-address"] + DIRECT
    results = {}
    for unit in units:
        crate = ROOT / f"rust/{unit}-unit"
        gate, _ = run(f"gate-{unit}", [str(TOOL), "gate", str(crate), "--json"])
        assert gate["passed"] and all(row["passed"] for row in gate["checks"]), (unit, gate)
        results[unit] = {row["name"]: row["passed"] for row in gate["checks"]}
        print(f"gate {unit}: {len(gate['checks'])} checks pass", flush=True)
    return {"units": results, "all_passed": True}


def workspace():
    commands = (
        ("workspace-fmt", ["cargo", "fmt", "--all", "--", "--check"]),
        ("workspace-check", ["cargo", "check", "--workspace", "--all-targets", "--locked", "--offline"]),
        ("workspace-clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"]),
        ("workspace-test", ["cargo", "test", "--workspace", "--locked", "--offline"]),
        ("workspace-release", ["cargo", "build", "--workspace", "--release", "--locked", "--offline"]),
        ("isolated-core-test", ["cargo", "test", "-p", "ferriton-ast-foundation-core", "--locked", "--offline"]),
        ("isolated-observer-check", ["cargo", "check", "-p", "ferriton-ast-foundation-observer", "--no-default-features", "--features", "verification", "--locked", "--offline"]),
    )
    results = {}
    for name, command in commands:
        _, output = run(name, command)
        results[name] = {"passed": True, "tail": output[-1200:]}
        print(f"{name}: pass", flush=True)
    return results


def main():
    phases = sys.argv[1:] or ["adapter", "shadow", "retained", "gates", "workspace"]
    validation_path = HERE / "validation.json"
    report = (
        read(validation_path)
        if validation_path.exists()
        else {"passed": True, "checkpoint": "ADR-039 ARM LEA and symbolic array reads"}
    )
    report["passed"] = True
    report["checkpoint"] = "ADR-039 ARM LEA and symbolic array reads"
    for phase in phases:
        if phase == "adapter":
            report[phase] = adapter()
        elif phase == "shadow":
            report[phase] = shadow()
        elif phase == "retained":
            report[phase] = retained()
        elif phase == "gates":
            report[phase] = gates()
        elif phase == "workspace":
            report[phase] = workspace()
        else:
            raise SystemExit(f"unknown phase: {phase}")
        save("validation.json", report)
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
