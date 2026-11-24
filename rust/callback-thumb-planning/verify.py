"""Freeze ADR-092 native Thumb planning while preserving completed Rust units."""

import argparse
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ADAPTERS, CASES, TESTS, RUNS = 48, 84754, 791, 10


def load(name, path):
    """Load a helper from path under an isolated name; return the module without editing it."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# Historical verifiers retain their bytes and their original preservation boundaries.
BASE = load("thumb_planning_helpers", ROOT / "rust/callback-removal-planning/verify.py")
BASE.HERE = HERE
BASE.ADAPTERS, BASE.CASES, BASE.TESTS = ADAPTERS, CASES, TESTS
digest, read, rows, freeze, run = BASE.digest, BASE.read, BASE.rows, BASE.freeze, BASE.run


def preserve():
    """Return the preservation audit after checking the initial files, source pins and DLLs."""
    result = BASE.preserve()
    for stem in ("callback-removal", "callback-clear", "callback-architecture-clear"):
        prior = ROOT / "rust" / (stem + "-planning")
        inventory = read(prior / "source-inventory.json")
        dll = stem.replace("-", "_") + "_oracle.dll"
        assert digest(prior / "native-build/Release" / dll) == inventory["observer_dll_sha256"]
        for name, wanted in inventory["sources"].items():
            assert digest(BASE.SOURCE / name) == wanted, name
    return result


def legacy():
    """Return retained native/Rust replay helpers rebound only to this checkpoint's boundary."""
    helper = load("thumb_retained_core", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve, helper.rust_replay = preserve, BASE.rust_replay
    return helper


REPLAY = BASE.REPLAY
REPLAY.HERE, REPLAY.ROOT, REPLAY.__file__ = HERE, ROOT, __file__
REPLAY.ADAPTERS, REPLAY.CASES = ADAPTERS, CASES
REPLAY.preserve, REPLAY.units, REPLAY.freeze, REPLAY.run, REPLAY.legacy = preserve, BASE.units, freeze, run, legacy


def native():
    """Freeze ordered native rows only when each matches the independent model and repeats."""
    facade = load("thumb_facade", HERE / "adapter/callback_thumb.py")
    model = load("thumb_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = fields = row_count = 0
    families = {}
    for request in model.workloads():
        text = model.canonical(request)
        actual, wanted = facade.scenario(text), model.expected(request)
        parsed = json.loads(actual)
        if parsed != wanted:
            if not isinstance(parsed, list):
                raise AssertionError((request, parsed))
            difference = next(((index, left, right) for index, (left, right) in enumerate(zip(parsed, wanted))
                               if left != right), (len(parsed), len(wanted)))
            raise AssertionError((request, difference))
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), request
        scenarios += 1
        fields += sum(len(row) for row in wanted)
        row_count += len(wanted)
        family = request["arch"] + "/" + request["kind"]
        families[family] = families.get(family, 0) + 1
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": actual})
    request = next(model.workloads())
    base = model.canonical(request)
    variants = [json.dumps(request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                base.replace('"initial":0', '"initial":-0'),
                base.replace('"initial":0', '"initial":999,"initial":0'),
                base.replace('"initial":0', '"initial":NaN,"initial":0'),
                base.replace('"initial":0', '"initial":Infinity,"initial":0')]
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
    assert analysis["start_here"] == ["callback_thumb.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(ROOT / "rust/callback-architecture-clear-planning/source-inventory.json")
    sources = dict(prior["sources"])
    for name in ("src/libtriton/includes/triton/astContext.hpp", "src/libtriton/arch/irBuilder.cpp",
                 "src/libtriton/arch/arm/arm32/arm32Semantics.cpp"):
        sources[name] = digest(BASE.SOURCE / name)
    inventory = dict(commit=BASE.PIN, python_version=sys.version.split()[0], sources=sources,
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/callback_thumb_oracle.dll"),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/callback_thumb.py")})
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, families=families, runs_per_scenario=RUNS,
                  baseline_native_calls=scenarios, deterministic_comparisons=scenarios * RUNS,
                  independently_derived_complete_rows_per_pass=row_count,
                  independently_checked_row_fields_per_pass=fields,
                  valid_transport_variants=len(variants), invalid_transport_cases=len(invalid), recordable_cases=len(inputs),
                  model_boundary="Complete real Thumb query/setter rows: both ARM targets and unconfigured symbolic dispatch, all five kinds, duplicate IDs/two slots, true/false and repeated setters, same/cross-kind nesting, pending odd/even PC writes, committed errors, sticky retry, actual LEA refresh/failure, retained seeds/taint/modes/counters/AST/captures. No cached Thumb or output projection.",
                  unmeasured="No reset/reselection, CPU replacement, IT decoder, ARM execution, branch semantics, exclusive-tag Context probes, full graph/registry/path lifetime, destructor reentry, disabled reads, array/aligned branches, solver or LLVM.")
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def report():
    """Seal this plan with measured evidence; return no new Rust implementation claim."""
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
    assert digest(HERE / "native-build/Release/callback_thumb_oracle.dll") == inventory["observer_dll_sha256"]
    result = dict(passed=True, checkpoint="ADR-092 callback-scoped Thumb planning", native=native_result,
                  retained=retained, workspace=workspace_result, preservation=preserve(),
                  measured_map=dict(adapters=ADAPTERS, cases=CASES, source_pins_unchanged=True),
                  production_rust_changed=False, new_bridge_generated=False,
                  new_rust_diff_gate_benchmark_or_source_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/callback-thumb-plan.md", "rust/research/callback-thumb-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Run independent build and DLL-loaded phases, or replay one retained adapter."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        if args.replay in ("callback_registration", "callback_removal"):
            facade = load("thumb_retained_" + args.replay, ROOT / "rust/reference" / (args.replay + ".py"))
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
