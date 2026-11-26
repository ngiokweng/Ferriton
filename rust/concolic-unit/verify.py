"""Verify Context concolic replay without rewriting historical evidence."""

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

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/concolic-integration"
FIXTURES = ROOT / "rust/concolic-fixtures"


def read(path):
    """Read a UTF-8 receipt."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write(path, value):
    """Write this milestone's evidence."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Fingerprint exact artifact bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load():
    """Reuse established build, native replay, workspace and map mechanics."""
    spec = importlib.util.spec_from_file_location("concolic_previous", ROOT / "rust/block-simplification-unit/verify.py")
    previous = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(previous)
    m = previous.load()
    m.UNIT, m.AUDIT, m.FIXTURES = UNIT, AUDIT, FIXTURES
    m.__file__, m.preserve = __file__, preserve
    return m


def preserve():
    """Check historical bytes, native recordings and the precise local dependency changes."""
    baseline = read(AUDIT / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    for name, wanted in read(FIXTURES / "recording-seal.json")["sha256"].items():
        initial = {"rust/reference/concolic.py": "initial-reference.py", "rust/concolic-unit/recorded-from.json": "initial-recorded-from.json"}
        assert digest(FIXTURES / initial[name] if name in initial else ROOT / name) == wanted, name
    for name, wanted in read(FIXTURES / "observer-seal.json")["sha256"].items():
        assert digest(ROOT / name) == wanted, name
    for name, wanted in read(ROOT / "rust/source-lock.json").items():
        assert digest(ROOT / "rust/oracle-native/triton-pinned" / name) == wanted, name
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    new["package"] = [p for p in new["package"] if p["name"] != "ferriton-concolic"]
    for package in new["package"]:
        if package["name"] == "ferriton-arm-context-core": package["dependencies"].remove("ferriton-symbolic-variable-core")
    assert old == new
    write(AUDIT / "preservation.json", dict(passed=True, historical_files=len(baseline["files"]), before_images=len(baseline["approved"]), native_pins_unchanged=True, only_local_dependencies_changed=True))


def unit_check(m):
    """Require exact diff, gate, and all four shadow modes for every recorded case."""
    m.run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        result = json.loads(m.run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), result)
        assert result["passed"] and (command != "diff" or not result["failed"]), result
    path = UNIT / "shadow/ferriton_concolic_shadow.py"
    m.run("rust-anything", "shadow", UNIT, "--out", path, log="shadow-generate")
    sys.path[:0] = [str(path.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    results = {}
    cases = m.rows(UNIT / "cases.jsonl")
    switch = "RUST_ANYTHING_UNIT_FERRITON_CONCOLIC"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_concolic_shadow", None)
        module = importlib.import_module("ferriton_concolic_shadow")
        for case in cases: assert module.scenario(*case["args"]) == case["ok"], case["args"]
        assert module.stats["mismatches"] == 0
        results[mode] = dict(cases=len(cases), **module.stats)
    write(AUDIT / "shadows.json", results)
    print(f"Concolic: {len(cases)} exact; gate and four shadows passed", flush=True)


def affected_gates(m):
    """Gate Context, callback and execution consumers in isolated evidence copies."""
    names = ("context-callback", "context-lea", "ir-nop", "aarch64-dataflow", "arm32-execution", "register-symbolization", "memory-symbolization", "symbolic-export", "block-simplification")
    results = {}
    for name in names:
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / (name + "-unit")
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)
        # Compile-time fixture paths remain relative to the copied source tree.
        # Stage those immutable files instead of rewriting historical Rust sources.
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
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/concolic-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try: result = json.loads(m.run("rust-anything", "gate", target, "--json", log="gate-retained-" + name))
        finally: os.environ.pop("CARGO_TARGET_DIR", None)
        assert result["passed"], result
        results[name] = result
        print("Affected gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)


def models(m):
    """Audit finite native coverage and independently check updated integer results."""
    cases = m.rows(UNIT / "cases.jsonl")
    combinations, errors, checks = set(), set(), 0
    for case in cases:
        result = json.loads(case["ok"])
        if not isinstance(result, dict): continue
        arg = json.loads(case["args"][0])
        combinations.add(tuple(arg[key] for key in ("arch", "seed", "mode", "hook", "action")))
        for name, row in result["outputs"]:
            if isinstance(row, dict) and "error" in row: errors.add(row["error"])
            if name != "after": continue
            width = 64 if arg["arch"] == 0 else 32
            value = (0, 1, 37, 1 << (width - 1), (1 << width) - 1)[arg["seed"]]
            expected = (2 * value) & ((1 << width) - 1)
            assert row["register"] == row["memory"] == str(expected)
            assert int.from_bytes(bytes.fromhex(row["area"]), "little") == expected
            assert row["physical"][1] == row["physical"][3] == "42"
            assert row["paths"][0]["branches"][0][0] is True
            assert row["predicate"][1] == str(int(expected == 42))
            checks += 6
    assert len(combinations) == 900 and "input write blocked" in errors
    assert any("too big" in error for error in errors)
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "concolic_replay", "--locked", "--offline", log="public-example")
    assert "input=100, symbolic result=105, physical result=42" in output
    assert "SSA dependencies=2" in output
    write(AUDIT / "coverage.json", dict(passed=True, native_combinations=len(combinations), independent_checks=checks, errors=sorted(errors), public_example=True))


def report(m):
    """Bind completed gates, full replay and preservation to final implementation bytes."""
    preserve()
    diff, gate, workspace, retained, final, shadows, affected, coverage, measured, bench = [read(AUDIT / (name + ".json")) for name in ("diff", "gate", "workspace", "retained", "final-rust-replay", "shadows", "affected-gates", "coverage", "measured-port-map", "bench")]
    count = len(m.rows(UNIT / "cases.jsonl"))
    assert diff["total"] == diff["passed"] == count and not diff["failed"] and gate["passed"]
    assert all(value["passed"] for value in workspace.values())
    assert final["passed"] and final["cases"] == retained["cases"] + count
    for field in ("source_sha256", "artifact_sha256"):
        for name, wanted in final[field].items(): assert digest(ROOT / name) == wanted, name
    assert all(value["mismatches"] == 0 and value["cases"] == count for value in shadows.values())
    assert all(value["passed"] for value in affected.values()) and coverage["passed"]
    assert len(measured["ports"]) == len(m.units()) and not any(p.get("changed_upstream") for p in measured["ports"])
    assert sum(row["cases"] for row in bench) == count
    dependencies = m.run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="production-dependencies")
    assert not any(name in dependencies.lower() for name in ("pyo3", "ferriton-concolic", "triton-sys"))
    native = ROOT / "rust/oracle-native/triton-pinned"
    assert m.run("git", "-C", native, "rev-parse", "HEAD", log="native-revision").strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not m.run("git", "-C", native, "status", "--porcelain", log="native-clean").strip()
    native_sources = [native / path for path in ("src/libtriton/context/context.cpp", "src/libtriton/engines/symbolic/symbolicEngine.cpp", "src/libtriton/engines/symbolic/pathManager.cpp")]
    native_sources += [FIXTURES / "native/observe.cpp", FIXTURES / "native/CMakeLists.txt", FIXTURES / "native-build/Release/_concolic_oracle.pyd", ROOT / "rust/reference/concolic.py", ROOT / "rust/reference/concolic_callbacks.py"]
    write(AUDIT / "native-source.json", dict(revision="0ff0315021c416995e169334b25eb84f818caaeb", clean=True, sha256={p.relative_to(ROOT).as_posix():digest(p) for p in native_sources}))
    paths = [ROOT / "Cargo.toml", ROOT / "Cargo.lock", ROOT / "rust/arm-context-core/Cargo.toml", ROOT / "rust/arm-context-core/tests/concolic.rs", ROOT / "rust/arm-context-core/examples/concolic_replay.rs", ROOT / "rust/research/concolic-contracts.md", UNIT / "verify.py"]
    paths += list((ROOT / "rust/arm-context-core/src").glob("*.rs")) + list((UNIT / "src").glob("*.rs"))
    write(AUDIT / "validation.json", dict(passed=True, capability="Context concolic replay and path inspection", cases=count, gate=gate, workspace=workspace, retained=retained, final_replay=final, shadows=shadows, affected_gates=affected, coverage=coverage, bench=bench, native_source=read(AUDIT / "native-source.json"), production_dependency_closure_has_no_python_or_original=True, map_adapters=len(measured["ports"]), source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in paths}))
    print(f"Validated {count} new cases and {final['cases']} final replay cases", flush=True)


