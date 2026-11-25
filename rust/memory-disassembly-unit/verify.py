"""Reproduce ADR-101 without resealing frozen planning or historical evidence."""

import argparse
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
AUDIT = ROOT / "rust/memory-disassembly-integration"
PLAN = ROOT / "rust/memory-disassembly-planning"
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
SIZE_SOURCES = ["../reference/memory_disassembly.py", "../memory-disassembly-planning/native/observe.cpp", "../context-disassembly-planning/native/observe.cpp"]
CASES, RETAINED, TOTAL, ADAPTERS, TESTS = 3773, 94608, 98381, 53, 862


def load(name, path):
    """Load an isolated helper without editing any retained module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BASE = load("disassembly_implementation_helpers", ROOT / "rust/callback-clear-unit/verify.py")
BASE.UNIT, BASE.ROOT, BASE.AUDIT, BASE.PLAN = UNIT, ROOT, AUDIT, PLAN
BASE.CASES, BASE.RETAINED, BASE.TOTAL, BASE.ADAPTERS, BASE.TESTS = CASES, RETAINED, TOTAL, ADAPTERS, TESTS
BASE.SIZE_SOURCES, BASE.__file__ = SIZE_SOURCES, __file__
digest, read, rows, write, run = BASE.digest, BASE.read, BASE.rows, BASE.write, BASE.run


def preserve():
    """Audit before-images, immutable cases/bindings, source pins and dependency boundaries."""
    assert sys.version.split()[0] == "3.14.6", "Use isolated Python 3.14.6 as in CHECKPOINT.md."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    recording = read(AUDIT / "recording.json")
    for name, wanted in recording["sha256"].items():
        path = AUDIT / "recorded-manifest.json" if name.endswith("rust-anything.json") else ROOT / name
        assert digest(path) == wanted, f"Recorded/generated artifact changed: {name}"
    assert digest(ROOT / "rust/reference/memory_disassembly.py") == recording["reference_sha256"]
    expected = (PLAN / "adapter/memory_disassembly.py").read_bytes().replace(
        b'/ "native-build/Release/', b'/ "memory-disassembly-planning/native-build/Release/')
    assert (ROOT / "rust/reference/memory_disassembly.py").read_bytes() == expected
    for name, wanted in read(AUDIT / "generated.json").items():
        assert digest(ROOT / name) == wanted, f"Generated artifact changed: {name}"
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    before = tomllib.loads((AUDIT / "before/Cargo.toml").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))
    current["workspace"]["members"].remove("rust/memory-disassembly-unit")
    assert current == before
    before = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [package for package in current["package"] if package not in before["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-memory-disassembly"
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
    assert digest(PLAN / "native-build/Release/memory_disassembly_oracle.dll") == inventory["observer_dll_sha256"]
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(PLAN / "native-build/Release" / name) == inventory[key]
    for stem in ("callback-registration", "callback-removal", "callback-clear", "callback-architecture-clear", "callback-thumb", "lea-segment", "lea-register-validity", "context-disassembly"):
        prior = ROOT / "rust" / (stem + "-planning")
        assert digest(prior / "native-build/Release" / (stem.replace("-", "_") + "_oracle.dll")) == read(prior / "source-inventory.json")["observer_dll_sha256"]
    assert digest(TOOL) == read(TOOL_AUDIT / "tool-build.json")["executable_sha256"]
    return dict(prior_files_preserved_in_place=len(baseline["files"]) - len(approved),
                approved_before_images=len(approved), source_lock_entries=len(lock),
                researched_native_sources=len(inventory["sources"]),
                frozen_plan_recordings_and_generated_bindings_preserved=True,
                only_new_verification_package_in_lockfile=True, production_dependencies_unchanged=True)


BASE.preserve = preserve


def native_check(cases):
    """Repeat frozen defined fields and independent invariants without reading native Thumb."""
    facade = load("memory_reference", ROOT / "rust/reference/memory_disassembly.py")
    model = load("memory_model", PLAN / "corpus.py")
    frozen = {case["args"][0]: case["ok"] for case in rows(PLAN / "observations.jsonl")}
    scenarios = assertions = row_count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual = frozen[text]
        parsed = json.loads(actual)
        assertions += model.validate(request, parsed)
        row_count += len(parsed)
        assert all(facade.scenario(text) == actual for _ in range(10)), request
        scenarios += 1
    for case in cases:
        assert facade.scenario(*case["args"]) == case["ok"]
    assert (scenarios, row_count, assertions) == (3468, 84841, 684115)
    return dict(scenarios=scenarios, deterministic_comparisons=scenarios * 10,
                complete_defined_ordered_rows_per_pass=row_count, source_derived_checks_per_pass=assertions,
                all_native_cases=len(cases), defined_fields_unprojected=True,
                excluded_native_fields=["Uninitialized copied Instruction Thumb"],
                independent_model_boundary="Guards, fetch sequencing, captured bytes/addresses, sparse state and callback/CPU invariants. Some cursor checks use native decoded sizes. Full text/IDs/operands, late errors and hidden IT progression remain unprojected defined native regressions. Rust cloned Thumb=false and capacity rejection are separate direct tests.")


def shadows(cases):
    """Replay all cases in old/shadow/new/original-override modes with zero mismatches."""
    switch = "RUST_ANYTHING_UNIT_FERRITON_MEMORY_DISASSEMBLY"
    name = "ferriton_memory_disassembly_shadow"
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
            result[mode] = dict(cases=len(cases), **shadow.stats)
    finally:
        for key, value in saved.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
    return result


def unit_check():
    """Require exact diff, source-aware gate, frozen native proof and all four shadows."""
    cases = rows(UNIT / "cases.jsonl")
    assert len(cases) == CASES
    for case in rows(PLAN / "observations.jsonl"):
        assert case in cases
    run(TOOL, "build", UNIT, log="unit-build")
    diff = json.loads(run(TOOL, "diff", UNIT, "--json", log="unit-diff"))
    assert diff["total"] == diff["passed"] == CASES and not diff["failed"]
    write(AUDIT / "diff.json", diff)
    gate = json.loads(run(TOOL, "gate", UNIT, "--json", log="unit-gate"))
    assert gate["passed"] and len(gate["checks"]) == 12 and all(check["passed"] for check in gate["checks"])
    write(AUDIT / "gate.json", gate)
    native_result = native_check(cases)
    sys.path.insert(0, str(UNIT / "python"))
    port = importlib.import_module("ferriton_memory_disassembly")
    facade = load("disassembly_transport", ROOT / "rust/reference/memory_disassembly.py")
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
        assert path.read_bytes() == content.encode("utf-8")
    else:
        path.write_text(content, encoding="utf-8", newline="\n")
    result = dict(cases=CASES, frozen_inputs=3562, gate_checks=12, native=native_result,
                  shadows=shadows(cases), additional_native_rust_transport_cases=len(extra))
    write(AUDIT / "unit.json", result)
    print("New unit 3773/3773, gate 12/12, four clean shadows, native/model boundaries preserved", flush=True)


def report():
    """Seal this approved implementation's measurements, patch and preservation audit."""
    BASE.measured_map()
    unit, retained, checks = read(AUDIT / "unit.json"), read(AUDIT / "retained.json"), read(AUDIT / "workspace.json")
    assert unit["cases"] == CASES and unit["gate_checks"] == 12
    assert retained["adapters"] == ADAPTERS - 1 and retained["native_cases"] == retained["rust_cases"] == RETAINED
    assert all(row["passed"] for row in checks.values()) and checks["test"]["tests_passed"] == TESTS
    changed = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs", "rust/arm32-unit/src/port.rs"]
    patch = []
    for name in changed:
        before = (AUDIT / "before" / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        after = (ROOT / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        patch.extend(difflib.unified_diff(before, after, fromfile="before/" + name, tofile=name))
    (AUDIT / "implementation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    result = dict(passed=True, checkpoint="ADR-101 Context count-bounded memory disassembly implementation",
                  unit=unit, retained=retained, workspace=checks, bench=read(AUDIT / "bench.json"),
                  preservation=preserve(), mapped_adapters=ADAPTERS, total_recorded_cases=TOTAL,
                  production_binding_free=True, known_behavior_differences_within_native_domain=[],
                  safe_rust_boundary="Native copied Instruction Thumb is uninitialized and never queried; Rust follows existing ADR-029 clone(false). try_reserve_exact returns the approved Rust capacity diagnostic after architecture validation. No native allocator-message parity or exhaustion probe is claimed.",
                  fixture_boundary="Actual current CPU, every defined instruction scalar/buffer and active/inactive payload, sparse memory and ordered callback visits. Only uninitialized native copied Thumb is unqueried. Complete defined native rows remain unprojected; independent checks do not implement Capstone and use some decoded sizes. Counts 0/1/2/5, finite opcodes, no custom callback LEA/size edits or lifecycle replacement.",
                  verification_transport="Verification-only PyO3/Python stdlib JSON preserve exact parsing; serde struct order preserves defined native output strings. Production memory decoding has no Python, JSON or observer dependency. A minimal scoped clear_memory delegate supports native callback-clear scenarios. The AL inversion correction is source-derived and separately audited.",
                  gate_tool=read(TOOL_AUDIT / "tool-build.json"))
    names = changed + ["rust/arm-context-core/tests/memory_disassembly.rs", "rust/memory-disassembly-unit/src/port.rs",
                       "rust/memory-disassembly-unit/src/lib.rs", "rust/memory-disassembly-unit/Cargo.toml",
                       "rust/memory-disassembly-unit/verify.py", "rust/reference/memory_disassembly.py",
                       "rust/memory-disassembly-unit/shadow/ferriton_memory_disassembly_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/memory-disassembly-unit/CHECKPOINT.md",
            "rust/memory-disassembly-integration/AUDIT.md"]
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in docs}
    artifacts = sorted(path for path in AUDIT.rglob("*") if path.is_file()
                       and not {"before", "logs", "native-build", "__pycache__"}.intersection(path.relative_to(AUDIT).parts)
                       and path.name != "validation.json" and path.suffix != ".log")
    result["artifacts_sha256"] = {path.relative_to(AUDIT).as_posix(): digest(path) for path in artifacts}
    write(AUDIT / "validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "mapped_adapters", "total_recorded_cases")}), flush=True)


def main():
    """Run builds and DLL-loaded verification in separate processes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("workspace", "retained", "unit", "bench", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(BASE.legacy().native_replay(args.replay)))
    elif args.part:
        {"workspace": BASE.workspace, "retained": BASE.retained, "unit": unit_check,
         "bench": BASE.benchmark, "report": report}[args.part]()
    else:
        for part in ("workspace", "retained", "unit", "bench", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
