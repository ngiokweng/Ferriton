"""Reproduce ADR-089 without modifying the approved plan or historical verification boundaries."""

import argparse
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
import tomllib

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/callback-clear-integration"
PLAN = ROOT / "rust/callback-clear-planning"
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
SIZE_SOURCES = ["../reference/callback_clear.py", "../callback-clear-planning/native/observe.cpp"]
CASES, RETAINED, TOTAL, ADAPTERS, TESTS = 3500, 80445, 83945, 47, 780


def load(name, path):
    """Load a retained helper in isolation without editing its source."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def read(path):
    """Read JSON with support for historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    """Read JSONL at LF boundaries without splitting embedded Unicode separators."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def digest(path):
    """Return the exact byte SHA-256 of an artifact."""
    return sha256(path.read_bytes()).hexdigest()


def write(path, value):
    """Write refreshed measured results only inside this implementation checkpoint."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command and retain its complete diagnostics in AUDIT."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    if log:
        path = AUDIT / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def preserve():
    """Check prior before-images, generated recordings, native pins and dependency boundaries."""
    assert sys.version.split()[0] == "3.14.6", "Use isolated Python 3.14.6 as in CHECKPOINT.md."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    for name, wanted in read(AUDIT / "recording.json")["sha256"].items():
        path = AUDIT / "recorded-manifest.json" if name.endswith("rust-anything.json") else ROOT / name
        # The original manifest before its size_sources addition is archived as
        # JSON text with identical generator formatting and bytes.
        assert digest(path) == wanted, f"Recorded artifact changed: {name}"
    for name, wanted in read(AUDIT / "generated.json").items():
        assert digest(ROOT / name) == wanted, f"Generated shadow changed: {name}"
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    expected = (PLAN / "adapter/callback_clear.py").read_text(encoding="utf-8").replace(
        '/ "native-build/Release/', '/ "callback-clear-planning/native-build/Release/')
    assert (ROOT / "rust/reference/callback_clear.py").read_text(encoding="utf-8") == expected
    before = tomllib.loads((AUDIT / "before/Cargo.toml").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))
    current["workspace"]["members"].remove("rust/callback-clear-unit")
    assert current == before
    before = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [package for package in current["package"] if package not in before["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-callback-clear"
    current["package"].remove(added[0])
    assert current == before, "Existing dependencies changed"
    inventory = read(PLAN / "source-inventory.json")
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == inventory["commit"]
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | inventory["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(PLAN / name) == wanted, name
    assert digest(PLAN / "native-build/Release/callback_clear_oracle.dll") == inventory["observer_dll_sha256"]
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(PLAN / "native-build/Release" / name) == inventory[key]
    assert digest(TOOL) == read(TOOL_AUDIT / "tool-build.json")["executable_sha256"]
    return {"prior_files_preserved_in_place": len(baseline["files"]) - len(approved),
            "approved_before_images": len(approved), "source_lock_entries": len(lock),
            "researched_native_sources": len(inventory["sources"]),
            "frozen_plan_recordings_and_generated_bindings_preserved": True,
            "only_new_verification_package_in_lockfile": True, "production_dependencies_unchanged": True}


def units():
    """Return all retained adapters plus this approved new adapter."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == ADAPTERS
    return found


def legacy():
    """Reuse native/Rust replay mechanics under this checkpoint's preservation callback."""
    planning = load("clear_planning_replay", PLAN / "verify.py")
    helper = planning.legacy()
    helper.preserve = preserve
    original_replay = helper.native_replay

    def replay(name):
        """Replay the retained two-export registration adapter or legacy one-export adapters."""
        if name not in ("callback_registration", "callback_removal"):
            return original_replay(name)
        facade = load("retained_registration", ROOT / "rust/reference" / (name + ".py"))
        cases = rows(ROOT / "rust" / (name.replace("_", "-") + "-unit") / "cases.jsonl")
        for index, case in enumerate(cases, 1):
            assert getattr(facade, case["fn"])(*case["args"]) == case["ok"], index
        return {"native": len(cases)}

    helper.native_replay = replay
    return helper


def workspace():
    """Run the full locked offline workspace checks and audit the production dependency tree."""
    commands = {"fmt": ["fmt", "--all", "--", "--check"],
                "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
                "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
                "test": ["test", "--workspace", "--locked", "--offline"],
                "debug": ["build", "--workspace", "--locked", "--offline"],
                "release": ["build", "--workspace", "--release", "--locked", "--offline"]}
    result = {}
    for name, args in commands.items():
        output = run("cargo", *args, log="workspace-" + name)
        result[name] = {"passed": True}
        if name == "test":
            result[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
            assert result[name]["tests_passed"] == TESTS
        print(f"Workspace {name} passed", flush=True)
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="production-tree")
    assert not any(name in tree.lower() for name in ("pyo3", "oracle", "callback-clear"))
    write(AUDIT / "workspace.json", result)


def retained():
    """Rebuild and freshly compare every retained native and Rust case."""
    from concurrent.futures import ThreadPoolExecutor
    run("cargo", "build", "--workspace", "--locked", "--offline", log="retained-build")
    helper = legacy()

    def replay(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log="native-" + name))
        count = helper.rust_replay(unit)
        assert native["native"] == count
        print(f"Retained {name}: native/Rust {count}/{count}", flush=True)
        return name, native | {"rust": count}

    with ThreadPoolExecutor(max_workers=3) as pool:
        result = dict(pool.map(replay, [unit for unit in units() if unit != UNIT]))
    assert len(result) == ADAPTERS - 1 and sum(row["rust"] for row in result.values()) == RETAINED
    write(AUDIT / "retained.json", {"adapters": ADAPTERS - 1, "native_cases": RETAINED, "rust_cases": RETAINED, "replays": result})


def native_check(cases):
    """Recheck native idle-clear observations, full source-derived rows and determinism."""
    facade = load("clear_native", ROOT / "rust/reference/callback_clear.py")
    model = load("clear_model", PLAN / "corpus.py")
    frozen = {case["args"][0]: case["ok"] for case in rows(PLAN / "observations.jsonl")}
    scenarios = fields = count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual, wanted = frozen[text], model.expected(request)
        assert json.loads(actual) == wanted
        fields += sum(len(row) for row in wanted)
        count += len(wanted)
        assert all(facade.scenario(text) == actual for _ in range(10)), request
        scenarios += 1
    for case in cases:
        assert facade.scenario(*case["args"]) == case["ok"]
    assert scenarios == 3200 and count == 60224 and fields == 577472
    return {"scenarios": scenarios, "deterministic_comparisons": scenarios * 10,
            "independently_derived_complete_rows_per_pass": count,
            "independently_checked_row_fields_per_pass": fields, "all_native_cases": len(cases),
            "active_clear_native_cases": 0}


def shadows(cases):
    """Replay the entire corpus through old, shadow, new and verified original override modes."""
    switch = "RUST_ANYTHING_UNIT_FERRITON_CALLBACK_CLEAR"
    name = "ferriton_callback_clear_shadow"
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
            assert shadow._MODE == ("old" if mode == "original-override" else mode)
            assert all(getattr(shadow, case["fn"])(*case["args"]) == case["ok"] for case in cases)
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
    """Require the source-aware gate, exact diff, frozen-model checks and four shadows."""
    cases = rows(UNIT / "cases.jsonl")
    assert len(cases) == CASES
    assert all(case in cases for case in rows(PLAN / "observations.jsonl"))
    run(TOOL, "build", UNIT, log="unit-build")
    diff = json.loads(run(TOOL, "diff", UNIT, "--json", log="unit-diff"))
    assert diff["total"] == diff["passed"] == CASES and not diff["failed"]
    write(AUDIT / "diff.json", diff)
    gate = json.loads(run(TOOL, "gate", UNIT, "--json", log="unit-gate"))
    assert gate["passed"] and len(gate["checks"]) == 12 and all(check["passed"] for check in gate["checks"])
    write(AUDIT / "gate.json", gate)
    if not (UNIT / "shadow/ferriton_callback_clear_shadow.py").exists():
        run(TOOL, "shadow", UNIT, log="shadow-generation")
    sys.path.insert(0, str(UNIT / "python"))
    port = importlib.import_module("ferriton_callback_clear")
    facade = load("clear_transport_original", ROOT / "rust/reference/callback_clear.py")
    extra = []
    for case in rows(AUDIT / "transport-inputs.jsonl"):
        actual = getattr(facade, case["fn"])(*case["args"])
        assert all(getattr(facade, case["fn"])(*case["args"]) == actual for _ in range(10))
        assert getattr(port, case["fn"])(*case["args"]) == actual
        extra.append(case | {"ok": actual})
    assert len(extra) == 24
    path = AUDIT / "transport-observations.jsonl"
    content = "".join(json.dumps(case, sort_keys=True, separators=(",", ":")) + "\n" for case in extra)
    if path.exists():
        assert path.read_bytes() == content.encode("utf-8"), "Transport observations changed"
    else:
        path.write_text(content, encoding="utf-8", newline="\n")
    result = {"cases": CASES, "frozen_inputs": 3289, "gate_checks": 12,
              "native": native_check(cases), "shadows": shadows(cases),
              "additional_native_rust_transport_cases": len(extra)}
    write(AUDIT / "unit.json", result)
    print(f"New unit {CASES}/{CASES}, gate 12/12, four clean shadows, 60224 complete native idle-clear model rows", flush=True)


def benchmark():
    """Measure fixture serialization and bridge costs against native, without an app-speed claim."""
    text = run(TOOL, "bench", UNIT, "--min-ms", 1000, log="bench")
    write(AUDIT / "bench.json", {"measurements": read(UNIT / ".rust-anything/bench.json"),
                                "verdict": text.strip().split("\n")[-1]})
    print(text, flush=True)


def measured_map():
    """Measure all adapters using copied references/manifests while preserving recording pins."""
    helper = load("controls_map_mechanics", ROOT / "rust/memory-concretization-planning/verify.py")
    helper.HERE, helper.ROOT = AUDIT, ROOT
    helper.ADAPTERS, helper.CASES, helper.units = ADAPTERS, TOTAL, units
    helper.run = run
    helper.freeze = lambda name, value, lines=False: write(AUDIT / name, value)
    helper.measured_map()


def report():
    """Seal current implementation results, patch, preservation audit and documentation."""
    measured_map()
    unit, previous, checks = read(AUDIT / "unit.json"), read(AUDIT / "retained.json"), read(AUDIT / "workspace.json")
    assert unit["cases"] == CASES and unit["gate_checks"] == 12
    assert unit["additional_native_rust_transport_cases"] == 24
    assert previous["native_cases"] == previous["rust_cases"] == RETAINED
    assert all(row["passed"] for row in checks.values()) and checks["test"]["tests_passed"] == TESTS
    patch = []
    for name in ("Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs"):
        before = (AUDIT / "before" / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        after = (ROOT / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        patch.extend(difflib.unified_diff(before, after, fromfile="before/" + name, tofile=name))
    (AUDIT / "implementation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    result = {"passed": True, "checkpoint": "ADR-089 callback-scoped clear implementation",
              "unit": unit, "retained": previous, "workspace": checks, "bench": read(AUDIT / "bench.json"),
              "preservation": preserve(), "mapped_adapters": ADAPTERS, "total_recorded_cases": TOTAL,
              "production_binding_free": True, "known_behavior_differences_within_native_domain": [],
              "safe_rust_extension": "Approved ADR-088 scoped clear: clear immediately, retain only current/suspended Rcs, preserve callback/LEA/error order and suppression, end each erased traversal after success. Fresh same-ID entries do not revive erased cursors. Nine binding-free Rust-only tests cover this policy; zero native active-clear matches are claimed.",
              "verification_json_transport": "The existing PyO3 verification dependency calls Python stdlib json.loads for exact duplicate-key, nonstandard-number, integer-digit and nesting rules. Rust never imports the original adapter or observer. The production dependency tree remains Python-free.",
              "fixture_boundary": "Native/Rust differential observations use owning clear only after traversal returns/unwinds. Complete snapshots query retained AST identity/value, selected owners, physical/taint/mode state, counters, actual defined guard and finite capture weak probes. Temporary observation owners die before callback boundaries. Nine direct scoped tests cover the separate approved Rust policy, including actual LEA success/failure and nested/suspended capture retention. No native active-clear or full destructor/graph-owner/application equivalence claim.",
              "gate_tool": read(TOOL_AUDIT / "tool-build.json")}
    names = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
             "rust/arm-context-core/tests/callback_clear.rs", "rust/callback-clear-unit/src/port.rs",
             "rust/callback-clear-unit/src/lib.rs", "rust/callback-clear-unit/Cargo.toml",
             "rust/callback-clear-unit/verify.py", "rust/reference/callback_clear.py",
             "rust/callback-clear-unit/shadow/ferriton_callback_clear_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/callback-clear-unit/CHECKPOINT.md",
            "rust/callback-clear-integration/AUDIT.md"]
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in docs}
    artifacts = sorted(path for path in AUDIT.rglob("*") if path.is_file()
                       and not {"before", "logs", "native-build", "__pycache__"}.intersection(path.relative_to(AUDIT).parts)
                       and path.name != "validation.json" and path.suffix != ".log")
    result["artifacts_sha256"] = {path.relative_to(AUDIT).as_posix(): digest(path) for path in artifacts}
    write(AUDIT / "validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "mapped_adapters", "total_recorded_cases")}), flush=True)


def main():
    """Run isolated phases so native/Rust DLL loads never block later build processes."""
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
