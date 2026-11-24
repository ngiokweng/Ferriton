"""Reproduce ADR-097 without resealing frozen planning or historical evidence."""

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
AUDIT = ROOT / "rust/lea-register-validity-integration"
PLAN = ROOT / "rust/lea-register-validity-planning"
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
TOOL_AUDIT = ROOT / "rust/context-lea-integration"
TOOL = TOOL_AUDIT / "tool-target/debug/rust-anything.exe"
SIZE_SOURCES = ["../reference/lea_register_validity.py", "../lea-register-validity-planning/native/observe.cpp"]
CASES, RETAINED, TOTAL, ADAPTERS, TESTS = 3064, 88739, 91803, 51, 827


def load(name, path):
    """Load an isolated helper without editing any retained module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BASE = load("segment_implementation_helpers", ROOT / "rust/callback-clear-unit/verify.py")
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
    assert digest(ROOT / "rust/reference/lea_register_validity.py") == recording["reference_sha256"]
    expected = (PLAN / "adapter/lea_register_validity.py").read_bytes().replace(
        b'/ "native-build/Release/', b'/ "lea-register-validity-planning/native-build/Release/')
    assert (ROOT / "rust/reference/lea_register_validity.py").read_bytes() == expected
    for name, wanted in read(AUDIT / "generated.json").items():
        assert digest(ROOT / name) == wanted, f"Generated artifact changed: {name}"
    manifest = read(UNIT / "rust-anything.json")
    assert manifest.pop("size_sources") == SIZE_SOURCES
    assert manifest == read(AUDIT / "recorded-manifest.json")
    before = tomllib.loads((AUDIT / "before/Cargo.toml").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))
    current["workspace"]["members"].remove("rust/lea-register-validity-unit")
    assert current == before
    before = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    current = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [package for package in current["package"] if package not in before["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-lea-register-validity"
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
    assert digest(PLAN / "native-build/Release/lea_register_validity_oracle.dll") == inventory["observer_dll_sha256"]
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(PLAN / "native-build/Release" / name) == inventory[key]
    for stem in ("callback-registration", "callback-removal", "callback-clear", "callback-architecture-clear", "callback-thumb", "lea-segment"):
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
    """Repeat unprojected native rows, independently check numeric fields and preserve recordings."""
    facade = load("segment_reference", ROOT / "rust/reference/lea_register_validity.py")
    model = load("segment_model", PLAN / "corpus.py")
    frozen = {case["args"][0]: case["ok"] for case in rows(PLAN / "observations.jsonl")}
    scenarios = fields = row_count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual = frozen[text]
        parsed = json.loads(actual)
        fields += model.validate(request, parsed)
        row_count += len(parsed)
        assert all(facade.scenario(text) == actual for _ in range(10)), request
        scenarios += 1
    for case in cases:
        assert facade.scenario(*case["args"]) == case["ok"]
    assert (scenarios, row_count, fields) == (2724, 25054, 212482)
    return dict(scenarios=scenarios, deterministic_comparisons=scenarios * 10,
                complete_ordered_rows_per_pass=row_count, independently_checked_fields_per_pass=fields,
                all_native_cases=len(cases), output_projection=False,
                independent_model_boundary="All events and 16/19 state fields; SMT/hash/depth remain exact native regression evidence.")


def shadows(cases):
    """Replay all cases in old/shadow/new/original-override modes with zero mismatches."""
    switch = "RUST_ANYTHING_UNIT_FERRITON_LEA_REGISTER_VALIDITY"
    name = "ferriton_lea_register_validity_shadow"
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
    port = importlib.import_module("ferriton_lea_register_validity")
    facade = load("segment_transport", ROOT / "rust/reference/lea_register_validity.py")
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
    result = dict(cases=CASES, frozen_inputs=2853, gate_checks=12, native=native_result,
                  shadows=shadows(cases), additional_native_rust_transport_cases=len(extra))
    write(AUDIT / "unit.json", result)
    print("New unit 3064/3064, gate 12/12, four clean shadows, native/model boundaries preserved", flush=True)


def report():
    """Seal results, patch and preservation audit with the current implementation docs."""
    BASE.measured_map()
    unit, retained, checks = read(AUDIT / "unit.json"), read(AUDIT / "retained.json"), read(AUDIT / "workspace.json")
    assert unit["cases"] == CASES and unit["gate_checks"] == 12
    assert retained["adapters"] == ADAPTERS - 1 and retained["native_cases"] == retained["rust_cases"] == RETAINED
    assert all(row["passed"] for row in checks.values()) and checks["test"]["tests_passed"] == TESTS
    patch = []
    for name in ("Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs", "rust/ast-foundation-unit/src/port.rs"):
        before = (AUDIT / "before" / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        after = (ROOT / name).read_text(encoding="utf-8-sig").splitlines(keepends=True)
        patch.extend(difflib.unified_diff(before, after, fromfile="before/" + name, tofile=name))
    (AUDIT / "implementation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    result = dict(passed=True, checkpoint="ADR-097 LEA base/index validity implementation",
                  unit=unit, retained=retained, workspace=checks, bench=read(AUDIT / "bench.json"),
                  preservation=preserve(), mapped_adapters=ADAPTERS, total_recorded_cases=TOTAL,
                  production_binding_free=True, known_behavior_differences_within_native_domain=[],
                  fixture_boundary="Actual Rust node values/identities/SMT/hash/depth and physical/symbolic state. Complete frozen native outputs match. Independent numeric model covers all events and 16/19 state fields; SMT/hash/depth are unprojected native regressions. Finite variable anchor and canonical metadata only. Default displacement is one bit; zero-width-displacement/GPR fallback is unmeasured. No broad modes, lifecycle/donor replacement, ARM execution, solver or LLVM claim.",
                  verification_json_transport="Python stdlib JSON through existing verification-only PyO3; production imports no Python, model or native observer.",
                  gate_tool=read(TOOL_AUDIT / "tool-build.json"))
    names = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
             "rust/arm-context-core/tests/lea_register_validity.rs", "rust/ast-foundation-unit/src/port.rs", "rust/lea-register-validity-unit/src/port.rs",
             "rust/lea-register-validity-unit/src/lib.rs", "rust/lea-register-validity-unit/Cargo.toml",
             "rust/lea-register-validity-unit/verify.py", "rust/reference/lea_register_validity.py",
             "rust/lea-register-validity-unit/shadow/ferriton_lea_register_validity_shadow.py"]
    result["sources_and_tests_sha256"] = {name: digest(ROOT / name) for name in names}
    docs = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/lea-register-validity-unit/CHECKPOINT.md",
            "rust/lea-register-validity-integration/AUDIT.md"]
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
