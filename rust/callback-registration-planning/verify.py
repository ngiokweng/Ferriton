"""Freeze ADR-084 native registration planning while preserving all previous bytes."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
PRIOR = ROOT / "rust/callback-mode-planning"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
ADAPTERS, CASES, TESTS, RUNS = 44, 72345, 747, 10


def load(name, path):
    """Load an existing helper under an isolated name and return its module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the SHA-256 of a file's exact bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Read JSON, accepting historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def freeze(name, value, lines=False):
    """Write new evidence once; reject changes to previously frozen evidence."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command from ROOT and retain complete named diagnostics."""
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
    """Check the original dirty workspace boundary, source pin and native/tool binaries."""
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
    tool = ROOT / "rust/context-lea-integration"
    assert digest(tool / "tool-target/debug/rust-anything.exe") == read(tool / "tool-build.json")["executable_sha256"]
    return dict(prior_files_preserved_in_place=len(baseline["files"]) - len(baseline["docs"]),
                documentation_before_images=len(baseline["docs"]), source_lock_entries=len(lock),
                retained_native_sources=len(inventory["sources"]),
                production_cargo_recordings_bindings_and_historical_evidence_unchanged=True)


def units():
    """Return the 44 retained verification adapters without generating another bridge."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == ADAPTERS
    return found


# Only this process's helper globals are rebound; historical files retain their boundaries.
REPLAY = load("callback_registration_retained", ROOT / "rust/memory-concretization-planning/verify.py")
REPLAY.HERE, REPLAY.ROOT, REPLAY.__file__ = HERE, ROOT, __file__
REPLAY.ADAPTERS, REPLAY.CASES = ADAPTERS, CASES
REPLAY.preserve, REPLAY.units, REPLAY.freeze, REPLAY.run = preserve, units, freeze, run


def native():
    """Freeze complete source-derived native traces, determinism and strict transport cases."""
    facade = load("registration_facade", HERE / "adapter/callback_registration.py")
    model = load("registration_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = fields = row_count = 0
    valid_variants = invalid_cases = 0
    for function, workloads, expected, invalid in (
        ("scenario", model.workloads, model.expected, model.invalid_requests),
        ("lea_scenario", model.lea_workloads, model.lea_expected, model.lea_invalid_requests),
    ):
        observe = getattr(facade, function)
        for request in workloads():
            case_text = model.canonical(request)
            actual = observe(case_text)
            wanted = expected(request)
            assert json.loads(actual) == wanted, (function, request, actual, wanted)
            for _ in range(RUNS):
                repeated = observe(case_text)
                assert repeated == actual and json.loads(repeated) == wanted, (function, request)
            scenarios += 1
            fields += sum(len(row) for row in wanted)
            row_count += len(wanted)
            case = {"fn": function, "args": [case_text]}
            inputs.append(case)
            observations.append(case | {"ok": actual})
        request = next(workloads())
        base = model.canonical(request)
        variants = [json.dumps(request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                    base.replace('"failure":0', '"failure":-0'),
                    base.replace('"failure":0', '"failure":999,"failure":0')]
        for case_text in variants:
            actual = observe(base)
            assert all(observe(case_text) == actual for _ in range(RUNS))
            case = {"fn": function, "args": [case_text]}
            inputs.append(case)
            observations.append(case | {"ok": actual})
        invalid_values = list(invalid())
        assert len(invalid_values) == len(set(invalid_values))
        for case_text in invalid_values:
            assert all(observe(case_text) == facade.INVALID for _ in range(RUNS)), (function, case_text)
            case = {"fn": function, "args": [case_text]}
            inputs.append(case)
            observations.append(case | {"ok": facade.INVALID})
        valid_variants += len(variants)
        invalid_cases += len(invalid_values)
    assert len(inputs) == len({(row["fn"], row["args"][0]) for row in inputs})
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["callback_registration.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(PRIOR / "source-inventory.json")
    sources = prior["sources"].copy()
    for name in ("src/libtriton/includes/triton/callbacks.hpp", "src/libtriton/includes/triton/comparableFunctor.hpp"):
        sources[name] = digest(SOURCE / name)
    inventory = dict(commit=PIN, python_version=sys.version.split()[0], sources=sources,
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/callback_registration_oracle.dll"),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/callback_registration.py")})
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, registration_scenarios=2856, mutable_lea_scenarios=6,
                  runs_per_scenario=RUNS, baseline_native_calls=scenarios,
                  deterministic_comparisons=scenarios * RUNS,
                  independently_derived_complete_rows_per_pass=row_count,
                  independently_checked_row_fields_per_pass=fields,
                  valid_transport_variants=valid_variants, invalid_transport_cases=invalid_cases,
                  recordable_cases=len(inputs),
                  model_boundary="Every complete event/snapshot row is source-derived. Includes bounded chained appends, equal identities, concrete suppression, guarded symbolic/cross-kind nesting, committed exceptions/null results, actual mutable read operands and LEA refresh failures.",
                  unmeasured="No active-list removal/clear, Context reset/replacement, full registry/path/owner lifetime, symbolic replacement nodes, callbacks-disabled memory reads, array/aligned read branch, unbounded append/recursion or ARM execution witness.")
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def workspace():
    """Run locked offline checks over all current production and test targets."""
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
    """Seal this checkpoint's proofs and documents without claiming a new Rust port."""
    native_result = read(HERE / "native-results.json")
    retained = read(HERE / "retained-results.json")
    workspace_result = read(HERE / "workspace-results.json")
    mapped = read(HERE / "measured-port-map.json")
    inventory = read(HERE / "source-inventory.json")
    assert retained["adapters"] == ADAPTERS and retained["native_cases"] == retained["rust_cases"] == CASES
    assert all(row["passed"] for row in workspace_result.values())
    assert workspace_result["test"]["tests_passed"] == TESTS
    assert len(mapped["ports"]) == ADAPTERS and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert sum(port["cases"] for port in mapped["ports"]) == CASES
    assert native_result["recordable_cases"] == len([line for line in (HERE / "inputs.jsonl").read_text(encoding="utf-8").split("\n") if line])
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    assert digest(HERE / "native-build/Release/callback_registration_oracle.dll") == inventory["observer_dll_sha256"]
    result = dict(passed=True, checkpoint="ADR-084 callback-scoped registration planning",
                  native=native_result, retained=retained, workspace=workspace_result, preservation=preserve(),
                  measured_map=dict(adapters=ADAPTERS, cases=CASES, source_pins_unchanged=True),
                  production_rust_changed=False, new_bridge_generated=False,
                  new_rust_diff_gate_benchmark_or_source_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/callback-registration-plan.md", "rust/research/callback-list-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Run separate phases so Windows DLL loads cannot interfere with native builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(REPLAY.legacy().native_replay(args.replay)))
    elif args.part:
        {"native": native, "workspace": workspace, "retained": REPLAY.retained,
         "map": REPLAY.measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
