"""Prove the approved copy unit without changing its frozen planning evidence."""

from concurrent.futures import ThreadPoolExecutor
import difflib
from hashlib import sha256
import importlib
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import zipfile

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
PLANNING = ROOT / "rust/symbolic-engine-copy-planning"
AUDIT = ROOT / "rust/symbolic-engine-copy-integration"
REFERENCE = ROOT / "rust/reference"
ORIGINAL = ROOT.parent / "Triton"
TOOL = ROOT.parent / "rust-anything/target/debug/rust-anything.exe"
SHADOW_NAME = "ferriton_symbolic_engine_copy_shadow"
SHADOW_SWITCH = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_ENGINE_COPY"
APPROVED = {
    "Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs",
    "rust/architecture-values-unit/src/port.rs",
    "rust/ast-foundation-core/tests/symbolic_register.rs",
    "rust/DECISIONS.md", "rust/HANDOFF.md", "rust/MAP.md", "rust/GLOSSARY.md",
    "rust/PORT_MAP.md",
}


def run(*args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=900)
    if result.returncode:
        raise RuntimeError(f"{args!r}: {result.returncode}\n{(result.stdout + result.stderr)[-7000:]}")
    return result.stdout


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]


def outcome(*args):
    return json.loads(run(TOOL, *args, "--json"))


