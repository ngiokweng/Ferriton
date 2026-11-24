"""Reproduce ADR-071 while preserving the frozen plan, wrappers and earlier dirty work."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import ctypes
import difflib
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
AUDIT = ROOT / "rust/register-symbolization-integration"
PLAN = ROOT / "rust/register-symbolization-planning"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
SIZE_SOURCES = ["../reference/register_symbolization.py", "../register-symbolization-planning/native/observe.cpp"]


def load(name, path):
    """Load a retained helper without editing its original source."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def read(path):
    """Read JSON with support for historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    """Decode JSONL only at LF boundaries, preserving Unicode string separators."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def digest(path):
    """Return the exact byte SHA-256 of an artifact."""
    return sha256(path.read_bytes()).hexdigest()


def write(path, value):
    """Write measured implementation results in this checkpoint only."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command, retaining full diagnostics separately from model output."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    if log:
        path = AUDIT / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6500:]}")
    return result.stdout


def preserve():
    """Check approved before-images, unchanged prior evidence and recorded native identities."""
    assert sys.version.split()[0] == "3.14.6", "Use the retained isolated Python 3.14.6 runtime."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    for name, wanted in read(AUDIT / "recording.json")["sha256"].items():
        path = AUDIT / "recorded-manifest.json" if name.endswith("rust-anything.json") else ROOT / name
        assert digest(path) == wanted, f"Recording or generated binding changed: {name}"
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    expected = (PLAN / "adapter/register_symbolization.py").read_text(encoding="utf-8").replace(
        '/ "native-build/Release/', '/ "register-symbolization-planning/native-build/Release/')
    assert (ROOT / "rust/reference/register_symbolization.py").read_text(encoding="utf-8") == expected
    prior = tomllib.loads((AUDIT / "before/Cargo.toml").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))
    current["workspace"]["members"].remove("rust/register-symbolization-unit")
    assert current == prior
    prior = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [package for package in current["package"] if package not in prior["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-register-symbolization"
    current["package"].remove(added[0])
    assert current == prior, "Existing dependencies changed"
    source = ROOT / "rust/oracle-native/triton-pinned"
    inventory = read(PLAN / "source-inventory.json")
    assert run("git", "-C", source, "rev-parse", "HEAD").strip() == inventory["commit"]
    assert not run("git", "-C", source, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | inventory["sources"]).items():
        assert digest(source / name) == wanted, name
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(PLAN / name) == wanted, name
    assert digest(PLAN / "native-build/Release/register_symbolization_oracle.dll") == inventory["observer_dll_sha256"]
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(AUDIT / "native-build/Release" / name) == inventory[key]
    assert digest(TOOL) == read(TOOL_AUDIT / "tool-build.json")["executable_sha256"]
    return {"prior_files_preserved_in_place": len(baseline["files"]) - len(approved),
            "approved_before_images": len(approved), "source_lock_entries": len(lock),
            "frozen_plan_recordings_and_generated_bindings_preserved": True,
            "only_new_verification_package_in_lockfile": True, "production_dependencies_unchanged": True}


def legacy():
    """Reuse retained replay logic under the new implementation preservation boundary."""
    helper = load("register_retained", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve = preserve
    return helper


def units():
    """Return the 37 retained adapters and this new verification adapter."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == 38
    return found


def workspace():
    """Check all production and test targets with locked offline Cargo commands."""
    commands = {"fmt": ["fmt", "--all", "--", "--check"],
                "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
                "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
                "test": ["test", "--workspace", "--locked", "--offline"],
                "debug": ["build", "--workspace", "--locked", "--offline"],
                "release": ["build", "--workspace", "--release", "--locked", "--offline"]}
    results = {}
    for name, args in commands.items():
        output = run("cargo", *args, log="workspace-" + name)
        results[name] = {"passed": True}
        if name == "test":
            results[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
            assert results[name]["tests_passed"] == 690
        print(f"Workspace {name} passed", flush=True)
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="production-tree")
    assert not any(name in tree.lower() for name in ("pyo3", "oracle", "register-symbolization"))
    write(AUDIT / "workspace.json", results)


def retained():
    """Freshly replay every retained native and rebuilt Rust case in isolated processes."""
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
    assert len(result) == 37 and sum(row["rust"] for row in result.values()) == 45792
    write(AUDIT / "retained.json", {"adapters": 37, "native_cases": 45792, "rust_cases": 45792, "replays": result})


def native_check():
    """Check all original cases and repeat frozen model assertions without changing evidence."""
    facade = load("register_facade", ROOT / "rust/reference/register_symbolization.py")
    model = load("register_model", PLAN / "corpus.py")
    frozen = {case["args"][0]: case["ok"] for case in rows(PLAN / "observations.jsonl")}
    scenarios = assertions = semantic = 0
    for request in model.workloads():
        text = model.canonical(request)
        expected = frozen[text]
        for _ in range(10):
            actual = facade.scenario(text)
            assert actual == expected
            checks = model.validate(request, json.loads(actual))
        scenarios += 1
        assertions += checks
        semantic += len(json.loads(expected))
    cases = rows(UNIT / "cases.jsonl")
    assert all(facade.scenario(*case["args"]) == case["ok"] for case in cases)
    assert (scenarios, assertions, semantic) == (1368, 74992, 28928)
    return {"scenarios": scenarios, "runs_per_scenario": 10, "all_native_cases": len(cases),
            "independent_invariant_assertions_per_pass": assertions, "observation_rows_per_pass": semantic,
            "model_boundary": "Only the frozen model's explicit assertions are independently derived; intermediate AST traversal and unchecked fields remain native regression evidence."}


