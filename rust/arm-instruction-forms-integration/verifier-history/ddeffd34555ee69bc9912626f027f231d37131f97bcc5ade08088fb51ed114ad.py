"""Verify the approved ARM instruction-form module against source-bound native evidence."""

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
import sys
import tempfile
import tomllib
import types

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/arm-instruction-forms-integration"
FIXTURES = ROOT / "rust/arm-instruction-forms-fixtures"
NEW_PYTHON = ROOT / "target/solver-native/venv/Scripts/python.exe"
OLD_PYTHON = ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"


def module(name, path):
    """Load historical verification mechanics without invoking an old milestone."""
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


PREVIOUS = module("forms_llvm_previous", ROOT / "rust/llvm-unit/verify.py")
read, write, digest, rows, units = PREVIOUS.read, PREVIOUS.write, PREVIOUS.digest, PREVIOUS.rows, PREVIOUS.units


def inherited(previous, name, **overrides):
    """Bind existing verification logic to this milestone, preserving its historical source."""
    function = getattr(previous, name)
    namespace = dict(function.__globals__)
    namespace.update(ROOT=ROOT, UNIT=UNIT, AUDIT=AUDIT, FIXTURES=FIXTURES, __file__=__file__,
                     read=read, write=write, digest=digest, rows=rows, units=units,
                     run=run, preserve=preserve, source_pin=source_pin, replay_pin=replay_pin,
                     NEW_PYTHON=NEW_PYTHON, OLD_PYTHON=OLD_PYTHON, TOOL=TOOL)
    namespace.update(overrides)
    return types.FunctionType(function.__code__, namespace, function.__name__, function.__defaults__, function.__closure__)


def run(*args, log=None, env=None):
    """Execute a checked command with full logs and the matching native Python runtime."""
    process_env = dict(os.environ)
    python = NEW_PYTHON if args and any(str(p).endswith(name + "-unit") for p in args for name in ("solver", "synthesis", "llvm")) else OLD_PYTHON
    process_env["PYO3_PYTHON"] = str(python)
    process_env["PATH"] = str(python.parent) + os.pathsep + process_env["PATH"]
    process_env["PYTHONIOENCODING"] = "utf-8"
    if env: process_env.update(env)
    return inherited(PREVIOUS, "run")(*args, log=log, env=process_env)


def preserve():
    """Verify retained evidence, generated bindings, complete case prefixes and lock versions."""
    baseline = read(AUDIT / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    for name, wanted in read(FIXTURES / "recording-seal.json")["sha256"].items():
        assert digest(ROOT / name) == wanted, name
    for path in [FIXTURES / "initial-cases.jsonl", *(AUDIT / name / "rust/arm-instruction-forms-unit/cases.jsonl" for name in ("before-branch-extension", "before-helper-extension", "before-final-conditions", "before-original-tests", "before-native-boundaries", "before-program-routes"))]:
        assert (UNIT / "cases.jsonl").read_bytes().startswith(path.read_bytes()), path
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))["package"]
    current = {(p["name"], p["version"]): p for p in tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))["package"]}
    for package in old:
        value = current[(package["name"], package["version"])]
        for field in ("source", "checksum"): assert value.get(field) == package.get(field)
    write(AUDIT / "preservation.json", dict(passed=True, historical_files=len(baseline["files"]), all_recorded_prefixes_preserved=True, dependency_versions_preserved=True))


def helpers():
    """Reuse every retained adapter's native/Rust replay implementation."""
    helper, previous = PREVIOUS.helpers()
    helper.UNIT, helper.AUDIT, helper.FIXTURES, helper.__file__ = UNIT, AUDIT, FIXTURES, __file__
    helper.units, helper.rows, helper.run, helper.preserve = units, rows, run, preserve
    return helper, previous


