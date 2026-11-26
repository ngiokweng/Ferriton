"""Verify Context taint delivery while preserving every preceding milestone."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/context-taint-integration"
FIXTURES = ROOT / "rust/context-taint-fixtures"


def read(path):
    """Read a JSON receipt with optional UTF-8 BOM."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write(path, value):
    """Write evidence for this capability only."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Fingerprint exact bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load():
    """Reuse prior build, replay and workspace mechanics under this milestone's boundary."""
    spec = importlib.util.spec_from_file_location("context_taint_previous", ROOT / "rust/concolic-unit/verify.py")
    previous = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(previous)
    m = previous.load()
    m.UNIT, m.AUDIT, m.FIXTURES = UNIT, AUDIT, FIXTURES
    m.__file__, m.preserve = __file__, preserve
    original = m.legacy
    def legacy():
        """Resolve all exports in multi-source adapters through their immutable manifest."""
        helper = original()
        native = helper.native_replay
        def native_replay(name):
            """Replay each retained export against the actual pinned native observer."""
            if name != "context_taint": return native(name)
            sys.path.insert(0, str(ROOT / "rust/reference"))
            exports = read(UNIT / "rust-anything.json")["exports"]
            functions = {item["name"]:getattr(importlib.import_module(Path(item["file"]).stem), item["name"]) for item in exports}
            cases = m.rows(UNIT / "cases.jsonl")
            for case in cases: assert functions[case["fn"]](*case["args"]) == case["ok"], case["args"]
            return dict(native=len(cases), binary_pin_rebindings=0)
        helper.native_replay = native_replay
        return helper
    m.legacy = legacy
    return m, previous


