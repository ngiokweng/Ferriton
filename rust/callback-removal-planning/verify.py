"""Freeze ADR-086 native removal planning without changing production or historical proofs."""

import argparse
from hashlib import sha256
import importlib.machinery
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
PRIOR = ROOT / "rust/callback-registration-planning"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
ADAPTERS, CASES, TESTS, RUNS = 45, 75760, 757, 10


def load(name, path):
    """Load a helper under an isolated module name without editing its source."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the SHA-256 of a file's exact bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Read JSON with support for historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    """Read LF-delimited JSON records without splitting embedded Unicode separators."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def freeze(name, value, lines=False):
    """Write new evidence once; reject byte changes to previously frozen evidence."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command and retain complete named diagnostics under this checkpoint."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    if log:
        path = HERE / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def preserve():
    """Check the original dirty boundary, pinned sources, DLLs and source-aware gate tool."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    inventory = read(PRIOR / "source-inventory.json")
    for name, wanted in (lock | inventory["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(HERE / "native-build/Release" / name) == inventory[key]
    assert digest(PRIOR / "native-build/Release/callback_registration_oracle.dll") == inventory["observer_dll_sha256"]
    tool = ROOT / "rust/context-lea-integration"
    assert digest(tool / "tool-target/debug/rust-anything.exe") == read(tool / "tool-build.json")["executable_sha256"]
    return dict(prior_files_preserved_in_place=len(baseline["files"]) - len(baseline["docs"]),
                documentation_before_images=len(baseline["docs"]), source_lock_entries=len(lock),
                retained_native_sources=len(inventory["sources"]),
                production_cargo_recordings_bindings_and_historical_evidence_unchanged=True)


def units():
    """Return all 45 retained adapters without generating another Rust bridge."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == ADAPTERS
    return found


def rust_replay(unit):
    """Replay every frozen export through the unchanged Cargo-built Rust extension."""
    manifest = tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))
    library = manifest["package"]["name"].replace("-", "_")
    name = f"{library}._native"
    loader = importlib.machinery.ExtensionFileLoader(name, str(ROOT / "target/debug" / f"{library}.dll"))
    spec = importlib.util.spec_from_file_location(name, loader.path, loader=loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    cases = rows(unit / "cases.jsonl")
    for index, case in enumerate(cases, 1):
        assert getattr(module, case["fn"])(*case["args"]) == case["ok"], (unit.name, index)
    return len(cases)


def legacy():
    """Reuse replay mechanics in memory under the new preservation boundary."""
    helper = load("removal_retained_core", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve, helper.rust_replay = preserve, rust_replay
    return helper


# Rebind only in-memory helpers; historical verifiers retain their original boundaries.
REPLAY = load("removal_retained", ROOT / "rust/memory-concretization-planning/verify.py")
REPLAY.HERE, REPLAY.ROOT, REPLAY.__file__ = HERE, ROOT, __file__
REPLAY.ADAPTERS, REPLAY.CASES = ADAPTERS, CASES
REPLAY.preserve, REPLAY.units, REPLAY.freeze, REPLAY.run, REPLAY.legacy = preserve, units, freeze, run, legacy


def native():
    """Freeze full independently derived traces, deterministic repeats and parsing traps."""
    facade = load("removal_facade", HERE / "adapter/callback_removal.py")
    model = load("removal_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = fields = row_count = valid_variants = invalid_cases = 0
    families = {}
    for function, workloads, expected, invalid in (
        ("scenario", model.workloads, model.expected, model.invalid_requests),
        ("lea_scenario", model.lea_workloads, model.lea_expected, model.lea_invalid_requests),
    ):
        observe = getattr(facade, function)
        count = 0
        for request in workloads():
            text = model.canonical(request)
            actual, wanted = observe(text), expected(request)
            assert json.loads(actual) == wanted, (function, request, actual, wanted)
            for _ in range(RUNS):
                repeated = observe(text)
                assert repeated == actual and json.loads(repeated) == wanted, (function, request)
            count += 1
            fields += sum(len(row) for row in wanted)
            row_count += len(wanted)
            case = {"fn": function, "args": [text]}
            inputs.append(case)
            observations.append(case | {"ok": actual})
        scenarios += count
        families[function] = count
        request = next(workloads())
        base = model.canonical(request)
        variants = [json.dumps(request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                    base.replace('"failure":0', '"failure":-0'),
                    base.replace('"failure":0', '"failure":999,"failure":0'),
                    base.replace('"failure":0', '"failure":NaN,"failure":0'),
                    base.replace('"failure":0', '"failure":Infinity,"failure":0')]
        for text in variants:
            actual = observe(base)
            assert all(observe(text) == actual for _ in range(RUNS)), (function, text)
            case = {"fn": function, "args": [text]}
            inputs.append(case)
            observations.append(case | {"ok": actual})
        invalid_values = list(invalid())
        assert len(invalid_values) == len(set(invalid_values))
        for text in invalid_values:
            assert all(observe(text) == facade.INVALID for _ in range(RUNS)), (function, text)
            case = {"fn": function, "args": [text]}
            inputs.append(case)
            observations.append(case | {"ok": facade.INVALID})
        valid_variants += len(variants)
        invalid_cases += len(invalid_values)
        print(f"Native {function}: {count} complete modeled scenarios", flush=True)
    assert len(inputs) == len({(row["fn"], row["args"][0]) for row in inputs})
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["callback_removal.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(PRIOR / "source-inventory.json")
    inventory = dict(commit=PIN, python_version=sys.version.split()[0], sources=prior["sources"],
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/callback_removal_oracle.dll"),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/callback_removal.py")})
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, families=families, runs_per_scenario=RUNS,
                  baseline_native_calls=scenarios, deterministic_comparisons=scenarios * RUNS,
                  independently_derived_complete_rows_per_pass=row_count,
                  independently_checked_row_fields_per_pass=fields,
                  valid_transport_variants=valid_variants, invalid_transport_cases=invalid_cases,
                  recordable_cases=len(inputs),
                  model_boundary="Every complete event/snapshot row is source-derived. Finite nonactive entry erasures include prior/next/duplicate/same-active-ID, missing errors caught/propagated, remove then append, nested ancestor edits, throw/null retries, actual LEA refresh edits, callable-capture weak probes and owning clear after unwinding.",
                  unmeasured="No active-entry erasure, scoped clear, destructor reentry, symbolic replacement nodes, full registry/path/AST weak-owner lifetime, disabled reads, array/aligned branches, Context lifecycle, CPU replacement or ARM execution.")
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def workspace():
    """Validate all existing production and test targets with the unchanged lockfile."""
    commands = dict(fmt=["fmt", "--all", "--", "--check"],
                    check=["check", "--workspace", "--all-targets", "--locked", "--offline"],
                    clippy=["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
                    test=["test", "--workspace", "--locked", "--offline"],
                    release=["build", "--workspace", "--release", "--locked", "--offline"])
    result = {}
    for name, args in commands.items():
        output = run("cargo", *args, log="workspace-" + name)
        result[name] = {"passed": True}
        if name == "test":
            result[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
            assert result[name]["tests_passed"] == TESTS
        print(f"Workspace {name} passed", flush=True)
    freeze("workspace-results.json", result)


def report():
    """Seal the new planning evidence without claiming a new Rust implementation gate."""
    native_result, retained = read(HERE / "native-results.json"), read(HERE / "retained-results.json")
    workspace_result, mapped = read(HERE / "workspace-results.json"), read(HERE / "measured-port-map.json")
    inventory = read(HERE / "source-inventory.json")
    assert retained["adapters"] == ADAPTERS and retained["native_cases"] == retained["rust_cases"] == CASES
    assert all(row["passed"] for row in workspace_result.values())
    assert workspace_result["test"]["tests_passed"] == TESTS
    assert len(mapped["ports"]) == ADAPTERS and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert sum(port["cases"] for port in mapped["ports"]) == CASES
    assert native_result["recordable_cases"] == len(rows(HERE / "inputs.jsonl"))
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    assert digest(HERE / "native-build/Release/callback_removal_oracle.dll") == inventory["observer_dll_sha256"]
    result = dict(passed=True, checkpoint="ADR-086 callback-scoped removal planning",
                  native=native_result, retained=retained, workspace=workspace_result, preservation=preserve(),
                  measured_map=dict(adapters=ADAPTERS, cases=CASES, source_pins_unchanged=True),
                  production_rust_changed=False, new_bridge_generated=False,
                  new_rust_diff_gate_benchmark_or_source_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/callback-removal-plan.md", "rust/research/callback-removal-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Run DLL-loaded and build phases separately, preserving all original evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        if args.replay == "callback_registration":
            facade = load("registration_retained", ROOT / "rust/reference/callback_registration.py")
            cases = rows(ROOT / "rust/callback-registration-unit/cases.jsonl")
            for index, case in enumerate(cases, 1):
                assert getattr(facade, case["fn"])(*case["args"]) == case["ok"], index
            print(json.dumps(dict(native=len(cases))))
        else:
            print(json.dumps(legacy().native_replay(args.replay)))
    elif args.part:
        {"native": native, "workspace": workspace, "retained": REPLAY.retained,
         "map": REPLAY.measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
