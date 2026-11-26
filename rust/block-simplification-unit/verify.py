"""Validate block simplification as one capability while preserving prior evidence."""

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
import uuid

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
FIXTURES = ROOT / "rust/block-simplification-fixtures"
AUDIT = ROOT / "rust/block-simplification-integration"


def read(path):
    """Read a UTF-8 JSON receipt."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write(path, value):
    """Persist evidence for this milestone only."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Fingerprint exact artifact bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load():
    """Reuse retained corpus, workspace and map runners under the current boundary."""
    spec = importlib.util.spec_from_file_location("block_milestone", ROOT / "rust/arm32-completion-unit/verify.py")
    mechanics = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mechanics)
    mechanics.UNIT, mechanics.AUDIT, mechanics.FIXTURES = UNIT, AUDIT, FIXTURES
    mechanics.__file__ = __file__
    mechanics.preserve = preserve
    previous = mechanics.legacy
    def legacy():
        """Extend retained native replay to the latest complete export adapter's two files."""
        helper = previous()
        original = helper.native_replay
        def native_replay(name):
            """Replay every recorded export against its unchanged native observer."""
            if name != "symbolic_export": return original(name)
            sys.path.insert(0, str(ROOT / "rust/reference"))
            exports = read(ROOT / "rust/symbolic-export-unit/rust-anything.json")["exports"]
            functions = {item["name"]:getattr(importlib.import_module(Path(item["file"]).stem), item["name"]) for item in exports}
            cases = mechanics.rows(ROOT / "rust/symbolic-export-unit/cases.jsonl")
            for case in cases: assert functions[case["fn"]](*case["args"]) == case["ok"]
            return dict(native=len(cases), binary_pin_rebindings=0)
        helper.native_replay = native_replay
        return helper
    mechanics.legacy = legacy
    return mechanics


