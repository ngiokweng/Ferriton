"""Freeze ADR-100 count-bounded memory decoder planning without changing retained implementations."""

import argparse
from collections import Counter
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
ADAPTERS, CASES, TESTS, RUNS = 52, 94608, 843, 10


def load(name, path):
    """Load an isolated module from path and return it without changing its source."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# Historical mechanics are rebound only in memory, under this checkpoint's boundary.
BASE = load("disassembly_planning_helpers", ROOT / "rust/callback-removal-planning/verify.py")
BASE.HERE, BASE.ROOT = HERE, ROOT
BASE.ADAPTERS, BASE.CASES, BASE.TESTS = ADAPTERS, CASES, TESTS
digest, read, rows, freeze, run = BASE.digest, BASE.read, BASE.rows, BASE.freeze, BASE.run


def preserve():
    """Return a preservation audit after checking initial bytes, native pins and tools."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == BASE.PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    prior = read(ROOT / "rust/context-disassembly-planning/source-inventory.json")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | prior["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == prior[key]
        assert digest(HERE / "native-build/Release" / name) == prior[key]
    for stem in ("callback-registration", "callback-removal", "callback-clear", "callback-architecture-clear",
                 "callback-thumb", "lea-segment", "lea-register-validity", "context-disassembly"):
        checkpoint = ROOT / "rust" / (stem + "-planning")
        inventory = read(checkpoint / "source-inventory.json")
        assert digest(checkpoint / "native-build/Release" / (stem.replace("-", "_") + "_oracle.dll")) == inventory["observer_dll_sha256"]
    tool = ROOT / "rust/context-lea-integration"
    assert digest(tool / "tool-target/debug/rust-anything.exe") == read(tool / "tool-build.json")["executable_sha256"]
    return dict(initial_files=len(baseline["files"]), prior_files_preserved_in_place=len(baseline["files"]) - len(baseline["docs"]),
                documentation_before_images=len(baseline["docs"]), source_lock_entries=len(lock),
                prior_researched_native_sources=len(prior["sources"]), production_cargo_recordings_bindings_and_historical_evidence_unchanged=True)


