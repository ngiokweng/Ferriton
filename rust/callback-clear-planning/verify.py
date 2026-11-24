"""Freeze ADR-088 native idle-clear evidence while preserving the completed Rust units."""

import argparse
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ADAPTERS, CASES, TESTS, RUNS = 46, 80445, 768, 10


def load(name, path):
    """Load a helper from path under an isolated name without changing its source."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# Retain the historical verifiers byte for byte; only these in-memory globals move.
BASE = load("clear_planning_helpers", ROOT / "rust/callback-removal-planning/verify.py")
BASE.HERE = HERE
BASE.ADAPTERS, BASE.CASES, BASE.TESTS = ADAPTERS, CASES, TESTS
digest, read, rows, freeze, run = BASE.digest, BASE.read, BASE.rows, BASE.freeze, BASE.run


def preserve():
    """Check the full initial dirty boundary, source pin, native DLLs and source-aware gate."""
    result = BASE.preserve()
    prior = ROOT / "rust/callback-removal-planning"
    inventory = read(prior / "source-inventory.json")
    assert digest(prior / "native-build/Release/callback_removal_oracle.dll") == inventory["observer_dll_sha256"]
    return result


def legacy():
    """Reuse native/Rust replay mechanics under this checkpoint's preservation boundary."""
    helper = load("clear_retained_core", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve, helper.rust_replay = preserve, BASE.rust_replay
    return helper


REPLAY = BASE.REPLAY
REPLAY.HERE, REPLAY.ROOT, REPLAY.__file__ = HERE, ROOT, __file__
REPLAY.ADAPTERS, REPLAY.CASES = ADAPTERS, CASES
REPLAY.preserve, REPLAY.units, REPLAY.freeze, REPLAY.run, REPLAY.legacy = preserve, BASE.units, freeze, run, legacy


def native():
    """Freeze complete independently modeled idle-clear rows and strict transport cases."""
    facade = load("clear_facade", HERE / "adapter/callback_clear.py")
    model = load("clear_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = fields = row_count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual, wanted = facade.scenario(text), model.expected(request)
        assert json.loads(actual) == wanted, (request, actual, wanted)
        for _ in range(RUNS):
            repeated = facade.scenario(text)
            assert repeated == actual and json.loads(repeated) == wanted, request
        scenarios += 1
        fields += sum(len(row) for row in wanted)
        row_count += len(wanted)
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": actual})
    request = next(model.workloads())
    base = model.canonical(request)
    variants = [json.dumps(request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                base.replace('"failure":0', '"failure":-0'),
                base.replace('"failure":0', '"failure":999,"failure":0'),
                base.replace('"failure":0', '"failure":NaN,"failure":0'),
                base.replace('"failure":0', '"failure":Infinity,"failure":0')]
    for text in variants:
        actual = facade.scenario(base)
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": actual})
    invalid = list(model.invalid_requests())
    assert len(invalid) == len(set(invalid))
    for text in invalid:
        assert all(facade.scenario(text) == facade.INVALID for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": facade.INVALID})
    assert len(inputs) == len({case["args"][0] for case in inputs})
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["callback_clear.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(ROOT / "rust/callback-removal-planning/source-inventory.json")
    inventory = dict(commit=BASE.PIN, python_version=sys.version.split()[0], sources=prior["sources"],
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/callback_clear_oracle.dll"),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/callback_clear.py")})
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, runs_per_scenario=RUNS, baseline_native_calls=scenarios,
                  deterministic_comparisons=scenarios * RUNS,
                  independently_derived_complete_rows_per_pass=row_count,
                  independently_checked_row_fields_per_pass=fields,
                  valid_transport_variants=len(variants), invalid_transport_cases=len(invalid), recordable_cases=len(inputs),
                  model_boundary="Every complete event/snapshot row is source-derived. Clear only after all invocations return/unwind; all reinstallation masks, repeated clears, duplicate IDs, concrete throw suppression, symbolic throw/null retry, current state and finite capture weak probes.",
                  unmeasured="No native active clear or throw-after-active-clear witness, scoped implementation, destructor order/reentry, arbitrary symbolic replacements, full graph/registry/path lifetime, LEA refresh, disabled reads, array/aligned branches, Context lifecycle, CPU replacement or ARM execution.")
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def report():
    """Seal the concrete planning checkpoint without claiming new scoped Rust parity or a gate."""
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
        assert digest(BASE.SOURCE / name) == wanted, name
    assert digest(HERE / "native-build/Release/callback_clear_oracle.dll") == inventory["observer_dll_sha256"]
    result = dict(passed=True, checkpoint="ADR-088 callback clear planning",
                  native=native_result, retained=retained, workspace=workspace_result, preservation=preserve(),
                  measured_map=dict(adapters=ADAPTERS, cases=CASES, source_pins_unchanged=True),
                  production_rust_changed=False, new_bridge_generated=False,
                  scoped_clear_is_proposed_rust_only_extension=True,
                  new_rust_diff_gate_benchmark_or_source_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/callback-clear-plan.md", "rust/research/callback-clear-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Run builds and DLL-loaded phases separately while retaining historical evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        if args.replay in ("callback_registration", "callback_removal"):
            facade = load("clear_retained_" + args.replay, ROOT / "rust/reference" / (args.replay + ".py"))
            cases = rows(ROOT / "rust" / (args.replay.replace("_", "-") + "-unit") / "cases.jsonl")
            for index, case in enumerate(cases, 1):
                assert getattr(facade, case["fn"])(*case["args"]) == case["ok"], index
            print(json.dumps(dict(native=len(cases))))
        else:
            print(json.dumps(legacy().native_replay(args.replay)))
    elif args.part:
        {"native": native, "workspace": BASE.workspace, "retained": REPLAY.retained,
         "map": REPLAY.measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