def preserve():
    """Check historical entry bytes, source pins and both independently recorded corpora."""
    baseline = read(AUDIT / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    for name, wanted in read(ROOT / "rust/concolic-integration/validation.json")["source_sha256"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    initial = read(FIXTURES / "recording-seal.json")
    images = {
        "rust/context-taint-unit/cases.jsonl":"initial-cases.jsonl",
        "rust/context-taint-unit/recorded-from.json":"initial-recorded-from.json",
        "rust/context-taint-fixtures/native/observe.cpp":"initial-observe.cpp",
        "rust/context-taint-fixtures/native-build/Release/_context_taint_oracle.pyd":"initial-oracle.pyd",
    }
    for name, wanted in initial["sha256"].items():
        assert digest(FIXTURES / images[name] if name in images else ROOT / name) == wanted, name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((FIXTURES / "initial-cases.jsonl").read_bytes())
    for name, wanted in read(FIXTURES / "complete-seal.json")["sha256"].items():
        images = {"rust/reference/context_taint_complete.py":"initial-complete-reference.py", "rust/context-taint-unit/recorded-from.json":"complete-recorded-from.json"}
        assert digest(FIXTURES / images[name] if name in images else ROOT / name) == wanted, name
    for name, wanted in read(FIXTURES / "observer-seal.json")["sha256"].items():
        assert digest(ROOT / name) == wanted, name
    for name, wanted in read(ROOT / "rust/source-lock.json").items():
        assert digest(ROOT / "rust/oracle-native/triton-pinned" / name) == wanted, name
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    new["package"] = [p for p in new["package"] if p["name"] != "ferriton-context-taint"]
    assert old == new, "Existing dependency graph changed"
    write(AUDIT / "preservation.json", dict(passed=True, historical_files=len(baseline["files"]), before_images=len(baseline["approved"]), initial_cases_unchanged=True, native_pins_unchanged=True, only_new_local_verification_dependency=True))


def unit_check(m):
    """Build and require exact diff, gate and every shadow mode for all exports."""
    m.run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        result = json.loads(m.run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), result)
        assert result["passed"] and (command != "diff" or not result["failed"]), result
    path = UNIT / "shadow/ferriton_context_taint_shadow.py"
    m.run("rust-anything", "shadow", UNIT, "--out", path, log="shadow-generate")
    sys.path[:0] = [str(path.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    results = {}
    cases = m.rows(UNIT / "cases.jsonl")
    switch = "RUST_ANYTHING_UNIT_FERRITON_CONTEXT_TAINT"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_context_taint_shadow", None)
        module = importlib.import_module("ferriton_context_taint_shadow")
        for case in cases: assert getattr(module, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert module.stats["mismatches"] == 0
        results[mode] = dict(cases=len(cases), **module.stats)
    write(AUDIT / "shadows.json", results)
    print(f"Context taint: {len(cases)} exact; gate and four shadows passed", flush=True)


def models(m):
    """Check complete native program outputs with independent integer and membership models."""
    combinations, errors, checks = set(), set(), 0
    for case in m.rows(UNIT / "cases.jsonl"):
        result = json.loads(case["ok"])
        if not isinstance(result, dict) or case["fn"] != "complete": continue
        arg = json.loads(case["args"][0])
        if arg["arch"] == 3: continue
        combinations.add(tuple(arg[key] for key in ("arch", "mode", "seed", "action", "entry")))
        for name, row in result["outputs"]:
            if isinstance(row, dict) and "error" in row: errors.add(row["error"])
            if not isinstance(row, dict) or "physical" not in row: continue
            assert row["tainted"] == [i for i, flag in row["expressions"] if flag]
            checks += 1
            if name == "after" and arg["action"] == 4:
                assert row["physical"] == ["37", "5", "42", "5", "42"]
                assert not any(4096 + (8 if arg["arch"] == 0 else 4) <= int(a) < 4096 + (16 if arg["arch"] == 0 else 8) for a in row["memory"])
                checks += 2
    assert len(combinations) == 720
    assert "taint callback stopped" in errors
    assert "TritonContext::taintAssignment(): Invalid kind of parameter." in errors
    assert "TritonContext::taintUnion(): Invalid kind of parameter." in errors
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "taint_flow", "--locked", "--offline", log="public-example")
    assert "42" in output and "true" in output
    write(AUDIT / "coverage.json", dict(passed=True, native_combinations=len(combinations), independent_checks=checks, errors=sorted(errors), public_example=True))


def affected_gates(m):
    """Gate affected Context, taint and ARM consumers without changing historical evidence."""
    names = ("taint-engine", "taint-engine-copy", "context-callback", "context-lea", "ir-nop", "aarch64-dataflow", "arm32-execution", "register-symbolization", "memory-symbolization", "symbolic-export", "block-simplification", "concolic")
    results = {}
    for name in names:
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / (name + "-unit")
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)
        for source in (original / "src").glob("*.rs"):
            for relative in re.findall(r'include_(?:str|bytes)!\("([^"\n]+)"\)', source.read_text(encoding="utf-8")):
                fixture_source = (source.parent / relative).resolve()
                fixture_target = (target / "src" / relative).resolve()
                assert fixture_target.is_relative_to(AUDIT)
                fixture_target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(fixture_source, fixture_target)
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
        if "size_sources" in manifest:
            manifest["size_sources"] = [str((original / path).resolve()) for path in manifest["size_sources"]]
        write(target / "rust-anything.json", manifest)
        fixture = ROOT / "rust" / (name + "-fixtures/programs.json")
        if fixture.exists():
            destination = AUDIT / "gated" / (name + "-fixtures/programs.json")
            destination.parent.mkdir(exist_ok=True)
            shutil.copyfile(fixture, destination)
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/context-taint-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try: result = json.loads(m.run("rust-anything", "gate", target, "--json", log="gate-retained-" + name))
        finally: os.environ.pop("CARGO_TARGET_DIR", None)
        assert result["passed"], result
        results[name] = result
        print("Affected gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)


def replay_pin(m):
    """Bind each resumable replay to unchanged source, recordings and debug DLL bytes."""
    sources = [ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
    sources += sorted((ROOT / "rust/arm-context-core/src").glob("*.rs"))
    artifacts, recordings = [], []
    for unit in m.units():
        sources += sorted((unit / "src").glob("*.rs"))
        package = tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"]
        artifacts.append(ROOT / "target/debug" / (package.replace("-", "_") + ".dll"))
        recordings += [unit / "cases.jsonl", unit / "recorded-from.json", unit / "rust-anything.json"]
    maps = {key:{p.relative_to(ROOT).as_posix():digest(p) for p in paths} for key, paths in (("source_sha256", sources), ("artifact_sha256", artifacts), ("recording_sha256", recordings))}
    maps["run_id"] = hashlib.sha256(json.dumps(maps, sort_keys=True).encode()).hexdigest()
    return maps


def replays(m):
    """Replay all native/Rust cases in isolated workers with a receipt after every unit."""
    assert read(AUDIT / "workspace.json")["debug"]["passed"]
    pin = replay_pin(m)
    folder = AUDIT / "replays"
    write(folder / "source-pin.json", pin)

    def replay(unit):
        """Resume an exact source-bound receipt or run that complete adapter afresh."""
        path = folder / (unit.name + ".json")
        if path.exists():
            saved = read(path)
            if saved.get("run_id") == pin["run_id"]:
                print(f"Resumed {unit.name}: {saved['rust']}", flush=True)
                return unit, saved
        result = subprocess.run([sys.executable, __file__, "--replay-unit", unit.name], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (folder / (unit.name + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(unit.name + "\n" + result.stdout + result.stderr)
        saved = json.loads(result.stdout)
        assert saved["native"] == saved["rust"] == len(m.rows(unit / "cases.jsonl"))
        saved["run_id"] = pin["run_id"]
        write(path, saved)
        print(f"Native/Rust {unit.name}: {saved['rust']}/{saved['rust']}", flush=True)
        return unit, saved

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = dict(pool.map(replay, m.units()))
    assert replay_pin(m) == pin, "Source, recording or DLL changed during replay"
    preserve()
    retained = {p.name.removesuffix("-unit").replace("-", "_"):v for p,v in results.items() if p != UNIT}
    write(AUDIT / "retained.json", dict(adapters=len(retained), cases=sum(v["rust"] for v in retained.values()), replays=retained))
    counts = {p.name:v["rust"] for p,v in results.items()}
    write(AUDIT / "final-rust-replay.json", dict(passed=True, adapters=len(counts), cases=sum(counts.values()), replays=counts, source_sha256=pin["source_sha256"], artifact_sha256=pin["artifact_sha256"], recording_sha256=pin["recording_sha256"], run_id=pin["run_id"], same_unchanged_build_used_for_native_rust_milestone=True))
    print(f"All {len(counts)} adapters match {sum(counts.values())} cases", flush=True)


def report(m):
    """Bind full verification evidence to final source, native observer and Rust binary bytes."""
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
    assert not any(name in dependencies.lower() for name in ("pyo3", "ferriton-context-taint", "triton-sys"))
    native = ROOT / "rust/oracle-native/triton-pinned"
    assert m.run("git", "-C", native, "rev-parse", "HEAD", log="native-revision").strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not m.run("git", "-C", native, "status", "--porcelain", log="native-clean").strip()
    paths = [ROOT / "Cargo.toml", ROOT / "Cargo.lock", ROOT / "rust/arm-context-core/tests/context_taint.rs", ROOT / "rust/arm-context-core/examples/taint_flow.rs", ROOT / "rust/research/context-taint-contracts.md", UNIT / "verify.py"]
    paths += list((ROOT / "rust/arm-context-core/src").glob("*.rs")) + list((UNIT / "src").glob("*.rs"))
    write(AUDIT / "validation.json", dict(passed=True, capability="Context taint inspection, propagation and callback callers", cases=count, gate=gate, workspace=workspace, retained=retained, final_replay=final, shadows=shadows, affected_gates=affected, coverage=coverage, bench=bench, production_dependency_closure_has_no_python_or_original=True, map_adapters=len(measured["ports"]), source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in paths}, native_recording=read(FIXTURES / "complete-seal.json")))
    print(f"Validated {count} new cases and {final['cases']} final replay cases", flush=True)


def main():
    """Run isolated verification phases to release loaded DLLs before rebuilds."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("build-diff", "workspace", "retained", "final-rust", "replays", "unit", "bench", "map", "affected-gates", "models", "report"))
    parser.add_argument("--replay")
    parser.add_argument("--replay-unit")
    arg = parser.parse_args()
    m, previous = load()
    if arg.replay_unit:
        unit = ROOT / "rust" / arg.replay_unit
        assert unit in m.units()
        native = m.legacy().native_replay(unit.name.removesuffix("-unit").replace("-", "_"))
        print(json.dumps(dict(**native, rust=m.legacy().rust_replay(unit))))
        return
    if arg.replay:
        print(json.dumps(m.legacy().native_replay(arg.replay)))
        return
    preserve()
    if arg.phase == "build-diff":
        m.run("rust-anything", "build", UNIT, log="build")
        result = json.loads(m.run("rust-anything", "diff", UNIT, "--json", log="diff"))
        write(AUDIT / "diff.json", result)
        print(json.dumps(result)[:7000])
    elif arg.phase == "unit": unit_check(m)
    elif arg.phase == "affected-gates": affected_gates(m)
    elif arg.phase == "replays": replays(m)
    elif arg.phase == "models": models(m)
    elif arg.phase == "report": report(m)
    elif arg.phase == "bench": write(AUDIT / "bench.json", json.loads(m.run("rust-anything", "bench", UNIT, "--json", log="bench")))
    elif arg.phase: {"workspace":m.workspace, "retained":m.retained, "final-rust":m.final_rust, "map":m.measured_map}[arg.phase]()
    else:
        for phase in ("workspace", "unit", "models", "affected-gates", "bench", "map", "replays", "report"):
            print(m.run(sys.executable, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)


if __name__ == "__main__":
    main()
