"""Reproduce ADR-107 while preserving frozen planning and all historical verifier boundaries."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import difflib
import importlib
import importlib.util
import json
import os
from pathlib import Path
import sys
import tomllib

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/control-flow-disassembly-integration"
PLAN = ROOT / "rust/control-flow-disassembly-planning"
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
SIZE_SOURCES = ["../reference/control_flow_disassembly.py", "../control-flow-disassembly-planning/native/observe.cpp",
                "../memory-disassembly-planning/native/observe.cpp", "../context-disassembly-planning/native/observe.cpp"]
CASES, RETAINED, TOTAL, ADAPTERS, TESTS = 4590, 101500, 106090, 56, 915


def load(name, path):
    """Load an isolated helper without changing its source; return the module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BASE = load("stop_decode_shared_verification", ROOT / "rust/callback-clear-unit/verify.py")
BASE.UNIT, BASE.ROOT, BASE.AUDIT, BASE.PLAN = UNIT, ROOT, AUDIT, PLAN
BASE.CASES, BASE.RETAINED, BASE.TOTAL, BASE.ADAPTERS, BASE.TESTS = CASES, RETAINED, TOTAL, ADAPTERS, TESTS
BASE.SIZE_SOURCES, BASE.__file__ = SIZE_SOURCES, __file__
digest, read, rows, write = BASE.digest, BASE.read, BASE.rows, BASE.write
RAW_RUN = BASE.run


def run(*args, log=None):
    """Run checked diagnostics, resolving generic tool calls to the audited executable."""
    if args and str(args[0]) == "rust-anything":
        args = (TOOL, *args[1:])
    return RAW_RUN(*args, log=log)


BASE.run = run


def proof_sources():
    """Return source fingerprints binding observed diff/gate output to the compiled implementation."""
    names = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
             "rust/arm-context-core/tests/control_flow_disassembly.rs", "rust/control-flow-disassembly-unit/src/port.rs",
             "rust/control-flow-disassembly-unit/src/lib.rs", "rust/control-flow-disassembly-unit/Cargo.toml",
             "rust/control-flow-disassembly-unit/rust-anything.json"]
    return {name: digest(ROOT / name) for name in names}