def preservation():
    baseline = json.loads((AUDIT / "baseline.json").read_text(encoding="utf-8"))["files"]
    preserved = 0
    for name, fingerprint in baseline.items():
        if name not in APPROVED:
            assert digest(ROOT / name) == fingerprint, f"Unrelated file changed: {name}"
            preserved += 1
    with zipfile.ZipFile(AUDIT / "before.zip") as archive:
        assert set(archive.namelist()) == APPROVED
        delta = []
        for name in sorted(APPROVED):
            before = archive.read(name)
            assert sha256(before).hexdigest() == baseline[name], name
            delta.extend(difflib.unified_diff(
                before.decode("utf-8").replace("\r\n", "\n").splitlines(keepends=True),
                (ROOT / name).read_text(encoding="utf-8").splitlines(keepends=True),
                fromfile=f"before/{name}", tofile=f"after/{name}"))
        (AUDIT / "approved.diff").write_text("".join(delta), encoding="utf-8")
    recorded = json.loads((AUDIT / "recording.json").read_text(encoding="utf-8"))
    for name, fingerprint in recorded["sha256"].items():
        if name != "rust-anything.json":
            assert digest(UNIT / name) == fingerprint, f"Recording/generated bridge changed: {name}"
    config = json.loads((UNIT / "rust-anything.json").read_text(encoding="utf-8"))
    assert config["size_sources"] == ["../reference/symbolic_engine_copy.py", "../symbolic-engine-copy-planning/native/observe.cpp"]
    inventory = json.loads((PLANNING / "source-inventory.json").read_text(encoding="utf-8"))
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == inventory["commit"]
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    source_lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, fingerprint in {**source_lock, **inventory["sources"]}.items():
        assert digest(ORIGINAL / name) == fingerprint, name
    capacity = json.loads((AUDIT / "capacity-evidence.json").read_text(encoding="utf-8"))
    for name, fingerprint in capacity["native_sources_sha256"].items():
        assert digest(ORIGINAL / name) == fingerprint, name
    assert digest(ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll") == inventory["native_dll_sha256"]
    assert digest(PLANNING / "native-build/Release/triton.dll") == inventory["native_dll_sha256"]
    return {"baseline_files": len(baseline), "preserved_files": preserved, "approved_paths": sorted(APPROVED), "source_lock_entries": len(source_lock)}


def native():
    spec = importlib.util.spec_from_file_location("engine_copy_native_contract", PLANNING / "verify.py")
    contract = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(contract)
    reference_spec = importlib.util.spec_from_file_location("engine_copy_reference", REFERENCE / "symbolic_engine_copy.py")
    reference = importlib.util.module_from_spec(reference_spec)
    reference_spec.loader.exec_module(reference)
    original = reference.scenario
    observations = rows(PLANNING / "observations.jsonl")
    assertions = 0
    for case in observations:
        for _ in range(10):
            assert original(*case["args"]) == case["ok"], case["args"]
        if case["ok"] != '"invalid request"':
            request = json.loads(case["args"][0])
            assertions += contract.assert_contract(request["arch"], request["fixture"], json.loads(case["ok"]))
    assert assertions == 973
    corpus = rows(UNIT / "cases.jsonl")
    assert all(any(case["args"] == row["args"] and case["ok"] == row["ok"] for row in corpus) for case in observations)
    assert len(corpus) == 254
    return {"scenarios": 31, "invalid_requests": 12, "runs_each": 10, "independent_assertions": assertions}


def replay(entry):
    unit = entry["unit"].removesuffix(".py").replace("_", "-")
    count = int(run(sys.executable, ROOT / "rust/symbolic-array-memory-planning/verify.py", "--replay", unit))
    assert count == entry["cases"], unit
    return entry["unit"], count


def shadows(cases):
    sys.path.insert(0, str(UNIT / "shadow"))
    result = {}
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ["RUST_ANYTHING_MODE"] = "shadow" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[SHADOW_SWITCH] = "original"
        else:
            os.environ.pop(SHADOW_SWITCH, None)
        module = importlib.import_module(SHADOW_NAME)
        assert all(module.scenario(*case["args"]) == case["ok"] for case in cases)
        expected = {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
        assert module.stats == expected, (mode, module.stats)
        result[mode] = {"passed": len(cases), **module.stats}
        del sys.modules[SHADOW_NAME]
    os.environ.pop("RUST_ANYTHING_MODE", None)
    os.environ.pop(SHADOW_SWITCH, None)
    return result


def implementation_hashes():
    return {name: digest(ROOT / name) for name in (
        "Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs",
        "rust/architecture-values-unit/src/port.rs",
        "rust/ast-foundation-core/tests/symbolic_register.rs",
        "rust/ast-foundation-core/tests/symbolic_engine_copy.rs",
        "rust/reference/symbolic_engine_copy.py",
        "rust/symbolic-engine-copy-unit/Cargo.toml",
        "rust/symbolic-engine-copy-unit/src/port.rs",
        "rust/symbolic-engine-copy-unit/src/lib.rs",
        "rust/symbolic-engine-copy-unit/cases.jsonl",
        "rust/symbolic-engine-copy-unit/rust-anything.json",
        "rust/symbolic-engine-copy-unit/verify.py",
        "rust/symbolic-engine-copy-integration/baseline.json",
        "rust/symbolic-engine-copy-integration/before.zip",
        "rust/symbolic-engine-copy-integration/recording.json",
        "rust/symbolic-engine-copy-integration/capacity-evidence.json",
    )}


def main():
    original_status = run("git", "-C", ORIGINAL, "status", "--porcelain=v1")
    tool = json.loads((ROOT / "rust/path-constraint-integration/tool.json").read_text(encoding="utf-8"))
    assert digest(TOOL) == tool["sha256"]
    report = {"checkpoint": "ADR-045 ARM SymbolicEngine copy/assignment", "preservation": preservation(), "native": native()}
    print("Native observer: 31 scenarios x 10, 12 invalid requests, 973 assertions", flush=True)
    run(TOOL, "build", UNIT)
    diff = outcome("diff", UNIT)
    assert diff["passed"] == diff["total"] == 254 and not diff["mismatches"]
    report["diff"] = {"passed": diff["passed"], "total": diff["total"]}
    mapped = outcome("map", REFERENCE, "--crates", ROOT / "rust", "--check")
    assert len(mapped["ports"]) == 25 and not mapped["not_ported"]
    retained = [entry for entry in mapped["ports"] if entry["unit"] != "symbolic_engine_copy.py"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        native_retained = dict(pool.map(replay, retained))
    assert sum(native_retained.values()) == 31287
    print("Retained native replays: 31,287/31,287", flush=True)
    rust_retained, gates = {}, {}
    for entry in mapped["ports"]:
        name, crate = entry["unit"], Path(entry["crate"])
        if name != "symbolic_engine_copy.py":
            run(TOOL, "build", crate)
            replayed = outcome("diff", crate)
            assert replayed["passed"] == replayed["total"] == entry["cases"], name
            rust_retained[name] = replayed["passed"]
        # The corrected global register capacity is also used outside AST facades.
        # Gate every reference adapter so those consumers are covered as well.
        result = outcome("gate", crate)
        assert result["passed"] and all(check["passed"] for check in result["checks"]), result
        gates[name] = {check["name"]: check["detail"] for check in result["checks"]}
        print(f"{name}: {entry['cases']} exact cases; {len(result['checks'])}/{len(result['checks'])} gate checks", flush=True)
    report["retained"] = {"units": len(retained), "cases": sum(rust_retained.values()), "native": native_retained, "rust": rust_retained}
    report["gates"] = gates
    report["shadow"] = shadows(rows(UNIT / "cases.jsonl"))
    print("Four shadow modes: 254 cases each, zero mismatches", flush=True)
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "tests": ["test", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
        "typed_core": ["test", "-p", "ferriton-ast-foundation-core", "--test", "symbolic_engine_copy", "--locked", "--offline"],
        "dispatcher_cpu_alias": ["test", "-p", "ferriton-ast-foundation", "--features", "register_observer", "assignment_dispatch_retains_destination_array", "--locked", "--offline"],
    }
    report["workspace"] = {}
    for name, args in commands.items():
        output = run("cargo", *args)
        report["workspace"][name] = {"passed": True}
        if name in ("tests", "typed_core", "dispatcher_cpu_alias"):
            report["workspace"][name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        print(f"Workspace {name}: passed", flush=True)
    tree = run("cargo", "tree", "-p", "ferriton-ast-foundation-core", "--edges", "normal", "--locked", "--offline")
    assert not any(name in tree.lower() for name in ("pyo3", "serde_json", "oracle"))
    report["binding_free_normal_dependencies"] = True
    report["bench"] = outcome("bench", UNIT, "--min-ms", "1000")
    assert run("git", "-C", ORIGINAL, "status", "--porcelain=v1") == original_status
    report["preservation"] = preservation()
    report["implementation_sha256"] = implementation_hashes()
    report["capacity_evidence"] = json.loads((AUDIT / "capacity-evidence.json").read_text(encoding="utf-8"))
    report["passed"] = True
    (UNIT / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"passed": True, "diff": report["diff"], "retained_cases": report["retained"]["cases"], "gates": len(gates), "bench": report["bench"]}, indent=2))


if __name__ == "__main__":
    main()