def main():
    """Run isolated phases so loaded DLLs cannot block subsequent rebuilds."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("build-diff", "workspace", "retained", "final-rust", "unit", "bench", "map", "affected-gates", "models", "report"))
    parser.add_argument("--replay")
    arg = parser.parse_args()
    m = load()
    if arg.replay:
        print(json.dumps(m.legacy().native_replay(arg.replay)))
        return
    preserve()
    if arg.phase == "build-diff":
        m.run("rust-anything", "build", UNIT, log="build")
        result = json.loads(m.run("rust-anything", "diff", UNIT, "--json", log="diff"))
        write(AUDIT / "diff.json", result)
        print(json.dumps(result)[:6000])
    elif arg.phase == "unit": unit_check(m)
    elif arg.phase == "affected-gates": affected_gates(m)
    elif arg.phase == "models": models(m)
    elif arg.phase == "report": report(m)
    elif arg.phase == "bench": write(AUDIT / "bench.json", json.loads(m.run("rust-anything", "bench", UNIT, "--json", log="bench")))
    elif arg.phase: {"workspace":m.workspace, "retained":m.retained, "final-rust":m.final_rust, "map":m.measured_map}[arg.phase]()
    else:
        for phase in ("workspace", "retained", "unit", "models", "affected-gates", "bench", "map", "final-rust", "report"):
            print(m.run(sys.executable, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)


if __name__ == "__main__":
    main()
