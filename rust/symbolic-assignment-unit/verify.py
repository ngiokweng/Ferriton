"""Verify symbolic assignment without rewriting historical recordings or receipts."""

import argparse
import hashlib
import importlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tomllib
import types

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/symbolic-assignment-integration"
FIXTURES = ROOT / "rust/symbolic-assignment-fixtures"


def read(path):
    """Read a JSON artifact, tolerating the PowerShell UTF-8/UTF-16 encodings."""
    raw = path.read_bytes()
    return json.loads(raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig"))


def write(path, value):
    """Write only this capability's evidence with deterministic UTF-8 encoding."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Fingerprint exact artifact bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load():
    """Reuse established runners with an isolated capability preservation boundary."""
    spec = importlib.util.spec_from_file_location("assignment_previous", ROOT / "rust/context-taint-unit/verify.py")
    previous = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(previous)
    m, _ = previous.load()
    m.UNIT, m.AUDIT, m.FIXTURES = UNIT, AUDIT, FIXTURES
    m.__file__, m.preserve = __file__, preserve
    original = m.legacy
    def legacy():
        """Replay each new native export from its independently sealed source."""
        helper = original()
        native = helper.native_replay
        def native_replay(name):
            """Resolve this multi-observer capability without changing historical adapters."""
            if name != "symbolic_assignment": return native(name)
            sys.path.insert(0, str(ROOT / "rust/reference"))
            functions = {row["name"]:getattr(importlib.import_module(Path(row["file"]).stem), row["name"]) for row in read(UNIT / "rust-anything.json")["exports"]}
            cases = m.rows(UNIT / "cases.jsonl")
            for case in cases: assert functions[case["fn"]](*case["args"]) == case["ok"], case["args"]
            return dict(native=len(cases), binary_pin_rebindings=0)
        helper.native_replay = native_replay
        return helper
    m.legacy = legacy
    return m, previous


def preserve():
    """Check entry bytes, native pins, independent seals and the exact original case prefix."""
    baseline = read(AUDIT / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    for name, wanted in read(ROOT / "rust/context-taint-integration/validation.json")["source_sha256"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    images = {"rust/symbolic-assignment-unit/cases.jsonl":"initial-cases.jsonl", "rust/symbolic-assignment-unit/recorded-from.json":"initial-recorded-from.json"}
    for name, wanted in read(FIXTURES / "recording-seal.json")["sha256"].items():
        assert digest(FIXTURES / images[name] if name in images else ROOT / name) == wanted, name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((FIXTURES / "initial-cases.jsonl").read_bytes())
    for seal in ("complete-seal.json", "observer-seal.json", "lifetime-seal.json"):
        for name, wanted in read(FIXTURES / seal)["sha256"].items():
            original = ROOT / name
            if seal == "observer-seal.json" and name in ("rust/symbolic-assignment-unit/cases.jsonl", "rust/symbolic-assignment-unit/recorded-from.json", "rust/symbolic-assignment-unit/rust-anything.json"):
                original = FIXTURES / ("pre-lifetime-" + Path(name).name)
            assert digest(original) == wanted, name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((FIXTURES / "pre-lifetime-cases.jsonl").read_bytes())
    for name, wanted in read(ROOT / "rust/source-lock.json").items():
        assert digest(ROOT / "rust/oracle-native/triton-pinned" / name) == wanted, name
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [p for p in new["package"] if p not in old["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-symbolic-assignment", added
    new["package"].remove(added[0])
    assert new == old
    write(AUDIT / "preservation.json", dict(passed=True, historical_artifacts=len(baseline["files"]), before_images=len(baseline["approved"]), native_pins_unchanged=True, recordings_bindings_receipts_unchanged=True, only_new_verification_package_in_lockfile=True))


def inherited(previous, name, **overrides):
    """Reuse a retained runner with copied globals, leaving historical modules untouched."""
    original = getattr(previous, name)
    namespace = dict(original.__globals__)
    namespace.update(ROOT=ROOT, UNIT=UNIT, AUDIT=AUDIT, FIXTURES=FIXTURES, __file__=__file__, read=read, write=write, digest=digest, preserve=preserve)
    namespace.update(overrides)
    return types.FunctionType(original.__code__, namespace, original.__name__, original.__defaults__, original.__closure__)


def unit_check(m):
    """Build, diff and gate, then compare all four shadow modes against every expected byte."""
    m.run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        result = json.loads(m.run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), result)
        assert result["passed"] and (command != "diff" or not result["failed"]), result
    path = UNIT / "shadow" / digest(UNIT / "rust-anything.json")[:16] / "ferriton_symbolic_assignment_shadow.py"
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.exists(): m.run("rust-anything", "shadow", UNIT, "--out", path, log="shadow-generate")
    sys.path[:0] = [str(path.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    cases, results = m.rows(UNIT / "cases.jsonl"), {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_ASSIGNMENT"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_symbolic_assignment_shadow", None)
        module = importlib.import_module("ferriton_symbolic_assignment_shadow")
        for case in cases: assert getattr(module, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert module.stats["mismatches"] == 0
        results[mode] = dict(cases=len(cases), **module.stats)
    write(AUDIT / "shadows.json", results)
    print(f"Symbolic assignment: {len(cases)} exact; gate and four shadows passed", flush=True)


def models(m):
    """Check native workload arithmetic and byte membership with independent integer models."""
    combinations, errors, checks, lifetime_checks = set(), set(), 0, 0
    for case in m.rows(UNIT / "cases.jsonl"):
        result = json.loads(case["ok"])
        if case["fn"] == "lifetime" and isinstance(result, list):
            arg = json.loads(case["args"][0])
            retained = bool(arg["memory"] and not arg["fold"])
            assert result == [[["42", True], retained], retained, "42", "99"]
            lifetime_checks += 1
        if not isinstance(result, dict) or case["fn"] != "complete": continue
        arg = json.loads(case["args"][0])
        if arg["arch"] == 3: continue
        combinations.add(tuple(arg[k] for k in ("arch", "mode", "seed", "action", "hook", "entry")))
        for name, row in result["outputs"]:
            if isinstance(row, dict) and "error" in row: errors.add(row["error"])
            if not isinstance(row, list) or len(row) != 9: continue
            assert row[6][2] is False
            checks += 1
            if name == "executed" and arg["action"] == 0 and arg["hook"] in (0, 1):
                width = 64 if arg["arch"] == 0 else 32
                mask = (1 << width) - 1
                value = (0, 37, mask)[arg["seed"]]
                injected = (value + 5) & mask
                assert list(map(int, row[:4])) == [injected, (2 * injected) & mask, injected, (2 * injected) & mask], (arg, row[:4], injected)
                checks += 4
    assert len(combinations) == 3456
    assert lifetime_checks == 8
    assert "assignment write blocked" in errors
    assert "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You must return a AstNode object." in errors
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "symbolic_assignment", "--locked", "--offline", log="public-example")
    assert "84" in output
    write(AUDIT / "coverage.json", dict(passed=True, native_combinations=len(combinations), independent_checks=checks, lifetime_checks=lifetime_checks, errors=sorted(errors), public_example=True))


def affected_gates(m):
    """Gate changed shared-registry/Context behavior and its retained ARM consumers."""
    names = ("ast-foundation", "symbolic-register", "symbolic-memory", "symbolic-array-memory", "symbolic-memory-area", "symbolic-allocation", "register-allocation", "memory-allocation", "symbolic-simplification", "context-callback", "register-symbolization", "memory-symbolization", "instruction-memory-write", "concolic", "context-taint", "block-simplification", "aarch64-dataflow", "arm32-execution")
    results = {}
    for name in names:
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / (name + "-unit")
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)
        for source in (original / "src").glob("*.rs"):
            for relative in re.findall(r'include_(?:str|bytes)!\(\s*"([^"\n]+)"\s*\)', source.read_text(encoding="utf-8")):
                fixture_target = (target / "src" / relative).resolve()
                assert fixture_target.is_relative_to(AUDIT)
                fixture_target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile((source.parent / relative).resolve(), fixture_target)
        for path in (original / "python").rglob("*.py"):
            destination = target / "python" / path.relative_to(original / "python")
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, destination)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8-sig")
        cargo = re.sub(r'path = "([^"]+)"', lambda match: 'path = "' + (original / match.group(1)).resolve().as_posix() + '"', cargo)
        cargo += '\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "' + (ROOT / "rust/vendor/capstone").as_posix() + '" }\n'
        (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
        shutil.copyfile(ROOT / "Cargo.lock", target / "Cargo.lock")
        manifest = read(target / "rust-anything.json")
        if "size_sources" in manifest: manifest["size_sources"] = [str((original / path).resolve()) for path in manifest["size_sources"]]
        write(target / "rust-anything.json", manifest)
        fixture = ROOT / "rust" / (name + "-fixtures/programs.json")
        if fixture.exists():
            destination = AUDIT / "gated" / (name + "-fixtures/programs.json")
            destination.parent.mkdir(exist_ok=True)
            shutil.copyfile(fixture, destination)
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/symbolic-assignment-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try: result = json.loads(m.run("rust-anything", "gate", target, "--json", log="gate-retained-" + name))
        finally: os.environ.pop("CARGO_TARGET_DIR", None)
        assert result["passed"], result
        results[name] = result
        print("Affected gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)


def measured_map(m):
    """Measure a fresh source staging tree without orphan observers or production hardlinks."""
    spec = importlib.util.spec_from_file_location("assignment_map", ROOT / "rust/memory-concretization-planning/verify.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    staging = AUDIT / "native-build" / ("map-" + digest(UNIT / "rust-anything.json")[:16])
    helper.HERE, helper.ROOT = staging, ROOT
    helper.units, helper.run = m.units, m.run
    helper.ADAPTERS = len(m.units())
    helper.CASES = sum(len(m.rows(p / "cases.jsonl")) for p in m.units())
    helper.freeze = lambda name, value: write(AUDIT / name, value)
    def stage(source, destination):
        """Hardlink immutable corpora only; copied Rust sources cannot alter production."""
        source, destination = Path(source), Path(destination)
        if source.name in ("cases.jsonl", "recorded-from.json", "diff-history.jsonl"):
            if not destination.exists(): os.link(source, destination)
            return destination
        return shutil.copyfile(source, destination)
    helper.shutil = types.SimpleNamespace(copyfile=stage)
    helper.measured_map()
    shutil.copyfile(staging / "PORT_MAP.md", AUDIT / "PORT_MAP.md")


def report(m):
    """Bind milestone evidence to unchanged final source, recording and binary bytes."""
    preserve()
    diff, gate, workspace, retained, final, shadows, affected, coverage, measured, bench = [read(AUDIT / (name + ".json")) for name in ("diff", "gate", "workspace", "retained", "final-rust-replay", "shadows", "affected-gates", "coverage", "measured-port-map", "bench")]
    count = len(m.rows(UNIT / "cases.jsonl"))
    assert diff["total"] == diff["passed"] == count and not diff["failed"] and gate["passed"]
    assert all(v["passed"] for v in workspace.values())
    assert final["passed"] and final["cases"] == retained["cases"] + count
    for field in ("source_sha256", "artifact_sha256", "recording_sha256"):
        for name, wanted in final[field].items(): assert digest(ROOT / name) == wanted, name
    assert all(v["mismatches"] == 0 and v["cases"] == count for v in shadows.values())
    assert all(v["passed"] for v in affected.values()) and coverage["passed"]
    assert len(measured["ports"]) == len(m.units()) and not any(p.get("changed_upstream") for p in measured["ports"])
    assert sum(row["cases"] for row in bench) == count
    dependencies = m.run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="production-dependencies")
    assert not any(name in dependencies.lower() for name in ("pyo3", "ferriton-symbolic-assignment", "triton-sys"))
    native = ROOT / "rust/oracle-native/triton-pinned"
    assert m.run("git", "-C", native, "rev-parse", "HEAD", log="native-revision").strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not m.run("git", "-C", native, "status", "--porcelain", log="native-clean").strip()
    paths = [ROOT / "Cargo.toml", ROOT / "Cargo.lock", ROOT / "rust/arm-context-core/tests/symbolic_assignment.rs", ROOT / "rust/arm-context-core/examples/symbolic_assignment.rs", ROOT / "rust/research/symbolic-assignment-contracts.md", ROOT / "rust/ast-foundation-unit/src/port.rs", UNIT / "verify.py"]
    paths += list((ROOT / "rust/arm-context-core/src").glob("*.rs")) + list((UNIT / "src").glob("*.rs"))
    write(AUDIT / "validation.json", dict(passed=True, capability="Context manual symbolic state assignment and ARM consumers", cases=count, gate=gate, workspace=workspace, retained=retained, final_replay=final, shadows=shadows, affected_gates=affected, coverage=coverage, bench=bench, production_dependency_closure_has_no_python_or_original=True, map_adapters=len(measured["ports"]), source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in paths}, native_recording=read(FIXTURES / "observer-seal.json"), lifetime_recording=read(FIXTURES / "lifetime-seal.json")))
    print(f"Validated {count} new cases and {final['cases']} final replay cases", flush=True)


def main():
    """Run verification in isolated phases so loaded native DLLs never block rebuilds."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("build-diff", "workspace", "replays", "unit", "bench", "map", "affected-gates", "models", "report"))
    parser.add_argument("--replay-unit")
    arg = parser.parse_args()
    m, previous = load()
    if arg.replay_unit:
        unit = ROOT / "rust" / arg.replay_unit
        assert unit in m.units()
        native = m.legacy().native_replay(unit.name.removesuffix("-unit").replace("-", "_"))
        print(json.dumps(dict(**native, rust=m.legacy().rust_replay(unit))))
        return
    preserve()
    if arg.phase == "build-diff":
        m.run("rust-anything", "build", UNIT, log="build")
        result = json.loads(m.run("rust-anything", "diff", UNIT, "--json", log="diff"))
        write(AUDIT / "diff.json", result)
        print(json.dumps(result)[:7000])
    elif arg.phase == "unit": unit_check(m)
    elif arg.phase == "affected-gates": affected_gates(m)
    elif arg.phase == "replays": inherited(previous, "replays", replay_pin=inherited(previous, "replay_pin"))(m)
    elif arg.phase == "models": models(m)
    elif arg.phase == "report": report(m)
    elif arg.phase == "bench": write(AUDIT / "bench.json", json.loads(m.run("rust-anything", "bench", UNIT, "--json", log="bench")))
    elif arg.phase == "map": measured_map(m)
    elif arg.phase == "workspace": m.workspace()
    else:
        for phase in ("workspace", "unit", "models", "affected-gates", "bench", "map", "replays", "report"):
            print(m.run(sys.executable, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)


if __name__ == "__main__":
    main()
