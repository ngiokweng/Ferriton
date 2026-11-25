"""Reproduce ADR-103 without modifying frozen planning or historical verifier boundaries."""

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
AUDIT = ROOT / "rust/basic-block-integration"
PLAN = ROOT / "rust/basic-block-planning"
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
SIZE_SOURCES = ["../reference/basic_block.py", "../basic-block-planning/native/observe.cpp",
                "../memory-disassembly-planning/native/observe.cpp", "../context-disassembly-planning/native/observe.cpp"]
CASES, RETAINED, TOTAL, ADAPTERS, TESTS = 1431, 98381, 99812, 54, 876


def load(name, path):
    """Load an isolated helper without changing its original source; return the module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BASE = load("block_implementation_helpers", ROOT / "rust/callback-clear-unit/verify.py")
BASE.UNIT, BASE.ROOT, BASE.AUDIT, BASE.PLAN = UNIT, ROOT, AUDIT, PLAN
BASE.CASES, BASE.RETAINED, BASE.TOTAL, BASE.ADAPTERS, BASE.TESTS = CASES, RETAINED, TOTAL, ADAPTERS, TESTS
BASE.SIZE_SOURCES, BASE.__file__ = SIZE_SOURCES, __file__
digest, read, rows, write = BASE.digest, BASE.read, BASE.rows, BASE.write
RAW_RUN = BASE.run


def run(*args, log=None):
    """Run checked diagnostics, resolving generic rust-anything calls to the audited executable."""
    if args and str(args[0]) == "rust-anything":
        args = (TOOL, *args[1:])
    return RAW_RUN(*args, log=log)


BASE.run = run


def proof_sources():
    """Return exact fingerprints binding the previously observed tool proof to compiled sources."""
    names = ["Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs",
             "rust/ast-foundation-core/tests/basic_block.rs", "rust/basic-block-unit/src/port.rs",
             "rust/basic-block-unit/src/lib.rs", "rust/basic-block-unit/Cargo.toml", "rust/basic-block-unit/rust-anything.json"]
    return {name: digest(ROOT / name) for name in names}


def preserve():
    """Check entry bytes, recording/binding receipts, source pins and unchanged dependencies."""
    assert sys.version.split()[0] == "3.14.6", "Use isolated Python 3.14.6."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    extension = read(AUDIT / "documentation-extension.json")
    assert extension["allowed"] == ["rust/GLOSSARY.md"]
    approved.update(extension["allowed"])
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    recording = read(AUDIT / "recording.json")
    for name, wanted in recording["sha256"].items():
        path = AUDIT / "recorded-manifest.json" if name.endswith("rust-anything.json") else ROOT / name
        assert digest(path) == wanted, f"Immutable recording or generated binding changed: {name}"
    assert digest(ROOT / "rust/reference/basic_block.py") == recording["reference_sha256"]
    expected = (PLAN / "adapter/basic_block.py").read_bytes().replace(
        b'/ "native-build/Release/', b'/ "basic-block-planning/native-build/Release/')
    assert (ROOT / "rust/reference/basic_block.py").read_bytes() == expected
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    before = tomllib.loads((AUDIT / "before/Cargo.toml").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))
    current["workspace"]["members"].remove("rust/basic-block-unit")
    assert current == before
    before = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [package for package in current["package"] if package not in before["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-basic-block"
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
    for name, wanted in inventory["retained_serializers_sha256"].items():
        assert digest(ROOT / name) == wanted, name
    assert digest(Path(inventory["msvc_vector"]["path"])) == inventory["msvc_vector"]["sha256"]
    assert digest(PLAN / "native-build/Release/basic_block_oracle.dll") == inventory["observer_dll_sha256"]
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(PLAN / "native-build/Release" / name) == inventory[key]
    assert digest(TOOL) == read(TOOL_AUDIT / "tool-build.json")["executable_sha256"]
    if (AUDIT / "generated.json").exists():
        for name, wanted in read(AUDIT / "generated.json").items():
            assert digest(ROOT / name) == wanted, name
    return dict(initial_files=len(baseline["files"]), unchanged_in_place=len(baseline["files"]) - len(approved),
                approved_before_images=len(approved), immutable_planning_recordings_bindings_and_historical_evidence=True,
                only_new_verification_package_in_lockfile=True, production_dependencies_unchanged=True)


BASE.preserve = preserve


def legacy():
    """Reuse replay mechanics in memory under this checkpoint's boundary, including all exports."""
    helper = load("block_retained_native", ROOT / "rust/context-lea-planning/verify.py")
    multiexport = load("block_retained_rust", ROOT / "rust/callback-removal-planning/verify.py")
    helper.preserve, helper.rust_replay = preserve, multiexport.rust_replay
    original = helper.native_replay

    def native_replay(name):
        """Replay every retained function against native without resealing its historical verifier."""
        if name not in ("callback_registration", "callback_removal"):
            return original(name)
        facade = load("block_retained_" + name, ROOT / "rust/reference" / (name + ".py"))
        cases = rows(ROOT / "rust" / (name.replace("_", "-") + "-unit") / "cases.jsonl")
        assert all(getattr(facade, case["fn"])(*case["args"]) == case["ok"] for case in cases)
        return dict(native=len(cases))

    helper.native_replay = native_replay
    return helper