def source_pin():
    """Hash live production/tests, transport sources, immutable inputs and verifier mechanics."""
    files = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__), ROOT / "rust/reference/arm_instruction_forms.py"}
    for folder in [*units(), *(ROOT / "rust").glob("*-core")]:
        files.update(p for p in folder.rglob("*.rs") if "shadow" not in p.parts)
        files.add(folder / "Cargo.toml")
    for unit in units(): files.update(unit / name for name in ("cases.jsonl", "recorded-from.json", "rust-anything.json"))
    files.update(FIXTURES.glob("*.py"))
    files.update(FIXTURES / name for name in ("programs.json", "original-calls.json", "inputs.jsonl", "recording-seal.json", "trace-points.json", "native/observe.cpp", "native-build/Release/_arm_instruction_forms_oracle.pyd"))
    files.update(ROOT / "rust" / name / "verify.py" for name in ("llvm-unit", "solver-unit", "symbolic-assignment-unit"))
    return {p.relative_to(ROOT).as_posix(): digest(p) for p in sorted(files)}


def replay_pin():
    """Bind exact replay results to all rebuilt DLLs and the current complete source tree."""
    current = inherited(PREVIOUS, "replay_pin")()
    prior = AUDIT / "replays/source-pin.json"
    if prior.exists():
        previous = read(prior)
        before = dict(previous["source_sha256"])
        after = dict(current["source_sha256"])
        verifier = "rust/arm-instruction-forms-unit/verify.py"
        version = before.pop(verifier)
        after.pop(verifier)
        if before == after and previous["artifact_sha256"] == current["artifact_sha256"]:
            # A runner repair preserves exact production/recording/DLL pins and its archived version.
            assert digest(AUDIT / "verifier-history" / (version + ".py")) == version
            return previous
    return current


def replay_unit(name):
    """Independently run original and Rust outputs for one immutable retained adapter."""
    unit = ROOT / "rust" / name
    helper = helpers()[0].legacy()
    if name in ("solver-unit", "synthesis-unit", "llvm-unit", UNIT.name):
        sys.path.insert(0, str(ROOT / "rust/reference"))
        original = importlib.import_module(name.removesuffix("-unit").replace("-", "_"))
        corpus = rows(unit / "cases.jsonl")
        for case in corpus: assert getattr(original, case["fn"])(*case["args"]) == case["ok"], case["args"]
        native = dict(native=len(corpus), binary_pin_rebindings=0)
    else:
        native = helper.native_replay(name.removesuffix("-unit").replace("-", "_"))
    return dict(**native, rust=helper.rust_replay(unit))


