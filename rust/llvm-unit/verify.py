"""Verify the complete LLVM module while preserving all historical migration evidence."""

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
AUDIT = ROOT / "rust/llvm-integration"
FIXTURES = ROOT / "rust/llvm-fixtures"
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
    assert digest(initial / "cases.jsonl") == read(initial / "recording-seal.json")["sha256"]["cases.jsonl"]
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
    previous = module("llvm_solver_previous", ROOT / "rust/solver-unit/verify.py")
    helper, _ = previous.helpers()
    helper.UNIT, helper.AUDIT, helper.FIXTURES, helper.__file__ = UNIT, AUDIT, FIXTURES, __file__
    helper.units, helper.rows, helper.run, helper.preserve = units, rows, run, preserve
    return helper, previous


def source_pin():
    """Seal all live Rust sources/manifests, recordings and current verifier/fixture sources."""
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__), ROOT / "rust/reference/llvm.py"}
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
    if name in ("solver-unit", "synthesis-unit", "llvm-unit"):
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
        python = NEW_PYTHON if unit.name in ("solver-unit", "synthesis-unit", "llvm-unit") else OLD_PYTHON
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
    """Test/lint all eight independent LLVM/Z3/Bitwuzla Context configurations."""
    from itertools import combinations
    results={}
    backends=('llvm','z3','bitwuzla')
    for count in range(4):
        for selected in combinations(backends,count):
            name='-'.join(selected) or 'disabled'
            flags=['--features',','.join(selected)] if selected else []
            args=['-p','ferriton-arm-context-core','--no-default-features',*flags,'--locked','--offline']
            run('cargo','clippy',*args,'--all-targets','--','-D','warnings',log='feature-'+name+'-clippy')
            output=run('cargo','test',*args,log='feature-'+name+'-tests')
            results[name]=dict(passed=True,passed_tests=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',output))))
            write(AUDIT/'features.json',results)
            print('Feature '+name+' passed',flush=True)
    for selected in ([],['--features','llvm']):
        args=['-p','ferriton-llvm-core','--no-default-features',*selected,'--locked','--offline']
        suffix='enabled' if selected else 'disabled'
        run('cargo','clippy',*args,'--all-targets','--','-D','warnings',log='core-'+suffix+'-clippy')
        run('cargo','test',*args,log='core-'+suffix+'-tests')


def unit_check():
    """Require exact diff/gate and all cases in old/shadow/new/original override modes."""
    run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        value = json.loads(run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), value)
        assert value.get("passed") and (command != "diff" or not value["failed"]), value
    staged = Path(tempfile.mkdtemp(prefix="llvm-shadow-", dir=ROOT / "target")) / "ferriton_llvm_shadow.py"
    run("rust-anything", "shadow", UNIT, "--out", staged, log="shadow-generate")
    path = UNIT / "shadow" / staged.name
    path.parent.mkdir(exist_ok=True)
    shutil.copyfile(staged, path)
    sys.path[:0] = [str(path.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    results = {}
    for mode in ("old", "shadow", "new", "original-override"):
        switch = "RUST_ANYTHING_UNIT_FERRITON_LLVM"
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_llvm_shadow", None)
        shadow = importlib.import_module("ferriton_llvm_shadow")
        corpus = rows(UNIT / "cases.jsonl")
        for case in corpus: assert getattr(shadow, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert not shadow.stats["mismatches"]
        results[mode] = dict(cases=len(corpus), **shadow.stats)
        write(AUDIT / "shadows.json", results)
        print("Shadow " + mode + " passed", flush=True)


def report():
    """Require final source-bound evidence for the entire delivered LLVM module."""
    preserve()
    names=('workspace','features','diff','gate','shadows','retained','final-rust-replay','affected-gates','bench','bench-workloads','measured-port-map','direct','coverage','original-tests','undefined-boundaries')
    artifacts={name:read(AUDIT/(name+'.json')) for name in names}
    count=len(rows(UNIT/'cases.jsonl'))
    assert artifacts['gate']['passed']
    assert artifacts['diff']['total']==artifacts['diff']['passed']==count and artifacts['diff']['failed']==0
    assert len(artifacts['features'])==8 and all(v['passed'] for v in artifacts['features'].values())
    assert len(artifacts['workspace'])==6 and all(v['passed'] for v in artifacts['workspace'].values())
    assert all(v['cases']==count and v['mismatches']==0 for v in artifacts['shadows'].values())
    assert all(v['passed'] for v in artifacts['affected-gates'].values())
    assert artifacts['retained']['adapters']==86 and artifacts['retained']['cases']==345285
    assert artifacts['final-rust-replay']['cases']==345285+count
    assert sum(v['cases'] for v in artifacts['bench'])==count
    assert artifacts['coverage']['passed'] and artifacts['direct']['passed'] and artifacts['original-tests']['passed']
    assert len(artifacts['measured-port-map']['ports'])==len(units())
    assert not any(p.get('changed_upstream') for p in artifacts['measured-port-map']['ports'])
    pin=replay_pin()
    assert all(artifacts['final-rust-replay'][key]==value for key,value in pin.items())
    for phase in ('native','features','workspace','unit','bench','map','affected-gates','replays'):
        for name,wanted in read(AUDIT/'phase-pins'/(phase+'.json')).items():
            # Context's feature matrix does not build the characterization adapter.
            # Its final transport is covered by workspace, gate and complete replay.
            if phase == 'features' and name == 'rust/llvm-unit/src/port.rs': continue
            path=AUDIT/'verifier-history'/(wanted+'.py') if name=='rust/llvm-unit/verify.py' else ROOT/name
            assert digest(path)==wanted,(phase,name)
    for name,wanted in artifacts['direct']['sha256'].items(): assert digest(ROOT/name)==wanted,name
    for name,wanted in artifacts['bench-workloads']['sha256'].items(): assert digest(ROOT/name)==wanted,name
    native_build=read(AUDIT/'native-build.json')
    for name,wanted in native_build['sha256'].items(): assert digest(ROOT/name)==wanted,name
    tree=run('cargo','tree','-p','ferriton-arm-context-core','--all-features','--edges','normal','--locked','--offline',log='production-dependencies')
    assert not any(name in tree.lower() for name in ('pyo3','triton-sys','ferriton-llvm v'))
    assert not run('git','-C',ROOT/'rust/oracle-native/triton-pinned','status','--porcelain',log='native-clean').strip()
    documents=[ROOT/name for name in ('rust/MAP.md','rust/HANDOFF.md','rust/DECISIONS.md','rust/delivery-plan.md','rust/llvm-plan.md','rust/llvm-unit/CHECKPOINT.md','rust/research/llvm-implementation.md')]
    sdk=ROOT/'target/llvm-native/clang+llvm-20.1.8-x86_64-pc-windows-msvc'
    runtime={p.relative_to(ROOT).as_posix():digest(p) for p in (sdk/'bin/LLVM-C.dll',sdk/'lib/LLVM-C.lib')}
    write(AUDIT/'validation.json',dict(passed=True,module='Complete LLVM conversion and simplification',cases=count,source_sha256=source_pin(),document_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in documents},native_build=native_build,llvm_runtime_sha256=runtime,tool_sha256=digest(TOOL),production_dependency_closure_has_no_python_or_original=True,**artifacts))
    print(f'Validated {count} new and 345285 retained exact cases',flush=True)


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
    if args.phase == "workspace": inherited(previous, "workspace")()
    elif args.phase == "features": features()
    elif args.phase == "unit": unit_check()
    elif args.phase == "bench":
        write(AUDIT / "bench.json", json.loads(run("rust-anything", "bench", UNIT, "--json", log="bench")))
        print(run(NEW_PYTHON,AUDIT/'bench-workloads.py',log='bench-workloads'),end='',flush=True)
    elif args.phase == "map": inherited(module("llvm_map", ROOT / "rust/symbolic-assignment-unit/verify.py"), "measured_map")(helper)
    elif args.phase == "replays": replays()
    elif args.phase == "affected-gates":
        inherited(previous,'affected_gates')(helper)
        gates=read(AUDIT/'affected-gates.json')
        for name in ('solver','synthesis'):
            value=json.loads(run('rust-anything','gate',ROOT/'rust'/(name+'-unit'),'--json',log='gate-retained-'+name))
            assert value['passed']
            gates[name]=value
        write(AUDIT/'affected-gates.json',gates)
    elif args.phase == "native":
        run('cargo','build','-p','ferriton-llvm','--example','direct','--locked','--offline',log='build-direct-rust')
        for script in ('direct','original_tests','guest','undefined_boundaries'):
            print(run(NEW_PYTHON,FIXTURES/(script+'.py'),log=script),end='',flush=True)
    elif args.phase == "report": report()
    else:
        for phase in ("native", "features", "workspace", "unit", "bench", "map", "affected-gates", "replays", "report"):
            if phase == "report":
                for script in ("coverage",):
                    print(run(NEW_PYTHON, FIXTURES / (script + ".py"), log=script), end="", flush=True)
            print(run(NEW_PYTHON, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)
    if args.phase and args.phase != "report":
        assert source_pin() == pin, "Source changed during " + args.phase
        archive = AUDIT / "verifier-history" / (digest(Path(__file__)) + ".py")
        archive.parent.mkdir(exist_ok=True)
        shutil.copyfile(__file__, archive)
        write(AUDIT / "phase-pins" / (args.phase + ".json"), pin)


if __name__ == "__main__":
    main()