def supplements():
    """Repeat focused owner mutations against independently specified finite native rows."""
    folder = AUDIT / "native-build/Release"
    with os.add_dll_directory(str(folder)):
        observe = ctypes.CDLL(str(folder / "register_symbolization_supplement.dll")).observe_register_symbolization_supplement
    observe.argtypes = (ctypes.c_uint, ctypes.c_uint)
    observe.restype = ctypes.c_char_p
    expected = [
        [["publication", 0, 0, False], ["result", 0], ["owner", 1, 0xab7f],
         ["physical", 0xab7f], ["counts", 2, 3, 1], ["value", 0x7f],
         ["dead-value", False], ["released", 2, 1], ["next-ids", 2, 1]],
        [["publication", 0, 0, False], ["during-value", 0x7f], ["result", 0],
         ["owner", -1, 0], ["physical", 0x7f], ["counts", 2, 2, 0],
         ["dead-value", True], ["released", 0, 0], ["next-ids", 1, 1]],
        [["publication", 0, 0, False], ["during-value", 0x7f], ["result", 0],
         ["owner", 1, 9], ["physical", 0x7f], ["counts", 2, 2, 1],
         ["dead-value", True], ["released", 1, 0], ["next-ids", 2, 1]],
    ]
    observed = []
    for arch in range(2):
        for action in range(3):
            for _ in range(10):
                assert json.loads(observe(arch, action).decode("utf-8")) == expected[action]
            observed.append({"arch": arch, "action": action, "rows": expected[action]})
    write(AUDIT / "supplement-observations.json", observed)
    return {"scenarios": 6, "runs_per_scenario": 10, "native_calls": 60,
            "independently_derived_rows_per_pass": sum(len(row["rows"]) for row in observed),
            "observer_sha256": digest(folder / "register_symbolization_supplement.dll"),
            "sources_sha256": {name: digest(AUDIT / name) for name in ("native/observe.cpp", "native/CMakeLists.txt", "build.py")}}


