"""Verify symbolic program exports without modifying any historical evidence."""

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tomllib
import uuid

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/symbolic-export-integration"
FIXTURES = ROOT / "rust/symbolic-export-fixtures"


def load():
    """Reuse established runner mechanics with this milestone's preservation boundary."""
    spec = importlib.util.spec_from_file_location("export_milestone", ROOT / "rust/arm32-completion-unit/verify.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.UNIT, module.AUDIT, module.FIXTURES = UNIT, AUDIT, FIXTURES
    module.__file__ = __file__
    module.preserve = preserve
    return module


def read(path):
    """Read one UTF-8 JSON receipt."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write(path, data):
    """Persist this milestone's evidence."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def digest(path):
    """Fingerprint exact artifact bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def preserve():
    """Check old artifacts or their approved before-images, recordings and native pins."""
    baseline = read(AUDIT / "baseline.json")
    for name, wanted in baseline["files"].items():
        # Preserve the draft included in the snapshot as well as the final native seal.
        if name == "rust/reference/symbolic_export.py":
            path = AUDIT / "before" / name
        else:
            path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    for name, wanted in read(FIXTURES / "recording-seal.json")["sha256"].items():
        initial = {"rust/symbolic-export-unit/cases.jsonl": "initial-cases.jsonl",
                   "rust/symbolic-export-unit/recorded-from.json": "initial-recorded-from.json"}
        path = FIXTURES / initial[name] if name in initial else ROOT / name
        assert digest(path) == wanted, name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((FIXTURES / "initial-cases.jsonl").read_bytes())
    for name, wanted in read(FIXTURES / "supplement-seal.json")["sha256"].items():
        assert digest(ROOT / name) == wanted, name
    for name, wanted in read(ROOT / "rust/source-lock.json").items():
        assert digest(ROOT / "rust/oracle-native/triton-pinned" / name) == wanted, name
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [p for p in new["package"] if p not in old["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-symbolic-export", added
    new["package"].remove(added[0])
    assert new == old
    write(AUDIT / "preservation.json", dict(passed=True, historical_artifacts=len(baseline["files"]),
        before_images=len(baseline["approved"]) + int("rust/reference/symbolic_export.py" in baseline["files"]),
        sealed_native_cases=read(FIXTURES / "recording-seal.json")["cases"] + read(FIXTURES / "supplement-seal.json")["supplemental_cases"],
        native_source_pins_unchanged=True, only_new_verification_package_in_lockfile=True))


def unit_check(mechanics):
    """Build, diff, gate and replay the generated shadow in all four modes."""
    mechanics.run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        result = json.loads(mechanics.run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), result)
        assert result["passed"] and (command != "diff" or result["failed"] == 0), result
    shadow_file = UNIT / "shadow/ferriton_symbolic_export_shadow.py"
    generated = AUDIT / "shadow-generated" / (uuid.uuid4().hex + ".py")
    mechanics.run("rust-anything", "shadow", UNIT, "--out", generated, log="shadow-generate")
    if shadow_file.exists():
        assert shadow_file.read_bytes() == generated.read_bytes()
    else:
        shadow_file.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(generated, shadow_file)
    sys.path[:0] = [str(shadow_file.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    import importlib
    cases = mechanics.rows(UNIT / "cases.jsonl")
    modes = {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_EXPORT"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_symbolic_export_shadow", None)
        module = importlib.import_module("ferriton_symbolic_export_shadow")
        for case in cases:
            assert getattr(module, case["fn"])(*case["args"]) == case["ok"]
        assert module.stats["mismatches"] == 0
        modes[mode] = dict(cases=len(cases), **module.stats)
    write(AUDIT / "shadows.json", modes)
    print(f"Export: {len(cases)} exact; gate and four shadow modes passed", flush=True)


def models(mechanics):
    """Execute valid emitted Python with independent integer inputs and check coverage."""
    sys.path[:0] = [str(UNIT / "python"), str(ROOT / "rust/reference")]
    import ferriton_symbolic_export as port
    import symbolic_export as original
    import symbolic_export_complete as complete
    fixtures = original._programs()
    checks, error_messages = 0, set()
    for case in mechanics.rows(UNIT / "cases.jsonl"):
        value = json.loads(case["ok"])
        if isinstance(value, dict):
            error_messages.update(row["error"] for row in value["exports"] if "error" in row)
    for index, fixture in enumerate(fixtures):
        if not fixture["name"].startswith("chain-") or fixture["ops"][0][3] != "input": continue
        width = fixture["ops"][0][2]
        request = json.dumps(dict(case=index, representation=2, comments=True, assertions=False))
        native = original.scenario(request)
        actual = port.scenario(request)
        assert actual == native
        source = json.loads(actual)["exports"][0]["text"]
        for value in (0, 1, (1 << (width - 1)), (1 << width) - 1):
            # Native declarations initialize inputs to zero; replace only that documented declaration.
            compiled = source.replace("input = int(input())", f"input = {value}")
            scope = {}
            exec(compiled, scope)
            expected = (((value + 1) & ((1 << width) - 1)) ^ value)
            assert scope["ref_2"] == expected, (width, value, scope)
            assert "ref_1" not in scope, "unreachable expression leaked into the slice"
            checks += 1
    program_checks = 0
    for index, fixture in enumerate(fixtures):
        if "code" not in fixture: continue
        request = json.dumps(dict(case=index, representation=2, comments=True, assertions=False))
        native = complete.full_scenario(request)
        actual = port.full_scenario(request)
        assert actual == native
        source = json.loads(actual)["exports"][0]["text"]
        width = 64 if fixture["arch"] == "aarch64" else 32
        for value in (0, 1, (1 << (width - 1)), (1 << width) - 1):
            compiled = source
            for name in ("x0_input", "x1_input", "r0_input", "r1_input"):
                compiled = compiled.replace(f"{name} = int(input())", f"{name} = {value}")
            scope = {}
            exec(compiled, scope)
            result_id = max(int(name[4:]) for name in scope if name.startswith("ref_"))
            expected = 0 if fixture["thumb"] else (((value + (1 if width == 64 else 5)) & ((1 << width) - 1)) ^ value)
            assert scope[f"ref_{result_id}"] == expected, (fixture["name"], value)
            program_checks += 1
    write(AUDIT / "coverage.json", dict(passed=True, fixture_programs=len(fixtures),
        structured_requests=len(mechanics.rows(FIXTURES / "inputs.jsonl")) + len(mechanics.rows(FIXTURES / "supplement-inputs.jsonl")),
        native_error_messages=sorted(error_messages), independent_python_integer_checks=checks,
        independent_arm_program_python_checks=program_checks,
        public_arm_routes=["aarch64", "arm32", "thumb"], starting_representations=[0, 1, 2],
        comment_flags=[False, True], assertion_flags=[False, True], repeat_sequence=["python", "smt", "python"]))


def affected_gates(mechanics):
    """Gate copied graph and complete execution consumers without changing their old receipts."""
    results = {}
    snapshot_path = AUDIT / "gate-dependencies.json"
    snapshot = read(snapshot_path) if snapshot_path.exists() else {}
    dependencies_unchanged = bool(snapshot) and all(digest(ROOT / name) == wanted for name, wanted in snapshot.items())
    names = ("ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate", "ast-statement", "ast-array",
             "aarch64-simd", "arm32-completion")
    for name in names:
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / (name + "-unit")
        completed = AUDIT / "logs" / ("gate-retained-" + name + ".log")
        if completed.exists():
            previous = read(completed)
            if dependencies_unchanged and previous["passed"] and all(digest(path) == digest(target / "src" / path.name) for path in (original / "src").glob("*.rs")):
                results[name] = previous
                print("Retained successful current-milestone gate " + name, flush=True)
                continue
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)
        if (original / "data").exists(): shutil.copytree(original / "data", target / "data", dirs_exist_ok=True)
        for fixture in original.glob("*-cases.json"): shutil.copyfile(fixture, target / fixture.name)
        for source in (original / "python").rglob("*.py"):
            destination = target / "python" / source.relative_to(original / "python")
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, destination)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8-sig")
        cargo = re.sub(r'path = "([^"]+)"', lambda m: 'path = "' + (original / m.group(1)).resolve().as_posix() + '"', cargo)
        cargo += '\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "' + (ROOT / "rust/vendor/capstone").as_posix() + '" }\n'
        (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
        shutil.copyfile(ROOT / "Cargo.lock", target / "Cargo.lock")
        manifest = read(target / "rust-anything.json")
        if "size_sources" in manifest:
            manifest["size_sources"] = [str((original / path).resolve()) for path in manifest["size_sources"]]
        write(target / "rust-anything.json", manifest)
        if name in ("aarch64-simd", "arm32-completion"):
            fixture = AUDIT / "gated" / (name + "-fixtures")
            fixture.mkdir(exist_ok=True)
            shutil.copyfile(ROOT / "rust" / (name + "-fixtures/programs.json"), fixture / "programs.json")
        previous_target = os.environ.get("CARGO_TARGET_DIR")
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/symbolic-export-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try:
            result = json.loads(mechanics.run("rust-anything", "gate", target, "--json", log="gate-retained-" + name))
        finally:
            if previous_target is None: os.environ.pop("CARGO_TARGET_DIR", None)
            else: os.environ["CARGO_TARGET_DIR"] = previous_target
        assert result["passed"], result
        results[name] = result
        print("Affected gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)
    paths = [ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
    paths += list((ROOT / "rust/arm-context-core/src").glob("*.rs"))
    for unit in mechanics.units(): paths += [unit / "Cargo.toml", *list((unit / "src").glob("*.rs"))]
    paths += list((ROOT / "rust").glob("*-core/Cargo.toml"))
    write(snapshot_path, {p.relative_to(ROOT).as_posix(): digest(p) for p in paths})


def examples(mechanics):
    """Run both public example formats and execute emitted Python with an independent result."""
    command = ["cargo", "run", "-p", "ferriton-arm-context-core", "--example", "export_trace", "--locked", "--offline"]
    source = mechanics.run(*command, log="example-python")
    scope = {}
    exec(source.replace("input_value = int(input())", "input_value = 37"), scope)
    refs = {int(key[4:]): value for key, value in scope.items() if key.startswith("ref_")}
    assert refs[max(refs)] == 3
    (AUDIT / "example.py").write_text(source, encoding="utf-8")
    smt = mechanics.run(*command, "--", "smt", log="example-smt")
    assert "(declare-fun input_value" in smt and "(define-fun ref!" in smt
    (AUDIT / "example.smt2").write_text(smt, encoding="utf-8")
    write(AUDIT / "examples.json", dict(passed=True, input_value=37, result=3, formats=["python", "smt"]))


def report(mechanics):
    """Require all current receipts and bind the final evidence to source and DLL bytes."""
    preserve()
    diff, gate = read(AUDIT / "diff.json"), read(AUDIT / "gate.json")
    count = len(mechanics.rows(UNIT / "cases.jsonl"))
    assert diff["passed"] == diff["total"] == count and not diff["failed"] and gate["passed"]
    workspace = read(AUDIT / "workspace.json")
    assert all(check["passed"] for check in workspace.values())
    retained = read(AUDIT / "retained.json")
    final = read(AUDIT / "final-rust-replay.json")
    assert final["passed"] and final["cases"] == retained["cases"] + count
    for key in ("source_sha256", "artifact_sha256"):
        for name, wanted in final[key].items(): assert digest(ROOT / name) == wanted, name
    assert read(AUDIT / "coverage.json")["passed"]
    assert all(row["mismatches"] == 0 for row in read(AUDIT / "shadows.json").values())
    assert all(row["passed"] for row in read(AUDIT / "affected-gates.json").values())
    for name, wanted in read(AUDIT / "gate-dependencies.json").items(): assert digest(ROOT / name) == wanted, name
    assert read(AUDIT / "examples.json")["passed"]
    measured = read(AUDIT / "measured-port-map.json")
    assert len(measured["ports"]) == len(mechanics.units())
    assert not any(port.get("changed_upstream") for port in measured["ports"])
    assert sum(row["cases"] for row in read(AUDIT / "bench.json")) == count
    native_root = ROOT / "rust/oracle-native/triton-pinned"
    revision = mechanics.run("git", "-C", native_root, "rev-parse", "HEAD", log="native-revision").strip()
    assert revision == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not mechanics.run("git", "-C", native_root, "status", "--porcelain", log="native-clean").strip()
    native_files = [native_root / "src/libtriton/engines/lifters" / ("liftingTo" + language + ".cpp") for language in ("Python", "SMT")]
    write(AUDIT / "native-source.json", dict(passed=True, revision=revision,
        sha256={p.relative_to(ROOT).as_posix(): digest(p) for p in native_files}))
    sources = [ROOT / "rust/ast-foundation-unit/src/port.rs", ROOT / "rust/arm-context-core/src/lib.rs",
               UNIT / "src/port.rs", UNIT / "verify.py", ROOT / "rust/reference/symbolic_export.py",
               ROOT / "rust/reference/symbolic_export_complete.py", ROOT / "rust/arm-context-core/tests/symbolic_export.rs",
               ROOT / "rust/arm-context-core/examples/export_trace.rs", UNIT / "rust-anything.json",
               FIXTURES / "recording-seal.json", FIXTURES / "supplement-seal.json"]
    write(AUDIT / "validation.json", dict(passed=True, capability="symbolic program Python/SMT export",
        cases=count, gate=gate, workspace=workspace, retained=retained, final_replay=final,
        shadows=read(AUDIT / "shadows.json"), bench=read(AUDIT / "bench.json"), coverage=read(AUDIT / "coverage.json"),
        affected_gates=read(AUDIT / "affected-gates.json"),
        native_source=read(AUDIT / "native-source.json"), measured_map_adapters=len(measured["ports"]), examples=read(AUDIT / "examples.json"),
        source_sha256={p.relative_to(ROOT).as_posix(): digest(p) for p in sources}))


def main():
    """Run phases in fresh processes so loaded verification DLLs do not block builds."""
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("workspace", "retained", "unit", "bench", "map", "final-rust", "models", "examples", "affected-gates", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    mechanics = load()
    if args.replay:
        print(json.dumps(mechanics.legacy().native_replay(args.replay)))
        return
    preserve()
    if args.phase:
        if args.phase == "unit": unit_check(mechanics)
        elif args.phase == "models": models(mechanics)
        elif args.phase == "examples": examples(mechanics)
        elif args.phase == "affected-gates": affected_gates(mechanics)
        elif args.phase == "report": report(mechanics)
        elif args.phase == "bench": write(AUDIT / "bench.json", json.loads(mechanics.run("rust-anything", "bench", UNIT, "--json", log="bench")))
        else: {"workspace": mechanics.workspace, "retained": mechanics.retained, "map": mechanics.measured_map, "final-rust": mechanics.final_rust}[args.phase]()
        return
    for phase in ("workspace", "retained", "unit", "models", "examples", "affected-gates", "bench", "map", "final-rust", "report"):
        print(mechanics.run(sys.executable, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)


if __name__ == "__main__":
    main()