BASE.legacy = legacy


def retained():
    """Freshly compare all 53 retained native/Rust corpora after the workspace build."""
    assert read(AUDIT / "workspace.json")["debug"]["passed"]
    helper = legacy()

    def replay(unit):
        """Replay one native corpus in isolation and return exact native/Rust case counts."""
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log="native-" + name))
        count = helper.rust_replay(unit)
        assert native["native"] == count
        print(f"Retained {name}: native/Rust {count}/{count}", flush=True)
        return name, native | dict(rust=count)

    with ThreadPoolExecutor(max_workers=3) as pool:
        result = dict(pool.map(replay, [unit for unit in BASE.units() if unit != UNIT]))
    assert len(result) == 53 and sum(row["rust"] for row in result.values()) == RETAINED
    write(AUDIT / "retained.json", dict(adapters=53, native_cases=RETAINED, rust_cases=RETAINED, replays=result))


def native_check(cases):
    """Recheck complete frozen observations and source-derived transitions with ten native repeats."""
    facade = load("block_native", ROOT / "rust/reference/basic_block.py")
    model = load("block_model", PLAN / "corpus.py")
    frozen = {case["args"][0]: case["ok"] for case in rows(PLAN / "observations.jsonl")}
    scenarios = checks = row_count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual = frozen[text]
        parsed = json.loads(actual)
        checks += model.validate(request, parsed)
        row_count += len(parsed)
        assert all(facade.scenario(text) == actual for _ in range(10)), request
        scenarios += 1
    assert all(facade.scenario(*case["args"]) == case["ok"] for case in cases)
    assert (scenarios, row_count, checks) == (1146, 17766, 59022)
    return dict(scenarios=scenarios, deterministic_comparisons=11460, complete_defined_rows_per_pass=row_count,
                source_derived_checks_per_pass=checks, all_native_cases=len(cases), excluded_native_fields=["Uninitialized copied Instruction Thumb"])


def transport_inputs():
    """Return 24 additional parsing traps without changing any recorded case."""
    base = '{"arch":"thumb","address":0,"size":0,"construction":0,"operation":0}'
    result = [base.replace('"size":0', '"size":' + token) for token in
              ("-0.0", "0e0", "false", "1e9999", "NaN", "Infinity", "-Infinity", '"0"', "[]", "{}")]
    result += [base.replace('"size":0', '"size":' + "9" * 5000), "[" * 1200 + "0" + "]" * 1200,
               base + "\0", base.replace("thumb", "th\\u0075mb"), base.replace("thumb", "\\ud800"),
               base.replace('"arch"', '"\\u0061rch"'), base.replace('"size":0', '"size":NaN,"size":-0'),
               base.replace('"size":0', '"size":0,"size":false'),
               base.replace('"operation":0', '"operation":12'), base.replace('"size":0', '"size":6'),
               base.replace('"address":0', '"address":5'), base.replace('"construction":0', '"construction":1'),
               base.replace("thumb", "ｔｈｕｍｂ"), "\ufeff" + base]
    assert len(result) == len(set(result)) == 24
    return result


