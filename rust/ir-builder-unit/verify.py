"""Validate Complete ARM IR-builder module, preserving historical evidence."""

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
AUDIT = ROOT / "rust/ir-builder-integration"
FIXTURES = ROOT / "rust/ir-builder-fixtures"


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
    previous = module("state_previous", ROOT / "rust/explicit-callback-unit/verify.py")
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
            if name != "ir_builder": return native(name)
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
    extraction = AUDIT / "callback-extraction"
    assert (UNIT / "cases.jsonl").read_bytes() == (extraction / "cases.jsonl").read_bytes()
    initial = read(extraction / "recording-seal.json")
    for name,wanted in initial["production_before"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path)==wanted,name
    for name,wanted in read(ROOT / "rust/source-lock.json").items():assert digest(ROOT / "rust/oracle-native/triton-pinned" / name)==wanted,name
    for name,wanted in read(ROOT / "rust/explicit-callback-integration/validation.json")["source_sha256"].items():
        path=AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path)==wanted,name
    old=tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new=tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added=[p for p in new["package"] if p not in old["package"]]
    assert len(added)==1 and added[0]["name"]=="ferriton-ir-builder",added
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
    path=UNIT / "shadow" / digest(UNIT / "rust-anything.json")[:16] / "ferriton_ir_builder_shadow.py"
    path.parent.mkdir(parents=True,exist_ok=True)
    if path.exists() and b"\0" in path.read_bytes():
        interrupted=AUDIT / "interrupted-shadow.py.bin"
        shutil.copyfile(path,interrupted)
        path.unlink()
    if not path.exists():m.run("rust-anything","shadow",UNIT,"--out",path,log="shadow-generate")
    sys.path[:0]=[str(path.parent),str(UNIT / "python"),str(ROOT / "rust/reference")]
    cases,results=m.rows(UNIT / "cases.jsonl"),{}
    switch="RUST_ANYTHING_UNIT_FERRITON_IR_BUILDER"
    for mode in ("old","shadow","new","original-override"):
        os.environ.pop(switch,None)
        os.environ["RUST_ANYTHING_MODE"]="new" if mode=="original-override" else mode
        if mode=="original-override":os.environ[switch]="original"
        sys.modules.pop("ferriton_ir_builder_shadow",None)
        shadow=importlib.import_module("ferriton_ir_builder_shadow")
        for case in cases: assert getattr(shadow,case["fn"])(*case["args"])==case["ok"],case["args"]
        assert shadow.stats["mismatches"]==0
        results[mode]=dict(cases=len(cases),**shadow.stats)
    write(AUDIT / "shadows.json",results)
    print(f"Unit: {len(cases)} exact, gate and four shadows passed",flush=True)


def models(m):
    """Check cleanup and arithmetic independently of the port and execute public callers."""
    seal = read(FIXTURES / "recording-seal.json")
    cases = m.rows(UNIT / "cases.jsonl")
    assert len(cases) == seal["cases"] and seal["native_repeats"] >= 2
    checks = programs = valid = 0
    combinations = set()
    for case in cases:
        result = json.loads(case["ok"])
        if result == "invalid request": continue
        valid += 1
        arg = json.loads(case["args"][0])
        combinations.add(tuple(arg[k] for k in ("arch", "mode", "seed", "path", "entry", "hook", "shape")))
        rows = dict(result["outputs"])
        if rows.get("pre", False) is None and "after-pre" in rows:
            snapshot = rows["after-pre"]
            assert all(snapshot[key] == [] for key in ("reads", "writes", "loads", "stores", "immediates", "expressions"))
            assert snapshot["taken"] and len(snapshot["undefined"]) == 1
            assert snapshot["leas"][0][1] == "5" and snapshot["leas"][1] is not None and snapshot["leas"][2] is None
            assert snapshot["address"] == str(0x5000 if arg["shape"] == 1 else 0x6000 if arg["hook"] == 1 else 0x4000)
            checks += 11
        if "custom" in rows and isinstance(rows["custom"], str):
            bits = 64 if arg["arch"] == 0 else 32
            value = 37 if arg["seed"] < 2 else (1 << bits) - 1
            expected = (value + 5) % (1 << bits)
            assert rows["custom"] == str(expected)
            checks += 1
            if "consumer" in rows and isinstance(rows["consumer"], list):
                assert rows["consumer"][:2] == [0, str((expected + 1) % (1 << bits))]
                programs += 1
                checks += 2
        if rows.get("post", False) is None and arg["mode"] in (1, 3):
            snap = rows["after-post"]
            assert all(e[4][3] for e in snap["expressions"])
            for key in ("reads", "writes", "loads", "stores", "immediates"):
                assert all(e[2] is not None and e[2][3] for e in snap[key])
            assert all(n is None or n[3] for n in snap["leas"])
            checks += 7
        if arg["path"] == 6:
            guard = {"error":"Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first."}
            assert rows["pre"] == rows["post"] == guard
            checks += 2
        if "block" in rows and arg["shape"] == 2:
            assert rows["block"] == {"error":"IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction."}
            assert rows["built"][1]["expressions"] == []
            checks += 2
    assert len(combinations) == seal["combinations"]
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "custom_ir", "--locked", "--offline", log="public-example")
    assert output.count("result=43") == 3, output
    tests = (ROOT / "rust/arm-context-core/tests/ir_builder.rs").read_text(encoding="utf-8")
    write(AUDIT / "coverage.json", dict(passed=True, native_cases=len(cases), valid_cases=valid, combinations=len(combinations), native_repeats=seal["native_repeats"], independent_checks=checks, native_execution_workloads=programs, public_tests=tests.count("#[test]"), public_execution_workloads=3, public_example=True))


def affected_gates(m):
    """Gate the changed CPUs and callback/analysis consumers in fresh verification copies."""
    names=("ir-nop","aarch64-dataflow","arm32-execution","context-lea","context-callback","engine-lifecycle","instruction-expression","instruction-memory-write","symbolic-allocation","ast-foundation")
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
        os.environ["CARGO_TARGET_DIR"]=str(ROOT / "target/ir-builder-gates")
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
    assert not any(name in dependencies.lower() for name in ("pyo3","ferriton-ir-builder","triton-sys"))
    native=ROOT / "rust/oracle-native/triton-pinned"
    assert m.run("git","-C",native,"rev-parse","HEAD",log="native-revision").strip()=="0ff0315021c416995e169334b25eb84f818caaeb"
    assert not m.run("git","-C",native,"status","--porcelain",log="native-clean").strip()
    paths=[ROOT / name for name in ("Cargo.toml","Cargo.lock","rust/arm-context-core/tests/ir_builder.rs","rust/arm-context-core/examples/custom_ir.rs","rust/research/ir-builder-contracts.md")]
    paths+=list((ROOT / "rust/arm-context-core/src").glob("*.rs"))+list((UNIT / "src").glob("*.rs"))+[UNIT / "verify.py"]
    write(AUDIT / "validation.json",dict(passed=True,capability="ARM Complete ARM IR-builder module",cases=count,**artifacts,production_dependency_closure_has_no_python_or_original=True,source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in paths},native_recording=read(FIXTURES / "recording-seal.json")))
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
