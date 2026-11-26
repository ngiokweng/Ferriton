"""Validate Explicit concrete callbacks and lazy inputs, preserving historical evidence."""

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
AUDIT = ROOT / "rust/explicit-callback-integration"
FIXTURES = ROOT / "rust/explicit-callback-fixtures"


def read(path):
    """Read a receipt with the UTF-8 or UTF-16 encoding emitted by the local tools."""
    raw = path.read_bytes()
    return json.loads(raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig"))


def write(path, value):
    """Write this capability's evidence as deterministic UTF-8."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Fingerprint exact file bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def module(name, path):
    """Load retained verification mechanics without editing the historical file."""
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


def inherited(previous, name, **overrides):
    """Reuse code with copied globals under the current evidence boundary."""
    original = getattr(previous, name)
    namespace = dict(original.__globals__)
    namespace.update(ROOT=ROOT, UNIT=UNIT, AUDIT=AUDIT, FIXTURES=FIXTURES, __file__=__file__, read=read, write=write, digest=digest, preserve=preserve)
    namespace.update(overrides)
    return types.FunctionType(original.__code__, namespace, original.__name__, original.__defaults__, original.__closure__)


def load():
    """Extend the established multi-export native runner with this new adapter."""
    previous = module("state_previous", ROOT / "rust/memory-image-unit/verify.py")
    m, _ = previous.load()
    m.UNIT, m.AUDIT, m.FIXTURES = UNIT, AUDIT, FIXTURES
    m.__file__, m.preserve = __file__, preserve
    original = m.legacy
    def legacy():
        """Dispatch this capability to its independently sealed native reference."""
        helper = original()
        native = helper.native_replay
        def native_replay(name):
            """Replay the original, never a Rust result cache."""
            if name != "explicit_callback": return native(name)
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
    """Check prior artifacts, pinned sources, sealed recordings and generated bindings."""
    baseline=read(AUDIT / "baseline.json")
    for name,wanted in baseline["files"].items():
        path=AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path)==wanted,name
    for name,wanted in read(FIXTURES / "recording-seal.json")["sha256"].items():assert digest(ROOT / name)==wanted,name
    for name,wanted in read(FIXTURES / "generated-bindings-seal.json").items():assert digest(ROOT / name)==wanted,name
    for name,wanted in read(ROOT / "rust/source-lock.json").items():assert digest(ROOT / "rust/oracle-native/triton-pinned" / name)==wanted,name
    for name,wanted in read(ROOT / "rust/memory-image-integration/validation.json")["source_sha256"].items():
        path=AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path)==wanted,name
    old=tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new=tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added=[p for p in new["package"] if p not in old["package"]]
    assert len(added)==1 and added[0]["name"]=="ferriton-explicit-callback",added
    new["package"].remove(added[0])
    assert old==new
    write(AUDIT / "preservation.json",dict(passed=True,historical_artifacts=len(baseline["files"]),before_images=len(baseline["approved"]),native_pins_unchanged=True,recordings_bindings_receipts_unchanged=True,only_new_verification_package_in_lockfile=True))


def unit_check(m):
    """Build, diff, gate and exercise each generated shadow mode against every case."""
    m.run("rust-anything", "build", UNIT, log="build")
    for command in ("diff","gate"):
        result=json.loads(m.run("rust-anything",command,UNIT,"--json",log=command))
        write(AUDIT / (command+".json"),result)
        assert result["passed"] and (command!="diff" or not result["failed"]),result
    path=UNIT / "shadow" / digest(UNIT / "rust-anything.json")[:16] / "ferriton_explicit_callback_shadow.py"
    path.parent.mkdir(parents=True,exist_ok=True)
    if path.exists() and b"\0" in path.read_bytes():
        interrupted=AUDIT / "interrupted-shadow.py.bin"
        shutil.copyfile(path,interrupted)
        path.unlink()
    if not path.exists():m.run("rust-anything","shadow",UNIT,"--out",path,log="shadow-generate")
    sys.path[:0]=[str(path.parent),str(UNIT / "python"),str(ROOT / "rust/reference")]
    cases,results=m.rows(UNIT / "cases.jsonl"),{}
    switch="RUST_ANYTHING_UNIT_FERRITON_EXPLICIT_CALLBACK"
    for mode in ("old","shadow","new","original-override"):
        os.environ.pop(switch,None)
        os.environ["RUST_ANYTHING_MODE"]="new" if mode=="original-override" else mode
        if mode=="original-override":os.environ[switch]="original"
        sys.modules.pop("ferriton_explicit_callback_shadow",None)
        shadow=importlib.import_module("ferriton_explicit_callback_shadow")
        for case in cases: assert getattr(shadow,case["fn"])(*case["args"])==case["ok"],case["args"]
        assert shadow.stats["mismatches"]==0
        results[mode]=dict(cases=len(cases),**shadow.stats)
    write(AUDIT / "shadows.json",results)
    print(f"Unit: {len(cases)} exact, gate and four shadows passed",flush=True)


def models(m):
    """Check native guards, retained state and arithmetic without using the Rust port."""
    seal = read(FIXTURES / "recording-seal.json")
    cases = m.rows(UNIT / "cases.jsonl")
    assert len(cases) == seal["cases"] and seal["native_repeats"] >= 2
    combinations, checks, programs = set(), 0, 0
    polymorphism = "Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism."
    for case in cases:
        result = json.loads(case["ok"])
        if result == "invalid request": continue
        arg = json.loads(case["args"][0])
        combinations.add(tuple(arg[k] for k in ("arch", "operand", "kind", "hook", "state", "entry")))
        assert set(result) == {"outputs", "events"}
        outputs = dict(result["outputs"])
        assert outputs["after-clear"] is None
        checks += 2
        if arg["hook"] == 0 and not arg["entry"]:
            assert outputs["first"] is None and outputs["second"] is None
            # Donor events can still be observed through the ordinary reads below.
            assert all(event[0].startswith("donor-") for event in result["events"])
            checks += 2
        if arg["operand"] < 4:
            valid_kind = 0 if arg["operand"] < 2 else 1
            if arg["kind"] != valid_kind and (arg["hook"] or arg["entry"]):
                assert outputs["first"] == outputs["second"] == {"error": polymorphism}
                checks += 1
            if arg["hook"] == 4 and arg["kind"] == valid_kind:
                # This observer catches the native C++ wrapper before Python restores
                # the saved callback exception; preserve the actual boundary text.
                assert outputs["first"] == {"error": "exception info is stored in python state"}
                assert outputs["second"] is None
                checks += 2
        if arg["arch"] and arg["hook"] != 3:
            copied = arg["state"] == 2
            assert outputs["physical"] == ["11" if copied else "0", "4096", "13" if copied else "0"]
            if arg["state"] != 1:
                assert outputs["symbolic"] == [not copied, not copied]
                checks += 1
            checks += 1
        if arg["hook"] != 3:
            address = 0x1008 if arg["operand"] == 1 else 0x1000
            assert outputs["memory"][0] == str(address)
            if arg["operand"] == 1:
                assert outputs["memory"][1][1] == str(address)
                checks += 1
            checks += 1
        if "program" in outputs:
            programs += 1
            physical = outputs["physical"]
            width = 64 if arg["arch"] == 1 else 32
            expected = (int(physical[0]) + int(physical[2])) % (1 << width)
            assert outputs["program"] == [[0, 0, 0], str(expected), str(expected)]
            if arg["hook"] == 3:
                assert expected == 42
                checks += 1
            checks += 1
    assert len(combinations) == seal["combinations"] == 4200
    assert programs == 420
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "lazy_inputs", "--locked", "--offline", log="public-example")
    assert output.count("result=42") == 3, output
    test_source = (ROOT / "rust/arm-context-core/tests/explicit_callbacks.rs").read_text(encoding="utf-8")
    write(AUDIT / "coverage.json", dict(passed=True, native_cases=len(cases), native_combinations=len(combinations), independent_checks=checks, native_execution_workloads=programs, native_repeats=seal["native_repeats"], public_example=True, execution_workloads=3, public_tests=test_source.count("#[test]")))


def affected_gates(m):
    """Gate the changed CPUs and callback/analysis consumers in fresh verification copies."""
    names=("context-callback","context-lea","concrete-state","concretization-controls","engine-lifecycle")
    results={}
    for name in names:
        original=ROOT / "rust" / (name+"-unit")
        target=AUDIT / "gated" / (name+"-unit")
        target.mkdir(parents=True,exist_ok=True)
        for filename in ("Cargo.toml","build.rs","rust-anything.json","recorded-from.json","cases.jsonl"):shutil.copyfile(original / filename,target / filename)
        shutil.copytree(original / "src",target / "src",dirs_exist_ok=True)
        if (original / "data").exists():shutil.copytree(original / "data",target / "data",dirs_exist_ok=True)
        for source in (original / "src").glob("*.rs"):
            for relative in re.findall(r'include_(?:str|bytes)!\(\s*"([^"\n]+)"\s*\)',source.read_text(encoding="utf-8")):
                destination=(target / "src" / relative).resolve()
                assert destination.is_relative_to(AUDIT)
                destination.parent.mkdir(parents=True,exist_ok=True)
                shutil.copyfile((source.parent / relative).resolve(),destination)
        for path in (original / "python").rglob("*.py"):
            destination=target / "python" / path.relative_to(original / "python")
            destination.parent.mkdir(parents=True,exist_ok=True)
            shutil.copyfile(path,destination)
        cargo=(target / "Cargo.toml").read_text(encoding="utf-8-sig")
        cargo=re.sub(r'path = "([^"]+)"',lambda match:'path = "'+(original / match.group(1)).resolve().as_posix()+'"',cargo)
        cargo+='\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "'+(ROOT / "rust/vendor/capstone").as_posix()+'" }\n'
        (target / "Cargo.toml").write_text(cargo,encoding="utf-8")
        shutil.copyfile(ROOT / "Cargo.lock",target / "Cargo.lock")
        manifest=read(target / "rust-anything.json")
        if "size_sources" in manifest:manifest["size_sources"]=[str((original / path).resolve()) for path in manifest["size_sources"]]
        write(target / "rust-anything.json",manifest)
        fixture=ROOT / "rust" / (name+"-fixtures/programs.json")
        if fixture.exists():
            destination=AUDIT / "gated" / (name+"-fixtures/programs.json")
            destination.parent.mkdir(exist_ok=True)
            shutil.copyfile(fixture,destination)
        os.environ["CARGO_TARGET_DIR"]=str(ROOT / "target/explicit-callback-gates")
        os.environ["CARGO_NET_OFFLINE"]="true"
        try:result=json.loads(m.run("rust-anything","gate",target,"--json",log="gate-retained-"+name))
        finally:os.environ.pop("CARGO_TARGET_DIR",None)
        assert result["passed"],result
        results[name]=result
        print("Affected gate "+name+" passed",flush=True)
    write(AUDIT / "affected-gates.json",results)


def report(m):
    """Bind the integration milestone to final unchanged source, binaries and recordings."""
    preserve()
    artifacts={name:read(AUDIT / (name+".json")) for name in ("diff","gate","workspace","retained","final-rust-replay","shadows","affected-gates","coverage","measured-port-map","bench")}
    count=len(m.rows(UNIT / "cases.jsonl"))
    assert artifacts["diff"]["total"]==artifacts["diff"]["passed"]==count and artifacts["gate"]["passed"]
    assert all(v["passed"] for v in artifacts["workspace"].values())
    final=artifacts["final-rust-replay"]
    assert final["passed"] and final["cases"]==artifacts["retained"]["cases"]+count
    for field in ("source_sha256","artifact_sha256","recording_sha256"):
        for name,wanted in final[field].items():assert digest(ROOT / name)==wanted,name
    assert all(v["mismatches"]==0 and v["cases"]==count for v in artifacts["shadows"].values())
    assert all(v["passed"] for v in artifacts["affected-gates"].values()) and artifacts["coverage"]["passed"]
    assert len(artifacts["measured-port-map"]["ports"])==len(m.units())
    assert not any(row.get("changed_upstream") for row in artifacts["measured-port-map"]["ports"])
    assert sum(row["cases"] for row in artifacts["bench"])==count
    dependencies=m.run("cargo","tree","-p","ferriton-arm-context-core","--edges","normal","--locked","--offline",log="production-dependencies")
    assert not any(name in dependencies.lower() for name in ("pyo3","ferriton-explicit-callback","triton-sys"))
    native=ROOT / "rust/oracle-native/triton-pinned"
    assert m.run("git","-C",native,"rev-parse","HEAD",log="native-revision").strip()=="0ff0315021c416995e169334b25eb84f818caaeb"
    assert not m.run("git","-C",native,"status","--porcelain",log="native-clean").strip()
    paths=[ROOT / name for name in ("Cargo.toml","Cargo.lock","rust/arm-context-core/tests/explicit_callbacks.rs","rust/arm-context-core/examples/lazy_inputs.rs","rust/research/explicit-callback-contracts.md")]
    paths+=list((ROOT / "rust/arm-context-core/src").glob("*.rs"))+list((UNIT / "src").glob("*.rs"))+[UNIT / "verify.py"]
    write(AUDIT / "validation.json",dict(passed=True,capability="ARM Explicit concrete callbacks and lazy inputs",cases=count,**artifacts,production_dependency_closure_has_no_python_or_original=True,source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in paths},native_recording=read(FIXTURES / "recording-seal.json")))
    print(f"Validated {count} new cases and {final['cases']} final replay cases",flush=True)


def main():
    """Run phases in separate processes so loaded DLLs cannot block rebuilding."""
    parser=argparse.ArgumentParser()
    parser.add_argument("--phase",choices=("workspace","unit","bench","map","affected-gates","models","replays","report"))
    parser.add_argument("--replay-unit")
    arg=parser.parse_args()
    m,previous=load()
    if arg.replay_unit:
        unit=ROOT / "rust" / arg.replay_unit
        assert unit in m.units()
        native=m.legacy().native_replay(unit.name.removesuffix("-unit").replace("-","_"))
        print(json.dumps(dict(**native,rust=m.legacy().rust_replay(unit))))
        return
    preserve()
    if arg.phase=="workspace":m.workspace()
    elif arg.phase=="unit":unit_check(m)
    elif arg.phase=="models":models(m)
    elif arg.phase=="affected-gates":affected_gates(m)
    elif arg.phase=="report":report(m)
    elif arg.phase=="bench":write(AUDIT / "bench.json",json.loads(m.run("rust-anything","bench",UNIT,"--json",log="bench")))
    elif arg.phase=="map":inherited(module("info_map",ROOT / "rust/symbolic-assignment-unit/verify.py"),"measured_map")(m)
    elif arg.phase=="replays":
        retained=module("state_retained",ROOT / "rust/context-taint-unit/verify.py")
        inherited(retained,"replays",replay_pin=inherited(retained,"replay_pin"))(m)
    else:
        for phase in ("workspace","unit","models","affected-gates","bench","map","replays","report"):
            print(m.run(sys.executable,__file__,"--phase",phase,log="phase-"+phase),end="",flush=True)


if __name__ == "__main__":
    main()