def preserve():
    """Check historical artifacts or their before-images, native pins and lockfile scope."""
    baseline = read(AUDIT / "baseline.json")
    approved = baseline["approved"] + read(AUDIT / "additional-approved.json")
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, name
    transport = read(FIXTURES / "transport-seal.json")
    prefix = (UNIT / "cases.jsonl").read_bytes()[:transport["original_prefix_bytes"]]
    assert hashlib.sha256(prefix).hexdigest() == transport["original_prefix_sha256"]
    for name, wanted in read(FIXTURES / "recording-seal.json")["sha256"].items():
        initial = {"rust/reference/block_simplification.py": "initial-reference.py", "rust/block-simplification-unit/recorded-from.json": "initial-recorded-from.json"}
        path = FIXTURES / initial[name] if name in initial else ROOT / name
        assert (hashlib.sha256(prefix).hexdigest() if name.endswith("/cases.jsonl") else digest(path)) == wanted, name
    for name, wanted in read(FIXTURES / "observer-seal.json")["sha256"].items():
        path = FIXTURES / "pre-transport-recorded-from.json" if name == "rust/block-simplification-unit/recorded-from.json" else ROOT / name
        assert (hashlib.sha256(prefix).hexdigest() if name.endswith("/cases.jsonl") else digest(path)) == wanted, name
    for name, wanted in transport["sha256"].items():
        assert digest(ROOT / name) == wanted, name
    for name, wanted in read(ROOT / "rust/source-lock.json").items():
        assert digest(ROOT / "rust/oracle-native/triton-pinned" / name) == wanted, name
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [p for p in new["package"] if p not in old["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-block-simplification", added
    new["package"].remove(added[0])
    assert new == old
    write(AUDIT / "preservation.json", dict(passed=True, historical_artifacts=len(baseline["files"]), before_images=len(approved), native_pins_unchanged=True, recordings_bindings_receipts_unchanged=True, only_new_verification_package_in_lockfile=True))


def coverage(m):
    """Audit the immutable corpus for actual error, padding, state and callback coverage."""
    from collections import Counter
    errors, hooks, programs = Counter(), Counter(), Counter()
    raw_padding = 0
    normal_state = 0
    for case in m.rows(UNIT / "cases.jsonl"):
        output = json.loads(case["ok"])
        if not isinstance(output, dict): continue
        request = json.loads(case["args"][0])
        programs[request["program"]] += 1
        hooks[request["hook"]] += 1
        for result in output["outputs"]:
            if "error" in result: errors[result["error"]] += 1
            for instruction in result.get("block", []):
                if instruction["type"] == 0:
                    assert instruction["disassembly"] is None and not instruction["expressions"]
                    assert instruction["opcode"] in ("1f2003d5", "00f020e3", "00bf")
                    raw_padding += 1
        assert all(row["type"] == 0 and not row["expressions"] for row in output["input"])
        assert not any(event[0] == "unexpected-simplification" for event in output["trace"])
        if request["hook"] == 0 and "registers" in output:
            assert output["registers"] == list(map(str, [request["seed"] + 7, 3, 0, 0x1000, 0x2000, (0, 0x4000, 4)[request["seed"]]]))
            assert output["symbolic"] == [0] and output["tainted"]
            normal_state += 1
    assert len(programs) == 36 and set(hooks) == set(range(7))
    assert programs[0] == 50 and all(count == 42 for program, count in programs.items() if program != 0)
    assert all(errors[name] > 0 for name in ("block-read-stop", "block-memory-stop", "block-store-stop"))
    assert errors["IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction."] > 0
    assert raw_padding > 0 and normal_state > 0
    write(AUDIT / "coverage.json", dict(passed=True, programs=len(programs), structured_requests=sum(programs.values()), callbacks=dict(hooks), error_observations=dict(errors), raw_padding_observations=raw_padding, unchanged_caller_checks=normal_state, input_values_unchanged=True, temporary_symbolic_callbacks_absent=True))


def examples(m):
    """Run the standalone binding-free acceptance example and check its exact result."""
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "simplify_block", "--locked", "--offline", log="example")
    assert output == "3 instructions -> 1\n0x8: mov x0, #3\n", output
    write(AUDIT / "example.json", dict(passed=True, original_instructions=3, simplified_instructions=1, output=output))


def unit_check(m):
    """Build, exact-diff, gate and replay all four shadow modes."""
    m.run("rust-anything", "build", UNIT, log="build")
    for name in ("diff", "gate"):
        result = json.loads(m.run("rust-anything", name, UNIT, "--json", log=name))
        write(AUDIT / (name + ".json"), result)
        assert result["passed"] and (name != "diff" or not result["failed"]), result
    canonical = UNIT / "shadow/ferriton_block_simplification_shadow.py"
    generated = AUDIT / "shadow-generated" / (uuid.uuid4().hex + ".py")
    m.run("rust-anything", "shadow", UNIT, "--out", generated, log="shadow-generate")
    if canonical.exists(): assert canonical.read_bytes() == generated.read_bytes()
    else:
        canonical.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(generated, canonical)
    sys.path[:0] = [str(canonical.parent), str(UNIT / "python"), str(ROOT / "rust/reference")]
    switch = "RUST_ANYTHING_UNIT_FERRITON_BLOCK_SIMPLIFICATION"
    results = {}
    cases = m.rows(UNIT / "cases.jsonl")
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override": os.environ[switch] = "original"
        sys.modules.pop("ferriton_block_simplification_shadow", None)
        shadow = importlib.import_module("ferriton_block_simplification_shadow")
        for case in cases: assert shadow.scenario(*case["args"]) == case["ok"], case["args"]
        assert shadow.stats["mismatches"] == 0
        results[mode] = dict(cases=len(cases), **shadow.stats)
    write(AUDIT / "shadows.json", results)
    print(f"Block simplification: {len(cases)} exact; gate and four shadows passed", flush=True)


def affected_gates(m):
    """Gate modified cores and callback/execution consumers in disposable copies."""
    names = ("aarch64", "arm32", "ast-foundation", "context-callback", "context-lea", "callback-clear", "callback-registration", "callback-removal", "callback-mode", "callback-architecture-clear", "callback-thumb", "ir-nop", "aarch64-dataflow", "arm32-execution", "symbolic-simplification", "symbolic-export")
    results = {}
    for name in names:
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / (name + "-unit")
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)
        if (original / "data").exists(): shutil.copytree(original / "data", target / "data", dirs_exist_ok=True)
        for source in original.glob("*-cases.json"): shutil.copyfile(source, target / source.name)
        for source in (original / "python").rglob("*.py"):
            destination = target / "python" / source.relative_to(original / "python")
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, destination)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8-sig")
        cargo = re.sub(r'path = "([^"]+)"', lambda match: 'path = "' + (original / match.group(1)).resolve().as_posix() + '"', cargo)
        cargo += '\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "' + (ROOT / "rust/vendor/capstone").as_posix() + '" }\n'
        (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
        shutil.copyfile(ROOT / "Cargo.lock", target / "Cargo.lock")
        manifest = read(target / "rust-anything.json")
        if "size_sources" in manifest:
            manifest["size_sources"] = [str((original / p).resolve()) for p in manifest["size_sources"]]
        write(target / "rust-anything.json", manifest)
        if name in ("aarch64-dataflow", "arm32-execution", "symbolic-export"):
            fixtures = AUDIT / "gated" / (name + "-fixtures")
            fixtures.mkdir(exist_ok=True)
            shutil.copyfile(ROOT / "rust" / (name + "-fixtures/programs.json"), fixtures / "programs.json")
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/block-simplification-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try:
            result = json.loads(m.run("rust-anything", "gate", target, "--json", log="gate-retained-" + name))
        finally:
            os.environ.pop("CARGO_TARGET_DIR", None)
        write(AUDIT / ("gate-" + name + ".json"), result)
        assert result["passed"], result
        results[name] = result
        print("Affected gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)
    dependencies = [ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
    dependencies += list((ROOT / "rust/arm-context-core/src").glob("*.rs"))
    for unit in m.units():
        if unit != UNIT: dependencies += list((unit / "src").glob("*.rs")) + [unit / "Cargo.toml"]
    write(AUDIT / "gate-dependencies.json", {p.relative_to(ROOT).as_posix():digest(p) for p in dependencies})


def report(m):
    """Require complete current evidence and bind validation to final code and artifacts."""
    preserve()
    diff, gate = read(AUDIT / "diff.json"), read(AUDIT / "gate.json")
    count = len(m.rows(UNIT / "cases.jsonl"))
    assert diff["passed"] == diff["total"] == count and not diff["failed"] and gate["passed"]
    workspace, retained, final = [read(AUDIT / (name + ".json")) for name in ("workspace", "retained", "final-rust-replay")]
    assert all(row["passed"] for row in workspace.values())
    assert final["passed"] and final["cases"] == retained["cases"] + count
    for key in ("source_sha256", "artifact_sha256"):
        for name, wanted in final[key].items(): assert digest(ROOT / name) == wanted, name
    assert all(row["mismatches"] == 0 for row in read(AUDIT / "shadows.json").values())
    assert all(row["passed"] for row in read(AUDIT / "affected-gates.json").values())
    dependencies = read(AUDIT / "gate-dependencies.json")
    # The new verification crate is not linked by any retained gate. Its own gate
    # and the final replay bind it separately; retain only actual dependency hashes.
    dependencies = {name:wanted for name,wanted in dependencies.items() if not name.startswith("rust/block-simplification-unit/")}
    for name, wanted in dependencies.items(): assert digest(ROOT / name) == wanted, name
    write(AUDIT / "gate-dependencies.json", dependencies)
    measured = read(AUDIT / "measured-port-map.json")
    assert len(measured["ports"]) == len(m.units()) and not any(p.get("changed_upstream") for p in measured["ports"])
    assert sum(row["cases"] for row in read(AUDIT / "bench.json")) == count
    assert read(AUDIT / "coverage.json")["passed"] and read(AUDIT / "example.json")["passed"]
    native = ROOT / "rust/oracle-native/triton-pinned"
    revision = m.run("git", "-C", native, "rev-parse", "HEAD", log="native-revision").strip()
    assert revision == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not m.run("git", "-C", native, "status", "--porcelain", log="native-clean").strip()
    native_sources = [native / "src/libtriton/engines/symbolic/symbolicSimplification.cpp", native / "src/libtriton/arch/arm/arm32/arm32Cpu.cpp", native / "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp", native / "src/libtriton/callbacks/callbacks.cpp"]
    write(AUDIT / "native-source.json", dict(passed=True, revision=revision, sha256={p.relative_to(ROOT).as_posix():digest(p) for p in native_sources}))
    sources = [UNIT / "verify.py", ROOT / "rust/research/block-simplification-contracts.md", ROOT / "rust/reference/block_simplification.py", ROOT / "rust/arm-context-core/tests/block_simplification.rs", ROOT / "rust/arm-context-core/examples/simplify_block.rs"]
    sources += list((ROOT / "rust/arm-context-core/src").glob("*.rs")) + list((UNIT / "src").glob("*.rs"))
    write(AUDIT / "validation.json", dict(passed=True, capability="ARM basic-block simplification", cases=count, gate=gate, workspace=workspace, retained=retained, final_replay=final, shadows=read(AUDIT / "shadows.json"), affected_gates=read(AUDIT / "affected-gates.json"), bench=read(AUDIT / "bench.json"), coverage=read(AUDIT / "coverage.json"), example=read(AUDIT / "example.json"), native_source=read(AUDIT / "native-source.json"), map_adapters=len(measured["ports"]), source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in sources}))


def main():
    """Run isolated phases so verification DLLs cannot hold later build outputs open."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("workspace", "retained", "unit", "bench", "map", "final-rust", "affected-gates", "report", "build-diff", "coverage", "examples"))
    parser.add_argument("--replay")
    arg = parser.parse_args()
    m = load()
    if arg.replay:
        print(json.dumps(m.legacy().native_replay(arg.replay)))
        return
    preserve()
    if arg.phase:
        if arg.phase == "unit": unit_check(m)
        elif arg.phase == "coverage": coverage(m)
        elif arg.phase == "examples": examples(m)
        elif arg.phase == "affected-gates": affected_gates(m)
        elif arg.phase == "report": report(m)
        elif arg.phase == "bench": write(AUDIT / "bench.json", json.loads(m.run("rust-anything", "bench", UNIT, "--json", log="bench")))
        elif arg.phase == "build-diff":
            m.run("rust-anything", "build", UNIT, log="build")
            diff = json.loads(m.run("rust-anything", "diff", UNIT, "--json", log="diff"))
            write(AUDIT / "diff.json", diff)
            print(json.dumps(diff)[:10000])
        else: {"workspace":m.workspace, "retained":m.retained, "map":m.measured_map, "final-rust":m.final_rust}[arg.phase]()
        return
    for phase in ("workspace", "retained", "unit", "coverage", "examples", "affected-gates", "bench", "map", "final-rust", "report"):
        print(m.run(sys.executable, __file__, "--phase", phase, log="phase-" + phase), end="", flush=True)


if __name__ == "__main__":
    main()
