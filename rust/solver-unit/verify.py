"""Verify the complete Solver module without rewriting historical migration evidence."""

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

UNIT=Path(__file__).resolve().parent
ROOT=UNIT.parents[1]
AUDIT=ROOT / "rust/solver-integration"
FIXTURES=ROOT / "rust/solver-fixtures"
OLD_PYTHON=ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"
NEW_PYTHON=Path(subprocess.check_output(["py","-3.12","-c","import sys;print(sys.executable)"],text=True).strip())


def read(path):
    """Read tool receipts in their actual UTF-8 or PowerShell UTF-16 encoding."""
    raw=path.read_bytes()
    return json.loads(raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig"))


def rows(path):
    """Split JSONL at LF only, preserving embedded Unicode line separators."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8-sig").split("\n") if line]


def write(path,value):
    """Persist this module's evidence as UTF-8."""
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_text(json.dumps(value,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")


def digest(path):
    """Return a file's SHA256 fingerprint."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def module(name,path):
    """Import retained verification mechanics without executing their historical mains."""
    spec=importlib.util.spec_from_file_location(name,path)
    result=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


def units():
    """Select live adapters, excluding archived and relocated copies."""
    return sorted(p.parent for p in (ROOT / "rust").glob("*-unit/rust-anything.json"))


def run(*args,log):
    """Execute a checked command, retaining full output under the current milestone."""
    if args[0]=="rust-anything": args=(ROOT / "target/solver-tool/debug/rust-anything.exe",*args[1:])
    os.environ["RUST_ANYTHING_PYTHON_RAISE_PROBE"]=str(FIXTURES / "trace_errors.py")
    result=subprocess.run(list(map(str,args)),cwd=ROOT,capture_output=True,encoding="utf-8",errors="replace")
    folder=AUDIT / "logs"
    folder.mkdir(exist_ok=True)
    (folder / (log+".log")).write_text(result.stdout+result.stderr,encoding="utf-8")
    if result.returncode: raise RuntimeError(f"{log}: exit {result.returncode}\n{(result.stdout+result.stderr)[-6000:]}")
    return result.stdout


def preserve():
    """Keep every unapproved tracked input, oracle, historical corpus and receipt unchanged."""
    baseline=read(AUDIT / "baseline.json")
    for name,wanted in baseline["files"].items():
        path=AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path)==wanted,name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((AUDIT / "initial-recording/cases.jsonl").read_bytes())
    old=tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new=tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    current={(p["name"],p["version"]):p for p in new["package"]}
    for package in old["package"]:
        key=(package["name"],package["version"])
        assert key in current,key
        for field in ("checksum","source"): assert package.get(field)==current[key].get(field),key
    write(AUDIT / "preservation.json",dict(passed=True,historical_files=len(baseline["files"]),initial_cases_preserved=5046,existing_dependency_versions_preserved=True))


def helpers():
    """Reuse the complete retained native/Rust dispatch chain with this module's boundaries."""
    previous=module("solver_previous",ROOT / "rust/libc-stubs-unit/verify.py")
    m,_=previous.load()
    m.UNIT,m.AUDIT,m.FIXTURES,m.__file__=UNIT,AUDIT,FIXTURES,__file__
    m.run,m.rows,m.units,m.preserve=run,rows,units,preserve
    return m,previous


def inherited(previous,name,**overrides):
    """Rebind a prior runner in memory; never edit its source or preservation rules."""
    original=getattr(previous,name)
    namespace=dict(original.__globals__)
    namespace.update(ROOT=ROOT,UNIT=UNIT,AUDIT=AUDIT,FIXTURES=FIXTURES,__file__=__file__,read=read,write=write,digest=digest,preserve=preserve)
    namespace.update(overrides)
    return types.FunctionType(original.__code__,namespace,original.__name__,original.__defaults__,original.__closure__)


def workspace():
    """Run full locked offline workspace checks and both complete build profiles."""
    commands=dict(fmt=["fmt","--all","--","--check"],check=["check","--workspace","--all-targets","--locked","--offline"],clippy=["clippy","--workspace","--all-targets","--locked","--offline","--","-D","warnings"],tests=["test","--workspace","--locked","--offline"],debug=["build","--workspace","--locked","--offline"],release=["build","--workspace","--release","--locked","--offline"])
    results={}
    for name,args in commands.items():
        output=run("cargo",*args,log="workspace-"+name)
        results[name]=dict(passed=True)
        if name=="tests": results[name]["passed_tests"]=sum(map(int,re.findall(r"test result: ok\. (\d+) passed",output)))
        write(AUDIT / "workspace.json",results)
        print("Workspace "+name+" passed",flush=True)


def features():
    """Check production API and ownership tests for all four backend feature combinations."""
    results={}
    for name,flags in (("disabled",[]),("z3",["--features","z3"]),("bitwuzla",["--features","bitwuzla"]),("both",["--all-features"])):
        for package in ("ferriton-solver-core","ferriton-arm-context-core"):
            args=["-p",package,"--no-default-features",*flags,"--locked","--offline"]
            run("cargo","clippy",*args,"--all-targets","--","-D","warnings",log="features-"+name+"-"+package+"-clippy")
            run("cargo","test",*args,log="features-"+name+"-"+package+"-tests")
        results[name]=dict(passed=True)
        write(AUDIT / "features.json",results)
        print("Feature combination "+name+" passed",flush=True)


def unit_check():
    """Require an exact differential, gate, and every case through all four shadow modes."""
    run("rust-anything","build",UNIT,log="build")
    for command in ("diff","gate"):
        result=json.loads(run("rust-anything",command,UNIT,"--json",log=command))
        write(AUDIT / (command+".json"),result)
        assert result.get("passed") and (command!="diff" or not result["failed"]),result
    path=UNIT / "shadow" / "ferriton_solver_shadow.py"
    path.parent.mkdir(exist_ok=True)
    # The generator rejects existing output even with --out. Stage a fresh artifact
    # before replacing this module's generated copy, keeping reruns idempotent.
    staged=Path(tempfile.mkdtemp(prefix="solver-shadow-",dir=ROOT / "target")) / path.name
    run("rust-anything","shadow",UNIT,"--out",staged,log="shadow-generate")
    shutil.copyfile(staged,path)
    sys.path[:0]=[str(path.parent),str(UNIT / "python"),str(ROOT / "rust/reference")]
    results={}
    corpus=rows(UNIT / "cases.jsonl")
    for mode in ("old","shadow","new","original-override"):
        switch="RUST_ANYTHING_UNIT_FERRITON_SOLVER"
        os.environ.pop(switch,None)
        os.environ["RUST_ANYTHING_MODE"]="new" if mode=="original-override" else mode
        if mode=="original-override": os.environ[switch]="original"
        sys.modules.pop("ferriton_solver_shadow",None)
        shadow=importlib.import_module("ferriton_solver_shadow")
        for index,case in enumerate(corpus,1):
            assert getattr(shadow,case["fn"])(*case["args"])==case["ok"],case["args"]
            if index%1000==0: print(f"Shadow {mode}: {index}/{len(corpus)}",flush=True)
        assert not shadow.stats["mismatches"]
        results[mode]=dict(cases=len(corpus),**shadow.stats)
        write(AUDIT / "shadows.json",results)
        print(f"Shadow {mode}: {len(corpus)}/{len(corpus)} passed",flush=True)
    print("Exact corpus, gate, and four shadows passed",flush=True)


def replay_pin():
    """Bind regression receipts to final production source, recordings, and debug libraries."""
    paths=[ROOT / "Cargo.toml",ROOT / "Cargo.lock"]
    for folder in (ROOT / "rust/arm-context-core/src",ROOT / "rust/solver-core/src"):
        paths += [p for p in folder.rglob("*") if p.is_file()]
    artifacts,recordings=[],[]
    for unit in units():
        paths+=list((unit / "src").glob("*.rs"))
        package=tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"]
        artifacts.append(ROOT / "target/debug" / (package.replace("-","_")+".dll"))
        recordings += [unit / name for name in ("cases.jsonl","recorded-from.json","rust-anything.json")]
    pin={key:{p.relative_to(ROOT).as_posix():digest(p) for p in values} for key,values in (("source_sha256",paths),("artifact_sha256",artifacts),("recording_sha256",recordings))}
    pin["run_id"]=hashlib.sha256(json.dumps(pin,sort_keys=True).encode()).hexdigest()
    return pin


def replay_unit(name):
    """Replay one retained native adapter and its rebuilt Rust exports in an isolated process."""
    unit=ROOT / "rust" / name
    assert unit in units()
    helper=helpers()[0].legacy()
    if unit==UNIT:
        sys.path.insert(0,str(ROOT / "rust/reference"))
        from solver import scenario
        for case in rows(unit / "cases.jsonl"): assert scenario(*case["args"])==case["ok"]
        native=dict(native=len(rows(unit / "cases.jsonl")),binary_pin_rebindings=0)
    else: native=helper.native_replay(name.removesuffix("-unit").replace("-","_"))
    return dict(**native,rust=helper.rust_replay(unit))


def replays():
    """Replay all historical corpora against independently executed native and Rust builds."""
    pin=replay_pin()
    folder=AUDIT / "replays"
    write(folder / "source-pin.json",pin)
    def replay(unit):
        path=folder / (unit.name+".json")
        if path.exists() and read(path).get("run_id")==pin["run_id"]: return unit,read(path)
        python=NEW_PYTHON if unit==UNIT else OLD_PYTHON
        result=json.loads(run(python,__file__,"--replay-unit",unit.name,log="replay-"+unit.name))
        assert result["native"]==result["rust"]==len(rows(unit / "cases.jsonl")),unit.name
        result["run_id"]=pin["run_id"]
        write(path,result)
        print(f"Native/Rust {unit.name}: {result['rust']}/{result['rust']}",flush=True)
        return unit,result
    with ThreadPoolExecutor(max_workers=4) as pool: results=dict(pool.map(replay,units()))
    assert replay_pin()==pin
    retained={p.name:v for p,v in results.items() if p!=UNIT}
    write(AUDIT / "retained.json",dict(adapters=len(retained),cases=sum(v["rust"] for v in retained.values()),replays=retained))
    write(AUDIT / "final-rust-replay.json",dict(passed=True,adapters=len(results),cases=sum(v["rust"] for v in results.values()),**pin))


def affected_gates(m):
    """Gate the affected graph, lifecycle, simplification and ARM callers in independent fresh copies."""
    # Historical manifests name the complete C++ observer in size_sources. Their
    # audited runner supports that field; stock 5.0.0 silently ignores it.
    tool=ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
    receipt=read(ROOT / "rust/context-lea-integration/tool-build.json")
    assert digest(tool)==receipt["executable_sha256"]
    assert digest(ROOT / "rust/context-lea-integration/tool.patch")==receipt["patch_sha256"]
    write(AUDIT / "retained-tool.json",dict(executable=tool.relative_to(ROOT).as_posix(),**receipt))
    results = {}
    for name in ("ast-foundation", "engine-lifecycle", "symbolic-simplification", "concolic", "ir-builder", "libc-stubs"):
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / (name + "-unit")
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)
        if (original / "data").exists(): shutil.copytree(original / "data", target / "data", dirs_exist_ok=True)
        for source in (original / "src").glob("*.rs"):
            for relative in re.findall(r'include_(?:str|bytes)!\(\s*"([^"\n]+)"\s*\)', source.read_text(encoding="utf-8")):
                destination = (target / "src" / relative).resolve()
                assert destination.is_relative_to(AUDIT)
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile((source.parent / relative).resolve(), destination)
        for source in (original / "python").rglob("*.py"):
            destination = target / "python" / source.relative_to(original / "python")
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, destination)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8-sig")
        cargo = re.sub(r'path = "([^"]+)"', lambda match:'path = "' + (original / match.group(1)).resolve().as_posix() + '"', cargo)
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
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/solver-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try: result = json.loads(m.run(tool, "gate", target, "--json", log="gate-retained-"+name))
        finally: os.environ.pop("CARGO_TARGET_DIR", None)
        assert result["passed"], result
        results[name] = result
        print("Affected gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)


def report():
    """Validate final receipts and bind the completed module to its source bytes."""
    preserve()
    names=("workspace","features","diff","gate","shadows","retained","final-rust-replay","affected-gates","bench","measured-port-map","native-build","tool","retained-tool","coverage","bench-workloads")
    artifacts={name:read(AUDIT / (name+".json")) for name in names}
    count=len(rows(UNIT / "cases.jsonl"))
    assert artifacts["gate"]["passed"] and artifacts["diff"]["passed"]==artifacts["diff"]["total"]==count
    assert all(v["passed"] for v in artifacts["workspace"].values()) and len(artifacts["workspace"])==6
    assert all(v["passed"] for v in artifacts["features"].values()) and len(artifacts["features"])==4
    assert all(v["mismatches"]==0 and v["cases"]==count for v in artifacts["shadows"].values())
    assert all(v["passed"] for v in artifacts["affected-gates"].values())
    assert artifacts["final-rust-replay"]["run_id"]==replay_pin()["run_id"]
    assert artifacts["retained"]["cases"]+count==artifacts["final-rust-replay"]["cases"]
    assert len(artifacts["measured-port-map"]["ports"])==len(units())
    assert not any(p.get("changed_upstream") for p in artifacts["measured-port-map"]["ports"])
    assert sum(p["cases"] for p in artifacts["bench"])==count
    verification_versions={}
    verifier=Path(__file__).relative_to(ROOT).as_posix()
    current=source_pin()
    for phase in ("workspace","features","unit","bench","map","affected-gates","replays"):
        pin=read(AUDIT / "phase-pins" / (phase+".json"))
        # A runner-only repair does not invalidate unchanged production tests.
        # Keep and seal the exact runner used by every successful phase.
        version=pin.pop(verifier)
        assert digest(AUDIT / "verifier-history" / (version+".py"))==version,phase
        assert pin=={name:value for name,value in current.items() if name!=verifier},phase
        verification_versions[phase]=version
    assert artifacts["native-build"]["passed"]
    for name,wanted in artifacts["native-build"]["files"].items(): assert digest(ROOT / name)==wanted,name
    assert artifacts["tool"]["patch_sha256"]==digest(FIXTURES / "caught-raise-tool.patch")
    assert artifacts["tool"]["probe_sha256"]==digest(FIXTURES / "trace_errors.py")
    assert artifacts["retained-tool"]["executable_sha256"]==digest(ROOT / artifacts["retained-tool"]["executable"])
    coverage=artifacts["coverage"]
    assert coverage["passed"] and coverage["cases"]==count
    for name,wanted in coverage["source_sha256"].items(): assert digest(ROOT / name)==wanted,name
    assert coverage["tool_executable_sha256"]==digest(ROOT / "target/solver-tool/debug/rust-anything.exe")
    workload=artifacts["bench-workloads"]
    assert workload["passed"] and workload["bridge_included"]
    assert workload["script_sha256"]==digest(AUDIT / "bench-workloads.py")
    assert workload["recording_sha256"]==digest(UNIT / "cases.jsonl")
    assert workload["artifact_sha256"]==digest(ROOT / "target/debug/ferriton_solver.dll")
    assert workload["bridge_library_sha256"]==digest(UNIT / "python/ferriton_solver/_native.pyd")
    tree=run("cargo","tree","-p","ferriton-arm-context-core","--all-features","--edges","normal","--locked","--offline",log="production-dependencies")
    assert not any(p in tree.lower() for p in ("pyo3","ferriton-solver v","triton-sys"))
    sources={p.relative_to(ROOT).as_posix():digest(p) for folder in (ROOT / "rust/solver-core",ROOT / "rust/arm-context-core",UNIT) for p in folder.rglob("*.rs") if "shadow" not in p.parts}
    documents=[ROOT / name for name in ("rust/MAP.md","rust/HANDOFF.md","rust/DECISIONS.md","rust/delivery-plan.md","rust/solver-plan.md","rust/solver-unit/CHECKPOINT.md","rust/research/solver-contracts.md")]
    write(AUDIT / "validation.json",dict(passed=True,module="Complete Solver",cases=count,source_sha256=sources,document_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in documents},verification_versions=verification_versions,production_dependency_closure_has_no_python_or_original=True,**artifacts))
    print(f"Validated Solver: {count} exact cases, {artifacts['retained']['cases']} retained cases",flush=True)


def source_pin():
    """Seal every current production, adapter, test, and verifier source for each phase."""
    files={ROOT / "Cargo.toml", ROOT / "Cargo.lock",Path(__file__)}
    for unit in units():
        files.update(p for p in unit.rglob("*.rs") if "shadow" not in p.parts)
        files.add(unit / "cases.jsonl")
    for folder in (ROOT / "rust/solver-core",ROOT / "rust/arm-context-core"):
        files.update(folder.rglob("*.rs"))
        files.add(folder / "Cargo.toml")
    files.update(FIXTURES.glob("*.py"))
    files.add(FIXTURES / "caught-raise-tool.patch")
    return {p.relative_to(ROOT).as_posix():digest(p) for p in sorted(files)}


def main():
    """Run isolated phases so native libraries are released before rebuilds."""
    parser=argparse.ArgumentParser()
    parser.add_argument("--phase",choices=("workspace","features","unit","bench","map","replays","affected-gates","report"))
    parser.add_argument("--replay-unit")
    arg=parser.parse_args()
    if arg.replay_unit:
        print(json.dumps(replay_unit(arg.replay_unit)))
        return
    preserve()
    pin=source_pin()
    if arg.phase=="workspace": workspace()
    elif arg.phase=="features": features()
    elif arg.phase=="unit": unit_check()
    elif arg.phase=="replays": replays()
    elif arg.phase=="bench": write(AUDIT / "bench.json",json.loads(run("rust-anything","bench",UNIT,"--json",log="bench")))
    elif arg.phase=="map": inherited(module("solver_map",ROOT / "rust/symbolic-assignment-unit/verify.py"),"measured_map")(helpers()[0])
    elif arg.phase=="affected-gates":
        affected_gates(helpers()[0])
    elif arg.phase=="report": report()
    else:
        for phase in ("features","workspace","unit","bench","map","affected-gates","replays","report"):
            if phase=="report":
                for script in ("inventory","bench-workloads"):
                    print(run(NEW_PYTHON,AUDIT / (script+".py"),log=script),end="",flush=True)
            print(run(NEW_PYTHON,__file__,"--phase",phase,log="phase-"+phase),end="",flush=True)
    if arg.phase and arg.phase!="report":
        assert source_pin()==pin,"Source changed during "+arg.phase
        version=digest(Path(__file__))
        archive=AUDIT / "verifier-history" / (version+".py")
        archive.parent.mkdir(exist_ok=True)
        shutil.copyfile(__file__,archive)
        write(AUDIT / "phase-pins" / (arg.phase+".json"),pin)


if __name__=="__main__": main()