def preserve():
    """Check entry bytes, immutable recordings/bindings, original source pins and dependencies."""
    assert sys.version.split()[0] == "3.14.6", "Use isolated Python 3.14.6."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    recording = read(AUDIT / "recording.json")
    assert recording["production_sha256_at_recording"] == baseline["files"]["rust/arm-context-core/src/lib.rs"]
    for name, wanted in recording["sha256"].items():
        path = AUDIT / "recorded-manifest.json" if name.endswith("rust-anything.json") else ROOT / name
        assert digest(path) == wanted, f"Immutable recording/generated binding changed: {name}"
    assert digest(ROOT / "rust/reference/control_flow_disassembly.py") == recording["reference_sha256"]
    expected = (PLAN / "adapter/control_flow_disassembly.py").read_bytes().replace(
        b'/ "native-build/Release/', b'/ "control-flow-disassembly-planning/native-build/Release/')
    assert (ROOT / "rust/reference/control_flow_disassembly.py").read_bytes() == expected
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    before = tomllib.loads((AUDIT / "before/Cargo.toml").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))
    current["workspace"]["members"].remove("rust/control-flow-disassembly-unit")
    assert current == before
    before = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [package for package in current["package"] if package not in before["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-control-flow-disassembly"
    current["package"].remove(added[0])
    assert current == before, "Existing dependencies changed"
    inventory = read(PLAN / "source-inventory.json")
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == inventory["commit"]
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    for name, wanted in (read(ROOT / "rust/source-lock.json") | inventory["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(PLAN / name) == wanted, name
    for name, wanted in inventory["retained_serializers_sha256"].items():
        assert digest(ROOT / name) == wanted, name
    assert digest(PLAN / "native-build/Release/control_flow_disassembly_oracle.dll") == inventory["observer_dll_sha256"]
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(PLAN / "native-build/Release" / name) == inventory[key]
    assert digest(TOOL) == read(TOOL_AUDIT / "tool-build.json")["executable_sha256"] == inventory["tool_sha256"]
    if (AUDIT / "generated.json").exists():
        for name, wanted in read(AUDIT / "generated.json").items():
            assert digest(ROOT / name) == wanted, name
    return dict(initial_files=len(baseline["files"]), unchanged_in_place=len(baseline["files"]) - len(approved),
                approved_before_images=len(approved), immutable_planning_recordings_bindings_and_historical_evidence=True,
                only_new_verification_package_in_lockfile=True, production_dependencies_unchanged=True)


BASE.preserve = preserve


def legacy():
    """Reuse replay mechanics in memory under this checkpoint, including multi-export adapters."""
    helper = load("stop_decode_retained_native", ROOT / "rust/context-lea-planning/verify.py")
    multiexport = load("stop_decode_retained_rust", ROOT / "rust/callback-removal-planning/verify.py")
    helper.preserve, helper.rust_replay = preserve, multiexport.rust_replay
    original = helper.native_replay

    def native_replay(name):
        """Replay all exports without resealing any earlier verification boundary."""
        if name not in ("callback_registration", "callback_removal"):
            return original(name)
        facade = load("stop_decode_retained_" + name, ROOT / "rust/reference" / (name + ".py"))
        cases = rows(ROOT / "rust" / (name.replace("_", "-") + "-unit") / "cases.jsonl")
        assert all(getattr(facade, case["fn"])(*case["args"]) == case["ok"] for case in cases)
        return dict(native=len(cases))

    helper.native_replay = native_replay
    return helper


BASE.legacy = legacy


def retained():
    """Freshly compare all 55 retained native/Rust corpora after the full workspace build."""
    assert read(AUDIT / "workspace.json")["debug"]["passed"]
    helper = legacy()

    def replay(unit):
        """Replay one native corpus in isolation and return matching native/Rust counts."""
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log="native-" + name))
        count = helper.rust_replay(unit)
        assert native["native"] == count
        print(f"Retained {name}: native/Rust {count}/{count}", flush=True)
        return name, native | dict(rust=count)

    with ThreadPoolExecutor(max_workers=3) as pool:
        result = dict(pool.map(replay, [unit for unit in BASE.units() if unit != UNIT]))
    assert len(result) == 55 and sum(row["rust"] for row in result.values()) == RETAINED
    write(AUDIT / "retained.json", dict(adapters=55, native_cases=RETAINED, rust_cases=RETAINED, replays=result))


def native_check(cases):
    """Recheck frozen complete rows, source-derived invariants, native composition and ten repeats."""
    facade = load("stop_decode_native", ROOT / "rust/reference/control_flow_disassembly.py")
    model = load("stop_decode_model", PLAN / "corpus.py")
    frozen = {case["args"][0]: case["ok"] for case in rows(PLAN / "observations.jsonl")}
    scenarios = checks = row_count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual = frozen[text]
        parsed = json.loads(actual)
        checks += model.validate(request, parsed)
        row_count += len(parsed)
        composed = facade._observer()(facade.ARCHES.index(request["arch"]),
                                      *(request[key] for key in facade.FIELDS), 1).decode("utf-8")
        assert composed == actual
        assert all(facade.scenario(text) == actual for _ in range(10)), request
        scenarios += 1
    assert all(facade.scenario(*case["args"]) == case["ok"] for case in cases)
    assert (scenarios, row_count, checks) == (4306, 215104, 436777)
    return dict(scenarios=scenarios, deterministic_comparisons=43060, complete_defined_rows_per_pass=row_count,
                source_derived_checks_per_pass=checks, full_native_compositions=scenarios, all_native_cases=len(cases),
                model_boundary="Both native compositions share the CPU decoder; complete decoded metadata, late failures, hidden IT probes and dispatch completeness remain native regression evidence. Python independently checks successful-result cursor/fetch/stop/block rules, observed callback sequencing, sparse memory and live/retry state. Captured-buffer/termination assertions apply only to successful results, and callback counts are conditional on observed callbacks. Native copied Thumb is never read.")


def transport_inputs():
    """Return 24 additional JSON parsing traps without changing recorded inputs/results."""
    base = '{"arch":"thumb","program":14,"address":0,"callback":0,"entry":0}'
    result = [base.replace('"address":0', '"address":' + token) for token in
              ("-0.0", "0e0", "false", "1e9999", "NaN", "Infinity", "-Infinity", '"0"', "[]", "{}")]
    result += [base.replace('"address":0', '"address":' + "9" * 5000), "[" * 1200 + "0" + "]" * 1200,
               base + "\0", base.replace("thumb", "th\\u0075mb"), base.replace("thumb", "\\ud800"),
               base.replace('"arch"', '"\\u0061rch"'), base.replace('"address":0', '"address":NaN,"address":-0'),
               base.replace('"address":0', '"address":0,"address":false'),
               base.replace('"program":14', '"program":16'), base.replace('"callback":0', '"callback":12'),
               base.replace('"entry":0', '"entry":2'), base.replace('"program":14', '"program":4'),
               base.replace("thumb", "ｔｈｕｍｂ"), "\ufeff" + base]
    assert len(result) == len(set(result)) == 24
    return result


def shadows(cases):
    """Replay all recorded cases in old/shadow/new/original-override modes with zero mismatches."""
    name, switch = "ferriton_control_flow_disassembly_shadow", "RUST_ANYTHING_UNIT_FERRITON_CONTROL_FLOW_DISASSEMBLY"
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
            assert shadow.stats == dict(calls=len(cases) if mode == "shadow" else 0, mismatches=0)
            result[mode] = dict(cases=len(cases), **shadow.stats)
    finally:
        for key, value in saved.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
    return result


def unit_check(reuse_tool_proof=False):
    """Require exact diff/gate, native repeats, extra parsing traps and all shadow modes."""
    cases = rows(UNIT / "cases.jsonl")
    assert len(cases) == CASES and all(case in cases for case in rows(PLAN / "observations.jsonl"))
    if reuse_tool_proof:
        assert read(AUDIT / "tool-proof-sources.json") == proof_sources()
        diff, gate = read(AUDIT / "diff.json"), read(AUDIT / "gate.json")
    else:
        run(TOOL, "build", UNIT, log="unit-build")
        diff = json.loads(run(TOOL, "diff", UNIT, "--json", log="unit-diff"))
        gate = json.loads(run(TOOL, "gate", UNIT, "--json", log="unit-gate"))
        write(AUDIT / "diff.json", diff)
        write(AUDIT / "gate.json", gate)
        write(AUDIT / "tool-proof-sources.json", proof_sources())
    assert diff["total"] == diff["passed"] == CASES and not diff["failed"]
    assert gate["passed"] and len(gate["checks"]) == 12 and all(check["passed"] for check in gate["checks"])
    if not (UNIT / "shadow/ferriton_control_flow_disassembly_shadow.py").exists():
        run(TOOL, "shadow", UNIT, log="shadow-generation")
    generated = read(AUDIT / "generated.json")
    shadow = UNIT / "shadow/ferriton_control_flow_disassembly_shadow.py"
    key = shadow.relative_to(ROOT).as_posix()
    if key in generated:
        assert digest(shadow) == generated[key]
    else:
        generated[key] = digest(shadow)
        write(AUDIT / "generated.json", generated)
    native = native_check(cases)
    sys.path.insert(0, str(UNIT / "python"))
    port = importlib.import_module("ferriton_control_flow_disassembly")
    facade = load("stop_decode_transport", ROOT / "rust/reference/control_flow_disassembly.py")
    extra = []
    for text in transport_inputs():
        actual = facade.scenario(text)
        assert all(facade.scenario(text) == actual for _ in range(10))
        assert port.scenario(text) == actual
        extra.append(dict(fn="scenario", args=[text], ok=actual))
    path = AUDIT / "transport-observations.jsonl"
    content = "".join(json.dumps(case, sort_keys=True, separators=(",", ":")) + "\n" for case in extra)
    if path.exists():
        assert path.read_bytes() == content.encode("utf-8")
    else:
        path.write_text(content, encoding="utf-8", newline="\n")
    write(AUDIT / "unit.json", dict(cases=CASES, frozen_inputs=4379, gate_checks=12, native=native,
                                   shadows=shadows(cases), additional_native_rust_transport_cases=len(extra)))
    print("New unit 4590/4590, gate 12/12, four clean shadows and 24 additional transport traps", flush=True)


def report():
    """Seal measured results, exact implementation patch and preservation/document receipts."""
    BASE.measured_map()
    unit, previous, checks = read(AUDIT / "unit.json"), read(AUDIT / "retained.json"), read(AUDIT / "workspace.json")
    assert unit["cases"] == CASES and unit["gate_checks"] == 12
    assert previous["adapters"] == 55 and previous["native_cases"] == previous["rust_cases"] == RETAINED
    assert all(row["passed"] for row in checks.values()) and checks["test"]["tests_passed"] == TESTS
    changed = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs"]
    patch = []
    for name in changed:
        before = (AUDIT / "before" / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        after = (ROOT / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        patch.extend(difflib.unified_diff(before, after, fromfile="before/" + name, tofile=name))
    (AUDIT / "implementation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    result = dict(passed=True, checkpoint="ADR-107 Context memory control-flow-stop disassembly implementation",
                  unit=unit, retained=previous, workspace=checks, bench=read(AUDIT / "bench.json"), preservation=preserve(),
                  mapped_adapters=ADAPTERS, total_recorded_cases=TOTAL, production_binding_free=True,
                  known_behavior_differences_within_compared_contract=[],
                  approved_behavior_boundaries=["Returned Instruction clones use ADR-029 false Thumb; copied native Thumb is undefined and never observed.",
                                                "Fallible result growth occurs after decode and before append, with the approved Rust capacity diagnostic and no hard count cap. Other clone allocations remain standard; native exhaustion/messages are not compared.",
                                                "Direct BasicBlock vector appends preserve labels; mutable filters, suspended result/current-instruction alias mutation and active CPU lifecycle/donor changes remain outside this unit."],
                  verification_scope="Complete native observations/compositions/repeats and Python successful-result outer-loop invariants; both native paths share the decoder. Callback completeness, decoded fields, late failures and hidden IT remain regression data as described in ADR-106 MODEL-REVIEW.md. Binding-free and bridge tests plus 24 extra parsing traps. Gate scans the catching adapter; direct tests/frozen cases reach core errors. Locked offline workspace commands check root Cargo.lock despite the unit-local gate warning. No arbitrary opcode/graph-lifetime, allocator-exhaustion, mutable-filter, execution/IR, activation or application-speed claim.",
                  binding_free_tests=18, bridge_tests=3,
                  gate_tool=read(TOOL_AUDIT / "tool-build.json"))
    names = changed + ["rust/arm-context-core/tests/control_flow_disassembly.rs", "rust/control-flow-disassembly-unit/src/port.rs",
                       "rust/control-flow-disassembly-unit/src/lib.rs", "rust/control-flow-disassembly-unit/Cargo.toml", "rust/control-flow-disassembly-unit/verify.py",
                       "rust/reference/control_flow_disassembly.py", "rust/control-flow-disassembly-unit/shadow/ferriton_control_flow_disassembly_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md",
            "rust/control-flow-disassembly-unit/CHECKPOINT.md", "rust/control-flow-disassembly-integration/AUDIT.md"]
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in docs}
    artifacts = sorted(path for path in AUDIT.rglob("*") if path.is_file()
                       and not {"before", "logs", "native-build", "__pycache__"}.intersection(path.relative_to(AUDIT).parts)
                       and path.name != "validation.json" and path.suffix != ".log")
    result["artifacts_sha256"] = {path.relative_to(AUDIT).as_posix(): digest(path) for path in artifacts}
    write(AUDIT / "validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "mapped_adapters", "total_recorded_cases")}), flush=True)


def main():
    """Run isolated build and DLL-loaded phases without modifying historical verifier sources."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("workspace", "retained", "unit", "bench", "report"))
    parser.add_argument("--replay")
    parser.add_argument("--reuse-tool-proof", action="store_true", help="Reuse observed diff/gate only with exact compiled-source fingerprints.")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
    elif args.part:
        {"workspace": BASE.workspace, "retained": retained, "unit": lambda: unit_check(args.reuse_tool_proof),
         "bench": BASE.benchmark, "report": report}[args.part]()
    else:
        for part in ("workspace", "retained", "unit", "bench", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
