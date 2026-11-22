"""Rebuild and replay the ARM taint checkpoint and its existing consumers."""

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
AUDIT = ROOT / "rust/taint-engine-integration"
PLAN = ROOT / "rust/taint-engine-planning"
ORIGINAL = ROOT.parent / "Triton"
GATE = ROOT.parent / "rust-anything/target/debug/rust-anything.exe"
INDEPENDENT = {"aarch64.py", "architecture_values.py", "arm32.py", "arm_operands.py",
               "modes.py", "numeric.py", "symbolic_variable.py"}
SHADOW = "ferriton_taint_engine_shadow"
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_TAINT_ENGINE"


def run(*args):
    def invoke():
        return subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=900)

    result = invoke()
    output = result.stdout + result.stderr
    if result.returncode and os.name == "nt" and "installing " in output and "(os error 5)" in output:
        # A Windows DLL can briefly be locked while the bridge replaces it.
        sleep(1)
        result = invoke()
    if result.returncode:
        raise RuntimeError(f"{args!r}: {result.returncode}\n{(result.stdout + result.stderr)[-7000:]}")
    return result.stdout


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


def preservation():
    baseline = read(AUDIT / "baseline.json")
    files = {name: value for name, value in baseline["files"].items() if name not in baseline["approved_paths"]}
    for name, value in files.items():
        assert digest(ROOT / name) == value, name
    recording = read(AUDIT / "recording.json")
    for name, value in recording["sha256"].items():
        assert digest(UNIT / name) == value, name

    native = read(PLAN / "source-inventory.json")
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == native["commit"]
    assert run("git", "-C", ORIGINAL, "status", "--porcelain=v1") == read(PLAN / "baseline.json")["native_status"]
    locks = read(ROOT / "rust/source-lock.json")
    for name, value in (locks | native["sources"]).items():
        assert digest(ORIGINAL / name) == value, name
    for dll in (PLAN / "native-build/Release/triton.dll",
                ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"):
        assert digest(dll) == native["native_dll_sha256"], dll
    return {"prior_files": len(files), "source_lock_entries": len(locks),
            "approved_existing_paths": baseline["approved_paths"], "cases_recorded_before_port": recording["cases"]}


def native_retained(port):
    name = port["unit"]
    unit = name.removesuffix(".py").replace("_", "-")
    count = int(run(sys.executable, ROOT / "rust/symbolic-array-memory-planning/verify.py", "--replay", unit))
    assert count == port["cases"], name
    return name, count


def verify_port(port):
    name, crate = port["unit"], Path(port["crate"])
    checks = None
    if name in INDEPENDENT:
        run("rust-anything", "build", crate)
    else:
        gate = json.loads(run(GATE, "gate", crate, "--json"))
        assert gate["passed"] and all(check["passed"] for check in gate["checks"]), name
        checks = {check["name"]: check["detail"] for check in gate["checks"]}
    diff = json.loads(run("rust-anything", "diff", crate, "--json"))
    assert diff["passed"] == diff["total"] == port["cases"] and not diff["mismatches"], name
    print(f"{name} {diff['passed']}/{diff['total']}", flush=True)
    return name, diff["passed"], checks


def shadows(cases):
    sys.path.insert(0, str(UNIT / "shadow"))
    result = {}
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ["RUST_ANYTHING_MODE"] = "shadow" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[SWITCH] = "original"
        else:
            os.environ.pop(SWITCH, None)
        shadow = importlib.import_module(SHADOW)
        assert all(shadow.scenario(*case["args"]) == case["ok"] for case in cases)
        assert shadow.stats == {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
        result[mode] = {"passed": len(cases), **shadow.stats}
        del sys.modules[SHADOW]
    os.environ.pop(SWITCH, None)
    os.environ.pop("RUST_ANYTHING_MODE", None)
    return result


def main():
    tool = read(ROOT / "rust/path-constraint-integration/tool.json")
    assert digest(GATE) == tool["sha256"]
    keep = preservation()
    observations = rows(PLAN / "observations.jsonl")
    cases = rows(UNIT / "cases.jsonl")
    assert len(observations) == 463 and len(cases) == 674
    assert all(case in cases for case in observations)

    run("rust-anything", "build", UNIT)
    mapped = json.loads(run("rust-anything", "map", ROOT / "rust/reference", "--crates", ROOT / "rust",
                            "--check", "--json"))
    assert len(mapped["ports"]) == 27 and not mapped["not_ported"]
    retained = [port for port in mapped["ports"] if port["unit"] != "taint_engine.py"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        native = dict(pool.map(native_retained, retained))
    print(f"Retained native cases {sum(native.values()):,}", flush=True)
    gates, rust = {}, {}
    # Each adapter has an independent Cargo target directory.
    with ThreadPoolExecutor(max_workers=4) as pool:
        for name, passed, checks in pool.map(verify_port, mapped["ports"]):
            rust[name] = passed
            if checks is not None:
                gates[name] = checks

    shadow = shadows(cases)
    new = rust.pop("taint_engine.py")
    assert sum(native.values()) == sum(rust.values()) == 32034 and len(gates) == 20
    print(f"Shadow modes {len(shadow)} and gates {len(gates)}", flush=True)
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "test": ["test", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    workspace = {}
    for name, args in commands.items():
        output = run("cargo", *args)
        workspace[name] = {"passed": True}
        if name == "test":
            workspace[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        print(f"Workspace {name} passed", flush=True)
    tree = run("cargo", "tree", "-p", "ferriton-ast-foundation-core", "--edges", "normal", "--locked", "--offline")
    assert not any(name in tree.lower() for name in ("pyo3", "serde_json", "oracle"))
    bench = json.loads(run("rust-anything", "bench", UNIT, "--min-ms", "1000", "--json"))
    assert preservation() == keep
    report = {"passed": True, "checkpoint": "ADR-049 direct ARM TaintEngine",
              "new_diff": {"passed": new, "total": len(cases)}, "retained_cases": sum(rust.values()),
              "retained_native": native, "retained_rust": rust, "gates": gates, "shadows": shadow,
              "workspace": workspace, "bench": bench, "preservation": keep, "gate_tool": tool["version"],
              "binding_free_normal_dependencies": True}
    write(UNIT / "validation.json", report)
    print(json.dumps({key: report[key] for key in ("new_diff", "retained_cases", "workspace", "bench")}, indent=2))


if __name__ == "__main__":
    main()