def shadows(cases):
    """Replay every case through all four generated shadow modes."""
    switch = "RUST_ANYTHING_UNIT_FERRITON_REGISTER_ALLOCATION"
    name = "ferriton_register_symbolization_shadow"
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python"), str(ROOT / "rust/reference")]
    saved = {key: os.environ.get(key) for key in (switch, "RUST_ANYTHING_MODE")}
    result = {}
    try:
        for mode in ("old", "shadow", "new", "original-override"):
            os.environ.pop(switch, None)
            os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
            if mode == "original-override":
                os.environ[switch] = "original"
            sys.modules.pop(name, None)
            shadow = importlib.import_module(name)
            assert all(shadow.scenario(*case["args"]) == case["ok"] for case in cases)
            assert shadow.stats == {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
            result[mode] = {"cases": len(cases), **shadow.stats}
    finally:
        for key, value in saved.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
    return result


def unit_check():
    """Run source-aware gate, exact diff, native/model checks and generated shadows."""
    cases = rows(UNIT / "cases.jsonl")
    assert len(cases) == 1659 and all(case in cases for case in rows(PLAN / "observations.jsonl"))
    run(TOOL, "build", UNIT, log="unit-build")
    diff = json.loads(run(TOOL, "diff", UNIT, "--json", log="unit-diff"))
    assert diff["passed"] == diff["total"] == 1659 and not diff["failed"]
    write(AUDIT / "diff.json", diff)
    gate = json.loads(run(TOOL, "gate", UNIT, "--json", log="unit-gate"))
    assert gate["passed"] and len(gate["checks"]) == 12 and all(check["passed"] for check in gate["checks"])
    write(AUDIT / "gate.json", gate)
    if not (UNIT / "shadow/ferriton_register_symbolization_shadow.py").exists():
        run(TOOL, "shadow", UNIT, log="shadow-generation")
    result = {"cases": len(cases), "frozen_inputs": 1448, "gate_checks": 12,
              "native": native_check(), "supplements": supplements(), "shadows": shadows(cases)}
    write(AUDIT / "unit.json", result)
    print("New unit: 1659/1659, gate 12/12, four shadow modes, six native supplements", flush=True)


def benchmark():
    """Measure fixture calls including serialization and bridge overhead."""
    text = run(TOOL, "bench", UNIT, "--min-ms", 1000, log="bench")
    result = read(UNIT / ".rust-anything/bench.json")
    write(AUDIT / "bench.json", {"measurements": result, "verdict": text.strip().split("\n")[-1]})
    print(text, flush=True)


def measured_map():
    """Regenerate the measured map from copied manifests without changing prior roots."""
    sources = AUDIT / "native-build/map-reference"
    crates = AUDIT / "native-build/map-crates"
    sources.mkdir(parents=True, exist_ok=True)
    provenance = {}
    for unit in units():
        target = crates / unit.name
        (target / "src").mkdir(parents=True, exist_ok=True)
        manifest = read(unit / "rust-anything.json")
        candidate = Path(manifest["root"]) / manifest["unit"]
        if not candidate.is_file():
            candidate = ROOT / "rust/reference" / manifest["unit"]
        shutil.copyfile(candidate, sources / manifest["unit"])
        manifest["root"] = str(sources)
        write(target / "rust-anything.json", manifest)
        for name in ("cases.jsonl", "recorded-from.json", "src/port.rs"):
            shutil.copyfile(unit / name, target / name)
        history = unit / ".rust-anything/diff-history.jsonl"
        if history.exists():
            (target / ".rust-anything").mkdir(exist_ok=True)
            shutil.copyfile(history, target / ".rust-anything/diff-history.jsonl")
        provenance[manifest["unit"]] = {"source": candidate.relative_to(ROOT).as_posix(),
                                         "source_sha256": digest(candidate), "manifest_sha256": digest(unit / "rust-anything.json"),
                                         "port_sha256": digest(unit / "src/port.rs")}
    args = (TOOL, "map", sources, "--crates", crates)
    initial = json.loads(run(*args, "--json", log="map-initial"))
    for port in initial["ports"]:
        if port.get("changed_upstream"):
            path = sources / port["unit"]
            content = path.read_bytes()
            path.write_bytes(content.replace(b"\r\n", b"\n") if b"\r\n" in content else content.replace(b"\n", b"\r\n"))
            provenance[port["unit"]]["line_endings_recovered_from_recording_pin"] = True
    mapped = json.loads(run(*args, "--check", "--json", log="map"))
    assert len(mapped["ports"]) == 38 and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert sum(port["cases"] for port in mapped["ports"]) == 47451
    write(AUDIT / "measured-port-map.json", mapped)
    write(AUDIT / "map-provenance.json", provenance)
    run(*args, "--write", "--check", log="map-write")
    shutil.copyfile(sources / "rust/PORT_MAP.md", AUDIT / "PORT_MAP.md")


def report():
    """Seal measured results, implementation patch and current documentation hashes."""
    measured_map()
    unit = read(AUDIT / "unit.json")
    retained_result = read(AUDIT / "retained.json")
    workspace_result = read(AUDIT / "workspace.json")
    assert unit["cases"] == 1659 and unit["gate_checks"] == 12
    assert retained_result["rust_cases"] == retained_result["native_cases"] == 45792
    assert all(row["passed"] for row in workspace_result.values())
    patch = []
    for name in ("Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs", "rust/ast-foundation-unit/src/port.rs"):
        before = (AUDIT / "before" / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        after = (ROOT / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        patch.extend(difflib.unified_diff(before, after, fromfile="before/" + name, tofile=name))
    (AUDIT / "implementation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    result = {"passed": True, "checkpoint": "ADR-071 callback-aware register symbolization implementation",
              "unit": unit, "retained": retained_result, "workspace": workspace_result,
              "bench": read(AUDIT / "bench.json"), "preservation": preserve(),
              "mapped_adapters": 38, "total_recorded_cases": 47451,
              "production_binding_free": True, "known_behavior_differences": [],
              "rust_ownership_boundary": "Caller-held mutable variable borrows return an explicit value-update error; no native borrow-equivalence claim.",
              "gate_tool": read(TOOL_AUDIT / "tool-build.json")}
    names = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs", "rust/ast-foundation-unit/src/port.rs",
             "rust/arm-context-core/tests/register_symbolization.rs", "rust/register-symbolization-unit/src/port.rs",
             "rust/register-symbolization-unit/src/lib.rs", "rust/register-symbolization-unit/Cargo.toml",
             "rust/register-symbolization-unit/verify.py", "rust/reference/register_symbolization.py",
             "rust/register-symbolization-unit/shadow/ferriton_register_symbolization_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
            "rust/register-symbolization-unit/CHECKPOINT.md", "rust/register-symbolization-integration/AUDIT.md"]
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in docs}
    evidence = sorted(path for path in AUDIT.rglob("*") if path.is_file()
                      and not {"before", "logs", "native-build", "__pycache__"}.intersection(path.relative_to(AUDIT).parts)
                      and path.name != "validation.json" and path.suffix != ".log")
    result["evidence_sha256"] = {path.relative_to(AUDIT).as_posix(): digest(path) for path in evidence}
    write(AUDIT / "validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "mapped_adapters", "total_recorded_cases")}), flush=True)


def main():
    """Run phases separately so loaded Windows DLLs cannot block subsequent builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("workspace", "retained", "unit", "bench", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
    elif args.part:
        {"workspace": workspace, "retained": retained, "unit": unit_check, "bench": benchmark, "report": report}[args.part]()
    else:
        for part in ("workspace", "retained", "unit", "bench", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
