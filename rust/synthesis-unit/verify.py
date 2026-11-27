"""Verify the complete Synthesis module while preserving all historical migration evidence."""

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
import tempfile
import tomllib
import types

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/synthesis-integration"
FIXTURES = ROOT / "rust/synthesis-fixtures"
NEW_PYTHON = ROOT / "target/solver-native/venv/Scripts/python.exe"
OLD_PYTHON = ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"


def read(path):
    """Read UTF-8 or PowerShell UTF-16 tool receipts."""
    raw = Path(path).read_bytes()
    return json.loads(raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig"))


def write(path, value):
    """Persist current milestone evidence in UTF-8."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Return the SHA256 of a file's exact bytes."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def rows(path):
    """Parse JSONL at LF only, retaining embedded Unicode separators."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8-sig").split("\n") if line]


def module(name, path):
    """Load retained verification mechanics without running a historical milestone main."""
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def units():
    """Return every live module adapter, excluding archived copies."""
    return sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))


def run(*args, log=None, env=None):
    """Run a checked command with output retained under this module's milestone."""
    if str(args[0]) == "rust-anything": args = (TOOL, *args[1:])
    process_env = dict(os.environ)
    process_env["CARGO_INCREMENTAL"] = "0"
    process_env["RUST_ANYTHING_PYTHON_RAISE_PROBE"] = str(ROOT / "rust/solver-fixtures/trace_errors.py")
    if env: process_env.update(env)
    result = subprocess.run(list(map(str, args)), cwd=ROOT, env=process_env, capture_output=True, encoding="utf-8", errors="replace")
    if log:
        folder = AUDIT / "logs"
        folder.mkdir(exist_ok=True)
        (folder / (log + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode: raise RuntimeError(f"{log}: exit {result.returncode}\n{(result.stdout+result.stderr)[-7000:]}")
    return result.stdout


def preserve():
    """Protect baseline sources, native recordings, generated bindings and dependency pins."""
    baseline = read(AUDIT / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    for name, wanted in read(FIXTURES / "recording-seal.json")["sha256"].items(): assert digest(ROOT / name) == wanted, name
    initial = AUDIT / "initial-recording"
    assert (UNIT / "cases.jsonl").read_bytes().startswith((initial / "cases.jsonl").read_bytes())
    assert digest(initial / "cases.jsonl") == read(initial / "recording-seal.json")["sha256"]["rust/synthesis-unit/cases.jsonl"]
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    current = {(p["name"], p["version"]): p for p in new["package"]}
    for package in old["package"]:
        value = current[(package["name"], package["version"])]
        for field in ("source", "checksum"): assert value.get(field) == package.get(field)
    write(AUDIT / "preservation.json", dict(passed=True, historical_files=len(baseline["files"]), generated_bindings_and_recording_unchanged=True, dependency_versions_preserved=True))


def inherited(previous, name, **overrides):
    """Bind a retained runner to current evidence without modifying its historical file."""
    fn = getattr(previous, name)
    namespace = dict(fn.__globals__)
    namespace.update(ROOT=ROOT, UNIT=UNIT, AUDIT=AUDIT, FIXTURES=FIXTURES, __file__=__file__,
                     read=read, write=write, digest=digest, rows=rows, units=units, run=run, preserve=preserve)
    namespace.update(overrides)
    return types.FunctionType(fn.__code__, namespace, fn.__name__, fn.__defaults__, fn.__closure__)


def helpers():
    """Reuse all pre-Solver native/Rust adapter dispatch with current milestone boundaries."""
    previous = module("synthesis_solver_previous", ROOT / "rust/solver-unit/verify.py")
    helper, _ = previous.helpers()
    helper.UNIT, helper.AUDIT, helper.FIXTURES, helper.__file__ = UNIT, AUDIT, FIXTURES, __file__
    helper.units, helper.rows, helper.run, helper.preserve = units, rows, run, preserve
    return helper, previous


def source_pin():
    """Seal all live Rust sources/manifests, recordings and current verifier/fixture sources."""
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__), ROOT / "rust/reference/synthesis.py"}
    for folder in [*units(), *(ROOT / "rust").glob("*-core")]:
        paths.update(path for path in folder.rglob("*.rs") if "shadow" not in path.parts)
        paths.add(folder / "Cargo.toml")
    for unit in units(): paths.update(unit / name for name in ("cases.jsonl", "recorded-from.json", "rust-anything.json"))
    paths.update(path for path in FIXTURES.rglob("*") if path.is_file() and "__pycache__" not in path.parts)
    return {path.relative_to(ROOT).as_posix(): digest(path) for path in sorted(paths)}


def replay_pin():
    """Bind every replay to final production sources, unchanged recordings and rebuilt artifacts."""
    artifacts = {}
    for unit in units():
        package = tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"]
        path = ROOT / "target/debug" / (package.replace("-", "_") + ".dll")
        artifacts[path.relative_to(ROOT).as_posix()] = digest(path)
    pin = dict(source_sha256=source_pin(), artifact_sha256=artifacts)
    pin["run_id"] = hashlib.sha256(json.dumps(pin, sort_keys=True).encode()).hexdigest()
    return pin


def replay_unit(name):
    """Independently execute original and rebuilt Rust outputs for one adapter."""
    unit = ROOT / "rust" / name
    assert unit in units()
    helper = helpers()[0].legacy()
    if name in ("solver-unit", "synthesis-unit"):
        sys.path.insert(0, str(ROOT / "rust/reference"))
        original = importlib.import_module(name.removesuffix("-unit"))
        corpus = rows(unit / "cases.jsonl")
        for case in corpus: assert getattr(original, case["fn"])(*case["args"]) == case["ok"], case["args"]
        native = dict(native=len(corpus), binary_pin_rebindings=0)
    else:
        native = helper.native_replay(name.removesuffix("-unit").replace("-", "_"))
    return dict(**native, rust=helper.rust_replay(unit))


def replays():
    """Replay all retained corpora; resume receipts only with identical source/artifact pins."""
    pin = replay_pin()
    folder = AUDIT / "replays"
    write(folder / "source-pin.json", pin)
    def replay(unit):
        """Run each adapter in its matching interpreter, with a source-bound receipt."""
        path = folder / (unit.name + ".json")
        if path.exists() and read(path).get("run_id") == pin["run_id"]: return unit, read(path)
        python = NEW_PYTHON if unit.name in ("solver-unit", "synthesis-unit") else OLD_PYTHON
        value = json.loads(run(python, __file__, "--replay-unit", unit.name, log="replay-" + unit.name))
        assert value["native"] == value["rust"] == len(rows(unit / "cases.jsonl")), unit.name
        value["run_id"] = pin["run_id"]
        write(path, value)
        print(f"Native/Rust {unit.name}: {value['rust']}/{value['rust']}", flush=True)
        return unit, value
    with ThreadPoolExecutor(max_workers=4) as pool: results = dict(pool.map(replay, units()))
    assert replay_pin() == pin
    retained = {p.name: v for p, v in results.items() if p != UNIT}
    write(AUDIT / "retained.json", dict(adapters=len(retained), cases=sum(v["rust"] for v in retained.values()), replays=retained))
    write(AUDIT / "final-rust-replay.json", dict(passed=True, adapters=len(results), cases=sum(v["rust"] for v in results.values()), **pin))


def features():
    """Exercise complete core/Context tests and linting in all four backend configurations."""
    results = {}
    for name, flags in (("disabled", []), ("z3", ["--features", "z3"]), ("bitwuzla", ["--features", "bitwuzla"]), ("both", ["--all-features"])):
        for package in ("ferriton-synthesis-core", "ferriton-solver-core", "ferriton-arm-context-core"):
            args = ["-p", package, "--no-default-features", *flags, "--locked", "--offline"]
            run("cargo", "clippy", *args, "--all-targets", "--", "-D", "warnings", log="feature-"+name+"-"+package+"-clippy")
            run("cargo", "test", *args, log="feature-"+name+"-"+package+"-tests")
        results[name] = dict(passed=True)
        write(AUDIT / "features.json", results)
        print("Feature configuration " + name + " passed", flush=True)


def unit_check():
    """Require exact diff/gate and all cases in old/shadow/new/original override modes."""
    run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        value = json.loads(run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), value)
        assert value.get("passed") and (command != "diff" or not value["failed"]), value
    staged = Path(tempfile.mkdtemp(prefix="synthesis-shadow-", dir=ROOT / "target")) / "ferriton_synthesis_shadow.py"
    run("rust-anything", "shadow", UNIT, "--out", staged, log="shadow-generate")
    path = UNIT / "shadow" / staged.name
    path.parent.mkdir(exist_ok=True)
    shutil.copyfile(staged, path)
    sys.path[:0] = [str(path.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    results = {}
    for mode in ("old", "shadow", "new", "original-override"):
        switch = "RUST_ANYTHING_UNIT_FERRITON_SYNTHESIS"
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_synthesis_shadow", None)
        shadow = importlib.import_module("ferriton_synthesis_shadow")
        corpus = rows(UNIT / "cases.jsonl")
        for case in corpus: assert getattr(shadow, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert not shadow.stats["mismatches"]
        results[mode] = dict(cases=len(corpus), **shadow.stats)
        write(AUDIT / "shadows.json", results)
        print("Shadow " + mode + " passed", flush=True)


def report():
    """Validate every milestone receipt and fingerprint the completed production contract."""
    preserve()
    names = ("workspace", "features", "diff", "gate", "shadows", "retained", "final-rust-replay", "affected-gates", "bench", "measured-port-map", "native-probe", "coverage", "bench-workloads", "example", "timing")
    artifacts = {name: read(AUDIT / (name + ".json")) for name in names}
    count = len(rows(UNIT / "cases.jsonl"))
    assert artifacts["gate"]["passed"]
    assert artifacts["diff"]["total"] == artifacts["diff"]["passed"] == count and not artifacts["diff"]["failed"]
    assert all(v["passed"] for v in artifacts["workspace"].values())
    assert all(v["passed"] for v in artifacts["features"].values())
    assert set(artifacts["features"]) == {"disabled", "z3", "bitwuzla", "both"}
    assert all(v["mismatches"] == 0 and v["cases"] == count for v in artifacts["shadows"].values())
    assert all(v["passed"] for v in artifacts["affected-gates"].values())
    assert artifacts["final-rust-replay"]["cases"] == artifacts["retained"]["cases"] + count
    assert artifacts["retained"]["adapters"] == len(units()) - 1
    assert sum(v["cases"] for v in artifacts["bench"]) == count
    pin = replay_pin()
    assert all(artifacts["final-rust-replay"][k] == v for k, v in pin.items())
    assert len(artifacts["measured-port-map"]["ports"]) == len(units())
    assert not any(p.get("changed_upstream") for p in artifacts["measured-port-map"]["ports"])
    for phase in ("native", "features", "workspace", "unit", "bench", "map", "affected-gates", "replays"):
        phase_pin = read(AUDIT / "phase-pins" / (phase + ".json"))
        for name, wanted in phase_pin.items():
            if name == "rust/synthesis-unit/verify.py":
                assert digest(AUDIT / "verifier-history" / (wanted + ".py")) == wanted
            else: assert digest(ROOT / name) == wanted, (phase, name)
    for name in ("coverage", "bench-workloads"):
        assert artifacts[name]["passed"]
    assert artifacts["coverage"]["cases"] == count
    assert artifacts["native-probe"]["checks"] == 15
    assert artifacts["native-probe"]["executable_sha256"] == digest(ROOT / "target/synthesis-native/Release/synthesis_probe.exe")
    assert artifacts["example"]["passed"] and artifacts["example"]["architectures"] == 3
    assert artifacts["timing"]["passed"]
    for name, wanted in artifacts["timing"]["source_sha256"].items(): assert digest(ROOT / name) == wanted, name
    for name, wanted in artifacts["coverage"]["source_sha256"].items(): assert digest(ROOT / name) == wanted, name
    assert artifacts["bench-workloads"]["script_sha256"] == digest(AUDIT / "bench-workloads.py")
    assert artifacts["bench-workloads"]["recording_sha256"] == digest(UNIT / "cases.jsonl")
    assert artifacts["bench-workloads"]["artifact_sha256"] == digest(ROOT / "target/debug/ferriton_synthesis.dll")
    assert artifacts["bench-workloads"]["bridge_library_sha256"] == digest(UNIT / "python/ferriton_synthesis/_native.pyd")
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--all-features", "--edges", "normal", "--locked", "--offline", log="production-dependencies")
    assert not any(name in tree.lower() for name in ("pyo3", "ferriton-synthesis v", "triton-sys"))
    assert run("git", "-C", ROOT / "rust/oracle-native/triton-pinned", "status", "--porcelain", log="native-clean").strip() == ""
    documents = [ROOT / name for name in ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md", "rust/synthesis-plan.md", "rust/synthesis-unit/CHECKPOINT.md", "rust/research/synthesis-contracts.md")]
    write(AUDIT / "validation.json", dict(passed=True, module="Complete Synthesis", cases=count,
          source_sha256=source_pin(), document_sha256={p.relative_to(ROOT).as_posix(): digest(p) for p in documents},
          tool_sha256=digest(TOOL),
          production_dependency_closure_has_no_python_or_original=True, **artifacts))
    print(f"Validated {count} exact new cases and {artifacts['retained']['cases']} retained cases", flush=True)


def main():
    """Run isolated verification phases so loaded DLLs cannot interfere with later builds."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("features", "workspace", "unit", "bench", "map", "replays", "affected-gates", "native", "report"))
    parser.add_argument("--replay-unit")
    args = parser.parse_args()
    if args.replay_unit:
        print(json.dumps(replay_unit(args.replay_unit))); return
    preserve()
    pin = source_pin()
    helper, previous = helpers()
    if args.phase == "workspace":
        inherited(previous, "workspace")()
        output = run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "synthesis", "--locked", "--offline", log="example")
        assert len(output.strip().splitlines()) == 3
        write(AUDIT / "example.json", dict(passed=True, architectures=3, output=output))
    elif args.phase == "features": features()
    elif args.phase == "unit": unit_check()
    elif args.phase == "bench": write(AUDIT / "bench.json", json.loads(run("rust-anything", "bench", UNIT, "--json", log="bench")))
    elif args.phase == "map": inherited(module("synthesis_map", ROOT / "rust/symbolic-assignment-unit/verify.py"), "measured_map")(helper)
    elif args.phase == "replays": replays()
    elif args.phase == "affected-gates":
        inherited(previous, "affected_gates")(helper)
        gates = read(AUDIT / "affected-gates.json")
        solver = json.loads(run("rust-anything", "gate", ROOT / "rust/solver-unit", "--json", log="gate-retained-solver"))
        assert solver["passed"]
        gates["solver"] = solver
        write(AUDIT / "affected-gates.json", gates)
    elif args.phase == "native":
        probe = ROOT / "target/synthesis-native/Release/synthesis_probe.exe"
        path = str(ROOT / "target/solver-native/triton-z3/src/libtriton/Release") + os.pathsep + str(ROOT / "rust/oracle-native") + os.pathsep + os.environ["PATH"]
        value = json.loads(run(probe, log="native-probe", env={"PATH": path}))
        assert value["checks"] == 15
        value["executable_sha256"] = digest(probe)
        write(AUDIT / "native-probe.json", value)
    elif args.phase == "report": report()
    else:
        for phase in ("native", "features", "workspace", "unit", "bench", "map", "affected-gates", "replays", "report"):
            if phase == "report":
                for script in ("inventory", "bench-workloads", "timing"):
                    print(run(NEW_PYTHON, AUDIT / (script + ".py"), log=script), end="", flush=True)
            print(run(NEW_PYTHON, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)
    if args.phase and args.phase != "report":
        assert source_pin() == pin, "Source changed during " + args.phase
        archive = AUDIT / "verifier-history" / (digest(Path(__file__)) + ".py")
        archive.parent.mkdir(exist_ok=True)
        shutil.copyfile(__file__, archive)
        write(AUDIT / "phase-pins" / (args.phase + ".json"), pin)


if __name__ == "__main__":
    main()
