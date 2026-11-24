"""Freeze ADR-096 native LEA validity planning without altering earlier Rust units."""

import argparse
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
ADAPTERS, CASES, TESTS, RUNS = 50, 88739, 815, 10


def load(name, path):
    """Load an isolated module from path; return it without changing its source."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# Reuse historical mechanics only in memory, with this checkpoint's own boundary.
BASE = load("validity_planning_helpers", ROOT / "rust/callback-removal-planning/verify.py")
BASE.HERE, BASE.ROOT = HERE, ROOT
BASE.ADAPTERS, BASE.CASES, BASE.TESTS = ADAPTERS, CASES, TESTS
digest, read, rows, freeze, run = BASE.digest, BASE.read, BASE.rows, BASE.freeze, BASE.run


def preserve():
    """Return an audit after checking prior bytes, source pins and native dependencies."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == BASE.PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    prior = read(ROOT / "rust/lea-segment-planning/source-inventory.json")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | prior["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == prior[key]
        assert digest(HERE / "native-build/Release" / name) == prior[key]
    for stem in ("callback-registration", "callback-removal", "callback-clear", "callback-architecture-clear", "callback-thumb", "lea-segment"):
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
    helper = load("validity_retained_core", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve, helper.rust_replay = preserve, BASE.rust_replay
    original = helper.native_replay

    def native_replay(name):
        """Replay every frozen export for adapters whose schema has multiple functions."""
        if name not in ("callback_registration", "callback_removal"):
            return original(name)
        facade = load("validity_retained_" + name, ROOT / "rust/reference" / (name + ".py"))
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
    """Freeze complete native rows after source-derived checks and ten repeat comparisons."""
    facade = load("validity_facade", HERE / "adapter/lea_register_validity.py")
    model = load("validity_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = fields = row_count = 0
    families = {}
    for request in model.workloads():
        text = model.canonical(request)
        actual = facade.scenario(text)
        parsed = json.loads(actual)
        fields += model.validate(request, parsed)
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), request
        scenarios += 1
        row_count += len(parsed)
        family = request["arch"] + "/shape" + str(request["shape"])
        families[family] = families.get(family, 0) + 1
        case = dict(fn="scenario", args=[text])
        inputs.append(case)
        observations.append(case | dict(ok=actual))
    request = next(model.workloads())
    base = model.canonical(request)
    variants = [json.dumps(request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                base.replace('"flags":0', '"flags":-0'),
                base.replace('"flags":0', '"flags":999,"flags":0'),
                base.replace('"flags":0', '"flags":NaN,"flags":0'),
                base.replace('"flags":0', '"flags":Infinity,"flags":0')]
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
    assert analysis["start_here"] == ["lea_register_validity.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(ROOT / "rust/lea-segment-planning/source-inventory.json")
    sources = dict(prior["sources"])
    for name in ("src/libtriton/ast/ast.cpp", "src/libtriton/ast/astContext.cpp",
                 "src/libtriton/includes/triton/ast.hpp", "src/libtriton/arch/arm/armOperandProperties.cpp",
                 "src/libtriton/arch/memoryAccess.cpp", "src/libtriton/arch/bitsVector.cpp",
                 "src/libtriton/arch/immediate.cpp", "src/libtriton/arch/architecture.cpp"):
        sources[name] = digest(SOURCE / name)
    inventory = dict(commit=BASE.PIN, python_version=sys.version.split()[0], sources=sources,
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/lea_register_validity_oracle.dll"),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/lea_register_validity.py")})
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, families=families, runs_per_scenario=RUNS,
                  baseline_native_calls=scenarios, deterministic_comparisons=scenarios * RUNS,
                  complete_observation_rows_per_pass=row_count, independently_checked_fields_per_pass=fields,
                  valid_transport_variants=len(variants), invalid_transport_cases=len(invalid), recordable_cases=len(inputs),
                  model_boundary="Every ordered event/status row and the first 16 fields of each 19-field state row are source-derived. State SMT text/hash/level are frozen, unprojected native regression observations, not independently recomputed by the numeric model.",
                  unmeasured="No arbitrary mutated register metadata, zero-width displacement/GPR fallback, all decoration combinations/modes, lifecycle/donor replacement, BasicBlock simplification, ARM execution, solver or LLVM. Scoped delegate/direct registry coverage requires binding-free implementation tests after approval.")
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def report():
    """Seal measured planning evidence while making no new Rust gate or performance claim."""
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
    assert digest(HERE / "native-build/Release/lea_register_validity_oracle.dll") == inventory["observer_dll_sha256"]
    result = dict(passed=True, checkpoint="ADR-096 native LEA validity planning", native=native_result,
                  retained=retained, workspace=workspace_result, preservation=preserve(),
                  measured_map=dict(adapters=ADAPTERS, cases=CASES, source_pins_unchanged=True),
                  production_rust_changed=False, new_bridge_generated=False,
                  new_rust_diff_gate_benchmark_or_source_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/lea-register-validity-plan.md", "rust/research/lea-register-validity-contracts.md")}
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