def shadows(cases):
    """Replay all cases through old, shadow, new and original-override modes with zero mismatches."""
    name, switch = "ferriton_basic_block_shadow", "RUST_ANYTHING_UNIT_FERRITON_BASIC_BLOCK"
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
    """Require exact diff/gate, native repeats, additional traps and every shadow mode."""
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
    if not (UNIT / "shadow/ferriton_basic_block_shadow.py").exists():
        run(TOOL, "shadow", UNIT, log="shadow-generation")
    native = native_check(cases)
    sys.path.insert(0, str(UNIT / "python"))
    port = importlib.import_module("ferriton_basic_block")
    facade = load("block_transport", ROOT / "rust/reference/basic_block.py")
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
    write(AUDIT / "unit.json", dict(cases=CASES, frozen_inputs=1220, gate_checks=12, native=native,
                                   shadows=shadows(cases), additional_native_rust_transport_cases=len(extra)))
    print("New unit 1431/1431, gate 12/12, four clean shadows and 24 additional transport traps", flush=True)


def report():
    """Seal measured results and exact preservation boundaries for this completed unit."""
    BASE.measured_map()
    unit, previous, checks = read(AUDIT / "unit.json"), read(AUDIT / "retained.json"), read(AUDIT / "workspace.json")
    assert unit["cases"] == CASES and unit["gate_checks"] == 12
    assert previous["adapters"] == 53 and previous["native_cases"] == previous["rust_cases"] == RETAINED
    assert all(row["passed"] for row in checks.values()) and checks["test"]["tests_passed"] == TESTS
    changed = ["Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs"]
    patch = []
    for name in changed:
        before = (AUDIT / "before" / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        after = (ROOT / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        patch.extend(difflib.unified_diff(before, after, fromfile="before/" + name, tofile=name))
    (AUDIT / "implementation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    result = dict(passed=True, checkpoint="ADR-103 standalone BasicBlock implementation", unit=unit, retained=previous,
                  workspace=checks, bench=read(AUDIT / "bench.json"), preservation=preserve(),
                  mapped_adapters=ADAPTERS, total_recorded_cases=TOTAL, production_binding_free=True,
                  known_behavior_differences_within_compared_contract=[],
                  approved_behavior_boundaries=["Raw external Vec edits use Rust move/allocation semantics rather than C++ slot assignment/capacity behavior.",
                                                "New Rust instruction copies use false where native copied Thumb is uninitialized.",
                                                "Rust Vec growth retains initialized existing Thumb values; native reallocated copied Thumb is not queried."],
                  safe_rust_boundary="Approved ADR-102: new copies use ADR-029 false; overlapping assignment/erase preserves initialized destination Thumb. Native uninitialized copied Thumb is never queried. Rust Vec growth retains initialized existing values; raw external Vec edits use Rust move/allocation semantics without C++ vector Thumb/capacity parity. Native self-assignment is a no-op represented without simultaneous Rust aliases.",
                  verification_scope="Complete defined snapshots and initialized Thumb, source-derived container transitions with native seed operand/effect regression payloads, 12 binding-free tests and two bridge tests. The gate scans the adapter, which catches native endpoint errors; exact endpoint diagnostics are directly tested and reached by frozen cases. Root Cargo.lock is checked with locked offline workspace commands despite the unit-local lockfile warning. No arbitrary graph lifetime, stream-flush or allocation-exhaustion parity; no block decoding, activation or application-speed claim.",
                  gate_tool=read(TOOL_AUDIT / "tool-build.json"))
    names = changed + ["rust/ast-foundation-core/tests/basic_block.rs", "rust/basic-block-unit/src/port.rs",
                       "rust/basic-block-unit/src/lib.rs", "rust/basic-block-unit/Cargo.toml", "rust/basic-block-unit/verify.py",
                       "rust/reference/basic_block.py", "rust/basic-block-unit/shadow/ferriton_basic_block_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md",
            "rust/basic-block-unit/CHECKPOINT.md", "rust/basic-block-integration/AUDIT.md"]
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in docs}
    artifacts = sorted(path for path in AUDIT.rglob("*") if path.is_file()
                       and not {"before", "logs", "native-build", "__pycache__"}.intersection(path.relative_to(AUDIT).parts)
                       and path.name != "validation.json" and path.suffix != ".log")
    result["artifacts_sha256"] = {path.relative_to(AUDIT).as_posix(): digest(path) for path in artifacts}
    write(AUDIT / "validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "mapped_adapters", "total_recorded_cases")}), flush=True)


def main():
    """Run isolated build and DLL-loaded phases, preserving all historical files."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("workspace", "retained", "unit", "bench", "report"))
    parser.add_argument("--replay")
    parser.add_argument("--reuse-tool-proof", action="store_true", help="Reuse already observed diff/gate only when every source fingerprint matches.")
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