def legacy():
    """Return replay helpers for unchanged one- and multiple-export native/Rust bridges."""
    helper = load("disassembly_retained_core", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve, helper.rust_replay = preserve, BASE.rust_replay
    original = helper.native_replay

    def native_replay(name):
        """Replay every frozen export for adapters whose schema has multiple functions."""
        if name not in ("callback_registration", "callback_removal"):
            return original(name)
        facade = load("disassembly_retained_" + name, ROOT / "rust/reference" / (name + ".py"))
        cases = rows(ROOT / "rust" / (name.replace("_", "-") + "-unit") / "cases.jsonl")
        for index, case in enumerate(cases, 1):
            assert getattr(facade, case["fn"])(*case["args"]) == case["ok"], (name, index)
        return dict(native=len(cases))

    helper.native_replay = native_replay
    return helper


BASE.preserve = preserve
REPLAY = BASE.REPLAY
REPLAY.HERE, REPLAY.ROOT, REPLAY.__file__ = HERE, ROOT, __file__
REPLAY.ADAPTERS, REPLAY.CASES = ADAPTERS, CASES
REPLAY.preserve, REPLAY.units, REPLAY.freeze, REPLAY.run, REPLAY.legacy = preserve, BASE.units, freeze, run, legacy


def native():
    """Freeze full native snapshots after invariant checks and ten exact repeat runs."""
    facade = load("disassembly_facade", HERE / "adapter/memory_disassembly.py")
    model = load("disassembly_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = assertions = row_count = 0
    families, failures = Counter(), Counter()
    for request in model.workloads():
        text = model.canonical(request)
        actual = facade.scenario(text)
        parsed = json.loads(actual)
        try:
            assertions += model.validate(request, parsed)
        except (AssertionError, IndexError, TypeError):
            print(model.canonical(request), flush=True)
            raise
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), request
        scenarios += 1
        row_count += len(parsed)
        families[request["arch"]] += 1
        failures.update(row[4] for row in parsed if row[0] == "result" and not row[2])
        case = dict(fn="scenario", args=[text])
        inputs.append(case)
        observations.append(case | dict(ok=actual))
    request = next(model.workloads())
    base = model.canonical(request)
    variants = [json.dumps(request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                base.replace('"count":0', '"count":-0'),
                base.replace('"count":0', '"count":999,"count":0'),
                base.replace('"count":0', '"count":NaN,"count":0'),
                base.replace('"count":0', '"count":Infinity,"count":0')]
    for text in variants:
        actual = facade.scenario(base)
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), text
        case = dict(fn="scenario", args=[text])
        inputs.append(case)
        observations.append(case | dict(ok=actual))
    invalid = list(model.invalid_requests())
    assert len(invalid) == len(set(invalid))
    for text in invalid:
        assert all(facade.scenario(text) == facade.INVALID for _ in range(RUNS)), text
        case = dict(fn="scenario", args=[text])
        inputs.append(case)
        observations.append(case | dict(ok=facade.INVALID))
    assert len(inputs) == len({case["args"][0] for case in inputs})
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["memory_disassembly.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(ROOT / "rust/context-disassembly-planning/source-inventory.json")
    sources = dict(prior["sources"])
    for name in ("src/libtriton/arch/architecture.cpp", "src/libtriton/arch/instruction.cpp",
                 "src/libtriton/arch/operandWrapper.cpp", "src/libtriton/includes/triton/instruction.hpp",
                 "src/libtriton/includes/triton/armOperandProperties.hpp", "src/libtriton/includes/triton/context.hpp", "src/libtriton/includes/triton/architecture.hpp"):
        sources[name] = digest(SOURCE / name)
    inventory = dict(commit=BASE.PIN, python_version=sys.version.split()[0], sources=sources,
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/memory_disassembly_oracle.dll"),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/memory_disassembly.py")})
    inventory["retained_serializer_sha256"] = digest(ROOT / "rust/context-disassembly-planning/native/observe.cpp")
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, families=dict(families), runs_per_scenario=RUNS,
                  baseline_native_calls=scenarios, deterministic_comparisons=scenarios * RUNS,
                  complete_observation_rows_per_pass=row_count, source_derived_assertions_per_pass=assertions,
                  errors=dict(failures), valid_transport_variants=len(variants), invalid_transport_cases=len(invalid),
                  recordable_cases=len(inputs),
                  model_boundary="Independent checks cover architecture/count/defined-byte guards, byte callback order, captured-address reads, first/middle fetch mutations, sparse memory, CPU state, callback suppression/retry, loop cursor versus PC labeling, buffer tails and fresh effects. Successful decoded sizes are regression inputs to cursor checks; failed Thumb groups check only two/four-byte increments. Complete IDs/text/operands, late decoder errors and IT progression are unprojected native regression observations. Returned native Thumb is uninitialized and never read; safe Rust follows ADR-029 clone(false).",
                  unmeasured="Counts are 0,1,2,5; no allocator-exhaustion or giant-capacity native probes. No native returned-Thumb parity claim, arbitrary metadata, custom callback LEA refresh, same-instruction alias mutation, active lifecycle/donor replacement, graph lifetimes, BasicBlock/filter decoding, ARM execution, solver or LLVM. Actual scoped Rust delegates and deterministic clone policy require direct tests after approval.")
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def report():
    """Seal this planning checkpoint without claiming a new Rust gate or benchmark."""
    native_result, retained = read(HERE / "native-results.json"), read(HERE / "retained-results.json")
    workspace_result, mapped = read(HERE / "workspace-results.json"), read(HERE / "measured-port-map.json")
    inventory = read(HERE / "source-inventory.json")
    assert retained["adapters"] == ADAPTERS and retained["native_cases"] == retained["rust_cases"] == CASES
    assert all(row["passed"] for row in workspace_result.values()) and workspace_result["test"]["tests_passed"] == TESTS
    assert len(mapped["ports"]) == ADAPTERS and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert sum(port["cases"] for port in mapped["ports"]) == CASES
    assert native_result["recordable_cases"] == len(rows(HERE / "inputs.jsonl"))
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    assert digest(HERE / "native-build/Release/memory_disassembly_oracle.dll") == inventory["observer_dll_sha256"]
    assert digest(ROOT / "rust/context-disassembly-planning/native/observe.cpp") == inventory["retained_serializer_sha256"]
    result = dict(passed=True, checkpoint="ADR-100 native Context count-bounded memory disassembly planning", native=native_result,
                  retained=retained, workspace=workspace_result, preservation=preserve(),
                  measured_map=dict(adapters=ADAPTERS, cases=CASES, source_pins_unchanged=True),
                  production_rust_changed=False, new_bridge_generated=False,
                  new_rust_diff_gate_benchmark_or_source_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/memory-disassembly-plan.md", "rust/research/memory-disassembly-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Run separate native/build/replay/map/report phases, or one retained adapter replay."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
    elif args.part:
        {"native": native, "workspace": BASE.workspace, "retained": REPLAY.retained,
         "map": REPLAY.measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