def unit_check():
    """Build, require exact diff/gate, and replay the full corpus in all four shadow modes."""
    run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        value = json.loads(run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), value)
        assert value.get("passed") and (command != "diff" or not value["failed"]), value
    staged = Path(tempfile.mkdtemp(prefix="arm-forms-shadow-", dir=ROOT / "target")) / "ferriton_arm_instruction_forms_shadow.py"
    run("rust-anything", "shadow", UNIT, "--out", staged, log="shadow-generate")
    path = UNIT / "shadow" / staged.name
    path.parent.mkdir(exist_ok=True)
    shutil.copyfile(staged, path)
    sys.path[:0] = [str(path.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    results = {}
    for mode in ("old", "shadow", "new", "original-override"):
        switch = "RUST_ANYTHING_UNIT_FERRITON_ARM_INSTRUCTION_FORMS"
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_arm_instruction_forms_shadow", None)
        shadow = importlib.import_module("ferriton_arm_instruction_forms_shadow")
        corpus = rows(UNIT / "cases.jsonl")
        for case in corpus: assert getattr(shadow, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert not shadow.stats["mismatches"]
        results[mode] = dict(cases=len(corpus), **shadow.stats)
        write(AUDIT / "shadows.json", results)
        print("Shadow " + mode + " passed", flush=True)


def affected_gates(helper):
    """Gate affected ARM execution and shared IR consumers in isolated evidence copies."""
    resume = AUDIT / "affected-gates-partial-pin.json"
    if resume.exists():
        previous = read(resume)
        verifier = "rust/arm-instruction-forms-unit/verify.py"
        version = previous.pop(verifier)
        assert digest(AUDIT / "verifier-history" / (version + ".py")) == version
        assert previous == {key: value for key, value in source_pin().items() if key != verifier}
        results = read(AUDIT / "affected-gates.json")
    else:
        inherited(helpers()[1], "affected_gates")(helper)
        results = read(AUDIT / "affected-gates.json")
    retained_tool = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
    assert digest(retained_tool) == read(ROOT / "rust/context-lea-integration/tool-build.json")["executable_sha256"]
    names = ("aarch64-dataflow", "aarch64-arithmetic", "aarch64-bitops", "aarch64-comparison", "aarch64-controlflow", "aarch64-select", "aarch64-memory", "aarch64-simd", "aarch64-system", "arm32-execution", "arm32-integer", "arm32-memory", "arm32-completion", "arm-field", "context-lea", "solver", "synthesis", "llvm")
    for name in names:
        if name in results and results[name]["passed"]:
            continue
        original = ROOT / "rust" / (name + "-unit")
        if not original.exists(): raise AssertionError(original)
        target = AUDIT / "gated" / original.name
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        for folder in ("src", "data", "python"):
            if (original / folder).exists(): shutil.copytree(original / folder, target / folder, dirs_exist_ok=True)
        for source in (original / "src").glob("*.rs"):
            for relative in re.findall(r'include_(?:str|bytes)!\(\s*"([^"\n]+)"\s*\)', source.read_text(encoding="utf-8")):
                destination = (target / "src" / relative).resolve()
                assert destination.is_relative_to(AUDIT)
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile((source.parent / relative).resolve(), destination)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8-sig")
        cargo = re.sub(r'path = "([^"]+)"', lambda match: 'path = "' + (original / match[1]).resolve().as_posix() + '"', cargo)
        cargo += '\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "' + (ROOT / "rust/vendor/capstone").as_posix() + '" }\n'
        (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
        shutil.copyfile(ROOT / "Cargo.lock", target / "Cargo.lock")
        manifest = read(target / "rust-anything.json")
        if "size_sources" in manifest: manifest["size_sources"] = [str((original / path).resolve()) for path in manifest["size_sources"]]
        write(target / "rust-anything.json", manifest)
        # Historical gates require their audited size_sources-aware runner and unchanged budget.
        tool = TOOL if name in ("solver", "synthesis", "llvm") else retained_tool
        value = json.loads(run(tool, "gate", target, "--json", log="gate-retained-" + name,
                               env={"CARGO_TARGET_DIR": str(ROOT / "target/solver-gates"), "CARGO_NET_OFFLINE": "true"}))
        assert value["passed"], value
        results[name] = value
        write(AUDIT / "affected-gates.json", results)
        print("Affected gate " + name + " passed", flush=True)


def report():
    """Accept completion only with a resolved manifest and all current integration receipts."""
    preserve()
    names = ("workspace", "features", "diff", "gate", "shadows", "retained", "final-rust-replay", "affected-gates", "bench", "measured-port-map", "form-manifest", "native-branch-witnesses", "original-tests")
    artifacts = {name: read(AUDIT / (name + ".json")) for name in names}
    count = len(rows(UNIT / "cases.jsonl"))
    assert artifacts["gate"]["passed"] and artifacts["form-manifest"]["complete"]
    assert artifacts["diff"]["total"] == artifacts["diff"]["passed"] == count and not artifacts["diff"]["failed"]
    assert len(artifacts["workspace"]) == 6 and all(v["passed"] for v in artifacts["workspace"].values())
    assert len(artifacts["features"]) == 8 and all(v["passed"] for v in artifacts["features"].values())
    assert len(artifacts["shadows"]) == 4 and all(v["cases"] == count and not v["mismatches"] for v in artifacts["shadows"].values())
    assert all(v["passed"] for v in artifacts["affected-gates"].values())
    assert artifacts["retained"]["adapters"] == 87 and artifacts["retained"]["cases"] == 346766
    assert artifacts["final-rust-replay"]["cases"] == 346766 + count
    assert sum(v["cases"] for v in artifacts["bench"]) == count
    assert len(artifacts["measured-port-map"]["ports"]) == len(units())
    assert not any(p.get("changed_upstream") for p in artifacts["measured-port-map"]["ports"])
    assert artifacts["native-branch-witnesses"]["exact_original_matches"] == count
    assert artifacts["original-tests"]["passed"] and artifacts["original-tests"]["actual_captured_calls"] == 19
    assert all(artifacts["final-rust-replay"][key] == value for key, value in replay_pin().items())
    current = source_pin()
    verifier = "rust/arm-instruction-forms-unit/verify.py"
    versions = {}
    for phase in ("workspace", "features", "unit", "bench", "map", "affected-gates", "replays", "native"):
        pin = read(AUDIT / "phase-pins" / (phase + ".json"))
        version = pin.pop(verifier)
        assert digest(AUDIT / "verifier-history" / (version + ".py")) == version
        assert pin == {name: value for name, value in current.items() if name != verifier}, phase
        versions[phase] = version
    native_pins = read(AUDIT / "native-artifact-pins.json")
    assert native_pins["passed"]
    for name, wanted in native_pins["sha256"].items(): assert digest(ROOT / name) == wanted, name
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--all-features", "--edges", "normal", "--locked", "--offline", log="production-dependencies")
    assert not any(name in tree.lower() for name in ("pyo3", "triton-sys", "ferriton-arm-instruction-forms v"))
    documents = [ROOT / name for name in ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md", "rust/arm-instruction-forms-plan.md", "rust/arm-instruction-forms-unit/CHECKPOINT.md")]
    write(AUDIT / "validation.json", dict(passed=True, module="ARM instruction forms", cases=count, source_sha256=current, verification_versions=versions, native_artifact_pins=native_pins, document_sha256={p.relative_to(ROOT).as_posix(): digest(p) for p in documents}, production_dependency_closure_has_no_python_or_original=True, **artifacts))
    print(f"Validated {count} new and 346766 retained exact cases", flush=True)


def main():
    """Run isolated integration phases so loaded DLLs cannot interfere with later builds."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("workspace", "features", "unit", "bench", "map", "affected-gates", "replays", "native", "report"))
    parser.add_argument("--replay-unit")
    args = parser.parse_args()
    if args.replay_unit:
        print(json.dumps(replay_unit(args.replay_unit))); return
    preserve()
    pin = source_pin()
    helper, previous = helpers()
    if args.phase == "workspace": inherited(previous, "workspace")()
    elif args.phase == "features": inherited(PREVIOUS, "features")()
    elif args.phase == "unit": unit_check()
    elif args.phase == "bench": write(AUDIT / "bench.json", json.loads(run("rust-anything", "bench", UNIT, "--json", log="bench")))
    elif args.phase == "map": inherited(module("forms_map", ROOT / "rust/symbolic-assignment-unit/verify.py"), "measured_map")(helper)
    elif args.phase == "replays": inherited(PREVIOUS, "replays")()
    elif args.phase == "affected-gates": affected_gates(helper)
    elif args.phase == "native":
        for script in ("trace_check", "manifest", "original_tests"):
            print(run(OLD_PYTHON, FIXTURES / (script + ".py"), log=script), end="", flush=True)
    elif args.phase == "report": report()
    else:
        for phase in ("native", "features", "workspace", "unit", "bench", "map", "affected-gates", "replays", "report"):
            print(run(OLD_PYTHON, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)
    if args.phase and args.phase != "report":
        assert source_pin() == pin, "Sources changed during " + args.phase
        archive = AUDIT / "verifier-history" / (digest(Path(__file__)) + ".py")
        archive.parent.mkdir(exist_ok=True)
        shutil.copyfile(__file__, archive)
        write(AUDIT / "phase-pins" / (args.phase + ".json"), pin)


if __name__ == "__main__":
    main()
