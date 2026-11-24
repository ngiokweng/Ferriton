"""Reproduce ADR-099 without resealing frozen planning or historical evidence."""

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
AUDIT = ROOT / "rust/context-disassembly-integration"
PLAN = ROOT / "rust/context-disassembly-planning"
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
SIZE_SOURCES = ["../reference/context_disassembly.py", "../context-disassembly-planning/native/observe.cpp"]
CASES, RETAINED, TOTAL, ADAPTERS, TESTS = 2805, 91803, 94608, 52, 843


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
    assert digest(ROOT / "rust/reference/context_disassembly.py") == recording["reference_sha256"]
    expected = (PLAN / "adapter/context_disassembly.py").read_bytes().replace(
        b'/ "native-build/Release/', b'/ "context-disassembly-planning/native-build/Release/')
    assert (ROOT / "rust/reference/context_disassembly.py").read_bytes() == expected
    for name, wanted in read(AUDIT / "generated.json").items():
        assert digest(ROOT / name) == wanted, f"Generated artifact changed: {name}"
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    before = tomllib.loads((AUDIT / "before/Cargo.toml").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))
    current["workspace"]["members"].remove("rust/context-disassembly-unit")
    assert current == before
    before = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [package for package in current["package"] if package not in before["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-context-disassembly"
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
    assert digest(PLAN / "native-build/Release/context_disassembly_oracle.dll") == inventory["observer_dll_sha256"]
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(PLAN / "native-build/Release" / name) == inventory[key]
    for stem in ("callback-registration", "callback-removal", "callback-clear", "callback-architecture-clear", "callback-thumb", "lea-segment", "lea-register-validity"):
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
    """Repeat complete frozen rows, verify source-derived invariants and supplemental errors."""
    facade = load("disassembly_reference", ROOT / "rust/reference/context_disassembly.py")
    model = load("disassembly_model", PLAN / "corpus.py")
    frozen = {case["args"][0]: case["ok"] for case in rows(PLAN / "observations.jsonl")}
    scenarios = assertions = row_count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual = frozen[text]
        assertions += model.validate(request, json.loads(actual))
        row_count += len(json.loads(actual))
        assert all(facade.scenario(text) == actual for _ in range(10)), request
        scenarios += 1
    for case in cases:
        assert facade.scenario(*case["args"]) == case["ok"]
    assert (scenarios, row_count, assertions) == (2500, 27426, 306134)
    supplement = read(AUDIT / "supplement.json")
    for name, wanted in supplement["sources_sha256"].items():
        assert digest(AUDIT / name) == wanted, name
    assert digest(PLAN / "native/observe.cpp") == supplement["frozen_observer_sha256"]
    executable = AUDIT / "native-build/Release/decoder_errors.exe"
    assert digest(executable) == supplement["native_executable_sha256"]
    expected = (AUDIT / "supplement-observations.jsonl").read_text(encoding="utf-8")
    assert all(run(executable) == expected for _ in range(10))
    inventory = read(PLAN / "source-inventory.json")
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(executable.parent / name) == inventory[key]
    return dict(scenarios=scenarios, deterministic_comparisons=scenarios * 10,
                complete_ordered_rows_per_pass=row_count, source_derived_checks_per_pass=assertions,
                all_native_cases=len(cases), output_projection=False,
                supplemental_complete_native_rust_snapshots=2, supplemental_native_repeat_comparisons=20,
                independent_model_boundary="Source-derived sequencing/preservation/PC/early-error checks; complete decoded IDs/text/operands, late-error metadata and IT progression remain unprojected native regressions. Supplemental full native snapshots match a separate Rust test.")


def shadows(cases):
    """Replay all cases in old/shadow/new/original-override modes with zero mismatches."""
    switch = "RUST_ANYTHING_UNIT_FERRITON_CONTEXT_DISASSEMBLY"
    name = "ferriton_context_disassembly_shadow"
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
    port = importlib.import_module("ferriton_context_disassembly")
    facade = load("disassembly_transport", ROOT / "rust/reference/context_disassembly.py")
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
    result = dict(cases=CASES, frozen_inputs=2594, gate_checks=12, native=native_result,
                  shadows=shadows(cases), additional_native_rust_transport_cases=len(extra))
    write(AUDIT / "unit.json", result)
    print("New unit 2805/2805, gate 12/12, four clean shadows, native/model boundaries preserved", flush=True)


def report():
    """Seal this approved implementation's measurements, patch and preservation audit."""
    BASE.measured_map()
    unit, retained, checks = read(AUDIT / "unit.json"), read(AUDIT / "retained.json"), read(AUDIT / "workspace.json")
    assert unit["cases"] == CASES and unit["gate_checks"] == 12
    assert retained["adapters"] == ADAPTERS - 1 and retained["native_cases"] == retained["rust_cases"] == RETAINED
    assert all(row["passed"] for row in checks.values()) and checks["test"]["tests_passed"] == TESTS
    changed = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/cpu.rs",
               "rust/architecture-values-unit/src/port.rs", "rust/aarch64-unit/src/port.rs", "rust/arm32-unit/src/port.rs"]
    patch = []
    for name in changed:
        before = (AUDIT / "before" / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        after = (ROOT / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        patch.extend(difflib.unified_diff(before, after, fromfile="before/" + name, tofile=name))
    (AUDIT / "implementation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    result = dict(passed=True, checkpoint="ADR-099 Context single-instruction disassembly implementation",
                  unit=unit, retained=retained, workspace=checks, bench=read(AUDIT / "bench.json"),
                  preservation=preserve(), mapped_adapters=ADAPTERS, total_recorded_cases=TOTAL,
                  production_binding_free=True, known_behavior_differences_within_native_domain=[],
                  safe_rust_boundary="Opcode size over 16 is rejected before slicing or mutating operands; native out-of-bounds reads are excluded, not recorded/waived. No execution, block/memory decoder, active lifecycle or alias-mutation extension is claimed.",
                  fixture_boundary="Actual current CPU, full instruction scalars/buffer and active/inactive payloads, ordered callback visits, anchored effect/expression/root identities. The frozen native matrix and two supplemental error snapshots remain unprojected; independent assertions do not reimplement Capstone. Finite metadata/opcodes/ownership only.",
                  verification_transport="Existing verification-only PyO3 and Python stdlib JSON preserve input parsing; serde struct field order preserves exact native output strings. The Context interface and shared events contain no JSON/Python/native observer. Existing CPU converters retain their legacy JSON outputs alongside typed events.",
                  gate_tool=read(TOOL_AUDIT / "tool-build.json"))
    names = changed + ["rust/arm-context-core/tests/disassembly.rs", "rust/context-disassembly-unit/src/port.rs",
                       "rust/context-disassembly-unit/src/lib.rs", "rust/context-disassembly-unit/Cargo.toml",
                       "rust/context-disassembly-unit/verify.py", "rust/reference/context_disassembly.py",
                       "rust/context-disassembly-unit/shadow/ferriton_context_disassembly_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/context-disassembly-unit/CHECKPOINT.md",
            "rust/context-disassembly-integration/AUDIT.md"]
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
