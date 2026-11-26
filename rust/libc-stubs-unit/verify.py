"""Validate the complete ARM libc-stubs module with source-bound historical replay."""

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
AUDIT = ROOT / "rust/libc-stubs-integration"
FIXTURES = ROOT / "rust/libc-stubs-fixtures"


def read(path):
    """Read a JSON receipt in either local tool encoding."""
    raw = path.read_bytes()
    return json.loads(raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig"))


def write(path, value):
    """Write deterministic UTF-8 evidence for this module."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Return the exact file fingerprint."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def module(name, path):
    """Load retained verification mechanics without modifying their historical files."""
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


def inherited(previous, name, **overrides):
    """Reuse a runner with this module's independent evidence boundary."""
    original = getattr(previous, name)
    namespace = dict(original.__globals__)
    namespace.update(ROOT=ROOT, UNIT=UNIT, AUDIT=AUDIT, FIXTURES=FIXTURES, __file__=__file__, read=read, write=write, digest=digest, preserve=preserve)
    namespace.update(overrides)
    return types.FunctionType(original.__code__, namespace, original.__name__, original.__defaults__, original.__closure__)


def load():
    """Extend the current native/Rust replay runner with the complete stub adapter."""
    previous = module("stubs_previous", ROOT / "rust/ir-builder-unit/verify.py")
    m, _ = previous.load()
    m.UNIT, m.AUDIT, m.FIXTURES = UNIT, AUDIT, FIXTURES
    m.__file__, m.preserve = __file__, preserve
    m.units = lambda: sorted(p.parent for p in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    original = m.legacy
    def legacy():
        """Retain historical dispatch and replay this original directly."""
        helper = original()
        native = helper.native_replay
        def native_replay(name):
            """Execute the pinned native implementation; never reuse Rust outputs."""
            if name != "libc_stubs": return native(name)
            sys.path.insert(0, str(ROOT / "rust/reference"))
            from libc_stubs import scenario
            cases = m.rows(UNIT / "cases.jsonl")
            for case in cases: assert scenario(*case["args"]) == case["ok"], case["args"]
            return dict(native=len(cases), binary_pin_rebindings=0)
        helper.native_replay = native_replay
        return helper
    m.legacy = legacy
    return m, previous


def preserve():
    """Protect previous work, recordings, native pins and untouched generated bindings."""
    baseline = read(AUDIT / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    seal = read(FIXTURES / "recording-seal.json")
    for name, wanted in seal["sha256"].items(): assert digest(ROOT / name) == wanted, name
    for name, wanted in read(FIXTURES / "generated-bindings-seal.json").items(): assert digest(ROOT / name) == wanted, name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((AUDIT / "tail-coverage/cases.jsonl").read_bytes())
    for name, wanted in read(ROOT / "rust/source-lock.json").items(): assert digest(ROOT / "rust/oracle-native/triton-pinned" / name) == wanted, name
    for name, wanted in read(ROOT / "rust/ir-builder-integration/validation.json")["source_sha256"].items():
        path = AUDIT / "before" / name if name in baseline["approved"] else ROOT / name
        assert digest(path) == wanted, name
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [p for p in new["package"] if p not in old["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-libc-stubs", added
    new["package"].remove(added[0])
    assert old == new
    data = ROOT / "rust/arm-context-core/src/stubs"
    assert digest(data / "aarch64-libc.bin") == seal["code_sha256"]
    write(AUDIT / "preservation.json", dict(passed=True, historical_artifacts=len(baseline["files"]), before_images=len(baseline["approved"]), native_pins_unchanged=True, recordings_bindings_receipts_unchanged=True, only_new_verification_package_in_lockfile=True, earlier_cases_exact_prefix=True, embedded_image_native_identical=True))


def workspace(m):
    """Run every required workspace check and both complete build profiles."""
    commands = dict(fmt=["fmt", "--all", "--", "--check"], check=["check", "--workspace", "--all-targets", "--locked", "--offline"], clippy=["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"], tests=["test", "--workspace", "--locked", "--offline"], debug=["build", "--workspace", "--locked", "--offline"], release=["build", "--workspace", "--release", "--locked", "--offline"])
    results = {}
    for name, args in commands.items():
        output = m.run("cargo", *args, log="workspace-" + name)
        results[name] = dict(passed=True)
        if name == "tests": results[name]["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        write(AUDIT / "workspace.json", results)
        print("Workspace " + name + " passed", flush=True)


def unit_check(m):
    """Build, diff, gate and compare every case through all four shadow modes."""
    m.run("rust-anything", "build", UNIT, log="build")
    for command in ("diff", "gate"):
        result = json.loads(m.run("rust-anything", command, UNIT, "--json", log=command))
        write(AUDIT / (command + ".json"), result)
        assert result["passed"] and (command != "diff" or not result["failed"]), result
    path = UNIT / "shadow" / digest(UNIT / "rust-anything.json")[:16] / "ferriton_libc_stubs_shadow.py"
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.exists(): m.run("rust-anything", "shadow", UNIT, "--out", path, log="shadow-generate")
    sys.path[:0] = [str(path.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    cases, results = m.rows(UNIT / "cases.jsonl"), {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_LIBC_STUBS"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_libc_stubs_shadow", None)
        shadow = importlib.import_module("ferriton_libc_stubs_shadow")
        for case in cases: assert getattr(shadow, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert shadow.stats["mismatches"] == 0
        results[mode] = dict(cases=len(cases), **shadow.stats)
    write(AUDIT / "shadows.json", results)
    print(f"Unit: {len(cases)} exact, gate and four shadows passed", flush=True)


def models(m):
    """Reassemble every recorded byte and check guest calls against independent libc rules."""
    seal = read(FIXTURES / "recording-seal.json")
    cases = m.rows(UNIT / "cases.jsonl")
    assert len(cases) == seal["cases"] and seal["native_repeats"] >= 2
    covered, checks, programs, names = {}, 0, 0, set()
    for case in cases:
        result = json.loads(case["ok"])
        if result == "invalid request": continue
        arg = json.loads(case["args"][0])
        if arg["op"] == "slice":
            for offset, byte in enumerate(bytes.fromhex(result), arg["index"]):
                if offset in covered: assert covered[offset] == byte
                covered[offset] = byte
        if arg["op"] != "run": continue
        data, name = bytes.fromhex(arg["input"]), arg["name"]
        names.add(name)
        expected = dict(strlen=len(data.split(b"\0")[0]), memcpy=0x21000, memset=0x21000, strcmp=0, abs=arg["value"], ffs=(arg["value"] & -arg["value"]).bit_length(), toupper=arg["value"]-32 if 97 <= arg["value"] <= 122 else arg["value"])
        if name == "atoi":
            match = re.match(rb"\s*([+-]?\d+)", data)
            expected[name] = (int(match[1]) if match else 0) % 2**64
        assert result["result"] == result["symbolic"] == str(expected[name]), (arg, result)
        assert result["pc"] == "4096" and result["fault"] == 0 and 0 < result["steps"] < 4096 and result["image"]
        output = bytes.fromhex(result["output"])
        wanted = (data if name == "memcpy" else bytes([arg["value"]]) * len(data) if name == "memset" else b"")
        assert output == wanted + b"\x55" * (144-len(wanted))
        assert result["symbolized"] == (arg["symbolic"] and name in ("abs", "toupper"))
        checks += 10
        programs += 1
    assert set(covered) == set(range(seal["code_bytes"]))
    complete = bytes(covered[i] for i in range(seal["code_bytes"]))
    assert hashlib.sha256(complete).hexdigest() == seal["code_sha256"]
    assert names == {"strlen", "memcpy", "memset", "strcmp", "abs", "ffs", "atoi", "toupper"}
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "libc_stubs", "--locked", "--offline", log="public-example")
    assert "strlen(Ferriton)=8" in output
    write(AUDIT / "coverage.json", dict(passed=True, native_cases=len(cases), complete_image_bytes=len(complete), native_symbols=seal["symbols"], native_repeats=seal["native_repeats"], independent_checks=checks+len(complete), native_execution_workloads=programs, routine_names=sorted(names), public_tests=(ROOT / "rust/arm-context-core/tests/libc_stubs.rs").read_text().count("#[test]"), public_example=True))


def replay_pin(m):
    """Include embedded guest data and nested symbols in the standard immutable replay pin."""
    previous = module("stubs_replay_pin", ROOT / "rust/context-taint-unit/verify.py")
    pin = inherited(previous, "replay_pin")(m)
    for path in (ROOT / "rust/arm-context-core/src/stubs").rglob("*"):
        if path.is_file(): pin["source_sha256"][path.relative_to(ROOT).as_posix()] = digest(path)
    pin.pop("run_id")
    pin["run_id"] = hashlib.sha256(json.dumps(pin, sort_keys=True).encode()).hexdigest()
    return pin


def affected_gates(m, previous):
    """Gate actual memory-image and execution callers in independent fresh copies."""
    results = {}
    for name in ("memory-image", "aarch64-dataflow", "aarch64-memory", "ir-builder"):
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
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/libc-stubs-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try: result = json.loads(m.run("rust-anything", "gate", target, "--json", log="gate-retained-"+name))
        finally: os.environ.pop("CARGO_TARGET_DIR", None)
        assert result["passed"], result
        results[name] = result
        print("Affected gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)


def report(m):
    """Validate all receipts against the final unchanged sources, recordings and binaries."""
    preserve()
    artifacts = {name:read(AUDIT / (name+".json")) for name in ("diff", "gate", "workspace", "retained", "final-rust-replay", "shadows", "affected-gates", "coverage", "measured-port-map", "bench")}
    count = len(m.rows(UNIT / "cases.jsonl"))
    assert artifacts["diff"]["total"] == artifacts["diff"]["passed"] == count and artifacts["gate"]["passed"]
    assert set(artifacts["workspace"]) == {"fmt", "check", "clippy", "tests", "debug", "release"}
    assert all(v["passed"] for v in artifacts["workspace"].values())
    final = artifacts["final-rust-replay"]
    assert final["passed"] and final["cases"] == artifacts["retained"]["cases"] + count
    for field in ("source_sha256", "artifact_sha256", "recording_sha256"):
        for name, wanted in final[field].items(): assert digest(ROOT / name) == wanted, name
    assert all(v["mismatches"] == 0 and v["cases"] == count for v in artifacts["shadows"].values())
    assert all(v["passed"] for v in artifacts["affected-gates"].values()) and artifacts["coverage"]["passed"]
    assert len(artifacts["measured-port-map"]["ports"]) == len(m.units())
    assert not any(row.get("changed_upstream") for row in artifacts["measured-port-map"]["ports"])
    assert sum(row["cases"] for row in artifacts["bench"]) == count
    tree = m.run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="production-dependencies")
    assert not any(name in tree.lower() for name in ("pyo3", "ferriton-libc-stubs", "triton-sys"))
    native = ROOT / "rust/oracle-native/triton-pinned"
    assert m.run("git", "-C", native, "rev-parse", "HEAD", log="native-revision").strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not m.run("git", "-C", native, "status", "--porcelain", log="native-clean").strip()
    paths = [ROOT / name for name in ("Cargo.toml", "Cargo.lock", "rust/arm-context-core/tests/libc_stubs.rs", "rust/arm-context-core/examples/libc_stubs.rs", "rust/research/libc-stubs-contracts.md")]
    paths += [p for p in (ROOT / "rust/arm-context-core/src").rglob("*") if p.is_file()]
    paths += list((UNIT / "src").glob("*.rs")) + [UNIT / "verify.py"]
    write(AUDIT / "validation.json", dict(passed=True, module="Complete ARM libc stubs", cases=count, **artifacts, production_dependency_closure_has_no_python_or_original=True, source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in paths}, native_recording=read(FIXTURES / "recording-seal.json")))
    print(f"Validated {count} new cases and {final['cases']} final replay cases", flush=True)


def main():
    """Run verification phases in separate processes to release native DLLs."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("workspace", "unit", "bench", "map", "affected-gates", "models", "replays", "report"))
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
    if arg.phase == "workspace": workspace(m)
    elif arg.phase == "unit": unit_check(m)
    elif arg.phase == "models": models(m)
    elif arg.phase == "affected-gates": affected_gates(m, previous)
    elif arg.phase == "report": report(m)
    elif arg.phase == "bench": write(AUDIT / "bench.json", json.loads(m.run("rust-anything", "bench", UNIT, "--json", log="bench")))
    elif arg.phase == "map": inherited(module("stubs_map", ROOT / "rust/symbolic-assignment-unit/verify.py"), "measured_map")(m)
    elif arg.phase == "replays": inherited(module("stubs_retained", ROOT / "rust/context-taint-unit/verify.py"), "replays", replay_pin=replay_pin)(m)
    else:
        for phase in ("workspace", "unit", "models", "affected-gates", "bench", "map", "replays", "report"):
            print(m.run(sys.executable, __file__, "--phase", phase, log="phase-"+phase), end="", flush=True)


if __name__ == "__main__":
    main()
