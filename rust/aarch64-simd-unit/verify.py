"""Validate F4i as one capability without modifying historical verification receipts."""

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
from types import SimpleNamespace

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
FIXTURES = ROOT / "rust/aarch64-simd-fixtures"
AUDIT = ROOT / "rust/aarch64-simd-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def read(path):
    """Read one UTF-8 JSON evidence document."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    """Read JSONL using LF only, preserving Unicode line separators inside values."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8-sig").split("\n") if line]


def write(path, value):
    """Write a current milestone receipt without changing historical evidence."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def digest(path):
    """Return the byte fingerprint of a source, recording or build artifact."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(name, path):
    """Load a retained helper under an isolated name; do not execute its main."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def run(*args, log):
    """Run a checked command, keeping its complete output in the new milestone."""
    if args[0] == "rust-anything":
        args = (TOOL, *args[1:])
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace")
    output = result.stdout + result.stderr
    destination = AUDIT / "logs" / (log + ".log")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(output, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{log}: exit {result.returncode}\n{output[-5000:]}")
    return result.stdout


def units():
    """Return the actual root verification packages, excluding archived copies."""
    return sorted(p.parent for p in (ROOT / "rust").glob("*-unit/rust-anything.json"))


def preserve():
    """Check entry bytes and exact frozen recordings without resealing old verifiers."""
    assert sys.version.split()[0] == "3.14.6", "Use the retained isolated Python."
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    cache_updates = read(AUDIT / "generated-cache-update.json") if (AUDIT / "generated-cache-update.json").exists() else {}
    # Compiled Cargo caches are reproducible outputs, including nested archived caches.
    # Preserve historical sources/recordings/receipts, rather than rehashing build trees.
    generated = lambda name: any(part in name for part in (
        "/gate-target/", "/cache-before/", "/tool-target/", "/target/"))
    cache_path = AUDIT / "preservation-stat-cache.json"
    cached = read(cache_path) if cache_path.exists() else {}
    current = {}
    checked = 0
    for name, wanted in baseline["files"].items():
        if generated(name):
            continue
        if name in cache_updates:
            observed = cache_updates[name]
            assert wanted == observed["entry_sha256"]
            assert digest(ROOT / name) == observed["current_sha256"]
            continue
        path = AUDIT / "before" / name if name in approved else ROOT / name
        stat = path.stat()
        fingerprint = [stat.st_size, stat.st_mtime_ns, wanted]
        if cached.get(name) != fingerprint:
            assert digest(path) == wanted, "Historical artifact changed: " + name
        current[name] = fingerprint
        checked += 1
    write(cache_path, current)
    seal = read(FIXTURES / "recording-seal.json")
    initial = read(FIXTURES / "initial-recording-seal.json")
    supplement = read(FIXTURES / "supplemental-recording.json")
    original_cases = (FIXTURES / "initial-cases.jsonl").read_bytes()
    assert hashlib.sha256(original_cases).hexdigest() == supplement["initial_sha256"]
    assert (UNIT / "cases.jsonl").read_bytes().startswith(original_cases)
    assert digest(FIXTURES / "initial-reference.py") == initial["sha256"]["rust/reference/aarch64_simd.py"]
    widening = read(FIXTURES / "widening-recording.json")
    previous_cases = (FIXTURES / "pre-widening-cases.jsonl").read_bytes()
    assert hashlib.sha256(previous_cases).hexdigest() == widening["previous_cases_sha256"]
    assert (UNIT / "cases.jsonl").read_bytes().startswith(previous_cases)
    assert digest(FIXTURES / "pre-widening-programs.json") == widening["previous_programs_sha256"]
    assert digest(FIXTURES / "pre-widening-programs.json") == initial["sha256"]["rust/aarch64-simd-fixtures/programs.json"]
    assert read(FIXTURES / "programs.json")[:widening["previous_programs"]] == read(FIXTURES / "pre-widening-programs.json")
    for name, wanted in seal["sha256"].items():
        if name == "rust/arm-context-core/src/execution.rs":
            assert digest(AUDIT / "before" / name) == wanted
        else:
            assert digest(ROOT / name) == wanted, "Frozen artifact changed: " + name
    source = ROOT / "rust/oracle-native/triton-pinned"
    assert run("git", "-C", source, "rev-parse", "HEAD", log="native-revision").strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    for name, wanted in read(ROOT / "rust/source-lock.json").items():
        assert digest(source / name) == wanted, name
    import tomllib
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [p for p in new["package"] if p not in old["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-aarch64-simd", added
    new["package"].remove(added[0])
    assert new == old, "Existing dependencies changed"
    write(AUDIT / "preservation.json", {"passed": True, "initial_files": len(baseline["files"]),
          "checked_source_recording_receipt_files": checked,
          "generated_cargo_and_archived_build_caches_excluded": True,
          "before_images": len(approved), "initial_recording_sealed_before_dispatch_wiring": True,
          "native_only_supplement": supplement,
          "native_widening_supplement": widening,
          "historical_recordings_bindings_verifiers_unchanged": True,
          "generated_cache_updates": cache_updates,
          "only_new_verification_package_in_lockfile": True})


def legacy():
    """Reuse retained native/multi-export replay with the current preservation boundary."""
    previous = load("f4i_retained_mechanics", ROOT / "rust/ir-nop-unit/verify.py")
    def phase_boundary():
        """Reuse the full phase-entry audit; report() rechecks every entry byte afterwards."""
        receipt = read(AUDIT / "preservation.json")
        assert receipt["passed"]
        return receipt
    previous.preserve = phase_boundary
    helper = previous.legacy()
    original = helper.native_replay
    def native_replay(name):
        """Resolve the retained field capability's plural module without changing its files."""
        if name != "arm_field":
            return original(name)
        sys.path.insert(0, str(ROOT / "rust/reference"))
        facade = load("f4i_retained_arm_fields", ROOT / "rust/reference/arm_fields.py")
        cases = rows(ROOT / "rust/arm-field-unit/cases.jsonl")
        assert all(facade.scenario(*case["args"]) == case["ok"] for case in cases)
        return {"native": len(cases), "binary_pin_rebindings": 0}
    helper.native_replay = native_replay
    return helper


def workspace():
    """Run the full integration milestone's locked workspace checks and builds."""
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "tests": ["test", "--workspace", "--locked", "--offline"],
        "debug": ["build", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    results = {}
    for name, command in commands.items():
        output = run("cargo", *command, log="workspace-" + name)
        results[name] = {"passed": True}
        if name == "tests":
            # Cargo writes status to stderr and test summaries to stdout.
            results[name]["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        print("Workspace " + name + " passed", flush=True)
    write(AUDIT / "workspace.json", results)


def retained():
    """Freshly replay all retained native and rebuilt Rust corpora at this milestone."""
    assert read(AUDIT / "workspace.json")["debug"]["passed"]
    helper = legacy()

    def replay(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log="native-" + name))
        count = helper.rust_replay(unit)
        assert native["native"] == count
        print(f"Retained {name}: {count}/{count}", flush=True)
        return name, native | {"rust": count}

    with ThreadPoolExecutor(max_workers=3) as pool:
        result = dict(pool.map(replay, [p for p in units() if p != UNIT]))
    write(AUDIT / "retained.json", {"adapters": len(result), "cases": sum(r["rust"] for r in result.values()), "replays": result})


def final_rust():
    """Bind every rebuilt Rust replay to final source and DLL bytes after integration edits."""
    helper = legacy()
    result = {}
    for unit in units():
        result[unit.name] = helper.rust_replay(unit)
        print("Final Rust " + unit.name + ": " + str(result[unit.name]), flush=True)
    sources = [ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
    sources += sorted((ROOT / "rust/arm-context-core/src").glob("*.rs"))
    for unit in units():
        sources += sorted((unit / "src").glob("*.rs"))
    import tomllib
    artifacts = [ROOT / "target/debug" / (tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"].replace("-", "_") + ".dll") for unit in units()]
    write(AUDIT / "final-rust-replay.json", {"passed": True, "adapters": len(result),
        "cases": sum(result.values()), "replays": result,
        "source_sha256": {str(path.relative_to(ROOT)).replace("\\", "/"): digest(path) for path in sources},
        "artifact_sha256": {str(path.relative_to(ROOT)).replace("\\", "/"): digest(path) for path in artifacts}})


def unit_check():
    """Require a fresh exact diff/gate and all four shadow modes for the capability."""
    run("rust-anything", "build", UNIT, log="build")
    diff = json.loads(run("rust-anything", "diff", UNIT, "--json", log="diff"))
    write(AUDIT / "diff.json", diff)
    assert diff["total"] == diff["passed"] and not diff["failed"]
    gate = json.loads(run("rust-anything", "gate", UNIT, "--json", log="gate"))
    write(AUDIT / "gate.json", gate)
    assert gate["passed"]
    import uuid
    generated = AUDIT / "shadow-generated" / (uuid.uuid4().hex + ".py")
    run("rust-anything", "shadow", UNIT, "--out", generated, log="shadow-generate")
    filename = "ferriton_aarch64_simd_shadow.py"
    canonical = UNIT / "shadow" / filename
    if canonical.exists():
        assert canonical.read_bytes() == generated.read_bytes(), "Shadow bindings changed"
    else:
        canonical.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(generated, canonical)
    cases = rows(UNIT / "cases.jsonl")
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python"), str(ROOT / "rust/reference")]
    module_name = "ferriton_aarch64_simd_shadow"
    switch = "RUST_ANYTHING_UNIT_FERRITON_AARCH64_SIMD"
    results = {}
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[switch] = "original"
        sys.modules.pop(module_name, None)
        shadow = importlib.import_module(module_name)
        assert all(getattr(shadow, c["fn"])(*c["args"]) == c["ok"] for c in cases)
        assert shadow.stats["mismatches"] == 0
        results[mode] = dict(cases=len(cases), **shadow.stats)
    write(AUDIT / "shadows.json", results)
    print(f"F4i: {len(cases)} exact cases, gate and four shadow modes pass", flush=True)


def affected_gates():
    """Gate retained execution adapters in copies, keeping their prior receipts immutable."""
    results = {}
    for name in ("aarch64-system", "aarch64-memory", "arm-field", "arm32-integer", "aarch64-comparison", "aarch64-select", "aarch64-arithmetic", "aarch64-bitops", "aarch64-controlflow", "aarch64-dataflow", "arm32-execution", "ir-nop"):
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / (name + "-unit")
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            shutil.copyfile(original / filename, target / filename)
        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)
        if (original / "data").exists():
            shutil.copytree(original / "data", target / "data", dirs_exist_ok=True)
        for fixture in original.glob("*-cases.json"):
            shutil.copyfile(fixture, target / fixture.name)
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
        manifest["size_sources"] = [str((original / source).resolve()) for source in manifest["size_sources"]]
        write(target / "rust-anything.json", manifest)
        for source in original.glob("src/*.rs"):
            assert digest(source) == digest(target / "src" / source.name)
        if name in ("aarch64-system", "aarch64-memory", "aarch64-dataflow", "aarch64-controlflow", "arm32-execution", "aarch64-bitops", "aarch64-arithmetic", "aarch64-select", "aarch64-comparison", "arm32-integer"):
            fixture = AUDIT / "gated" / (name + "-fixtures")
            fixture.mkdir(exist_ok=True)
            shutil.copyfile(ROOT / "rust" / (name + "-fixtures/programs.json"), fixture / "programs.json")
        if name == "arm-field":
            fixture = AUDIT / "gated/arm-field-fixtures"
            fixture.mkdir(exist_ok=True)
            for arch in ("arm32", "aarch64"):
                shutil.copyfile(ROOT / ("rust/arm-field-fixtures/" + arch + "-programs.json"), fixture / (arch + "-programs.json"))
        previous_target = os.environ.get("CARGO_TARGET_DIR")
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target/f4i-gates")
        os.environ["CARGO_NET_OFFLINE"] = "true"
        try:
            gate = json.loads(run("rust-anything", "gate", target, "--json", log="gate-retained-" + name))
        finally:
            if previous_target is None:
                os.environ.pop("CARGO_TARGET_DIR", None)
            else:
                os.environ["CARGO_TARGET_DIR"] = previous_target
        assert gate["passed"], gate
        results[name] = gate
        print("Affected retained gate " + name + " passed", flush=True)
    write(AUDIT / "affected-gates.json", results)


def measured_map():
    """Reuse the map's source-pin recovery without rewriting historical originals."""
    helper = load("f4i_map_mechanics", ROOT / "rust/memory-concretization-planning/verify.py")
    helper.HERE, helper.ROOT = AUDIT, ROOT
    helper.units = units
    helper.ADAPTERS = len(units())
    helper.CASES = sum(len(rows(p / "cases.jsonl")) for p in units())
    helper.run = run
    helper.freeze = lambda name, value: write(AUDIT / name, value)
    def stage(source, destination):
        """Hardlink read-only corpora; copy sources that need line-ending recovery."""
        source, destination = Path(source), Path(destination)
        if source.name in ("cases.jsonl", "recorded-from.json", "port.rs", "diff-history.jsonl"):
            if not destination.exists():
                os.link(source, destination)
            return destination
        return shutil.copyfile(source, destination)
    helper.shutil = SimpleNamespace(copyfile=stage)
    helper.measured_map()


def report():
    """Combine completed phase receipts and bind them to the current implementation."""
    preserve()
    coverage = read(AUDIT / "coverage.json")
    contracts = read(AUDIT / "native-contracts.json")
    assert coverage["passed"] and contracts["passed"]
    dispatch = read(AUDIT / "dispatch-inventory.json")
    assert dispatch["passed"] and not dispatch["missing"]
    for name, wanted in dispatch["source_sha256"].items():
        assert digest(ROOT / name) == wanted, "Changed after dispatch audit: " + name
    final_replay_path = AUDIT / "final-rust-replay.json"
    final_replay = read(final_replay_path)
    for fingerprints in ("source_sha256", "artifact_sha256"):
        for name, wanted in final_replay[fingerprints].items():
            assert digest(ROOT / name) == wanted, "Changed after final retained replay: " + name
    count = len(rows(UNIT / "cases.jsonl"))
    diff = read(AUDIT / "diff.json")
    assert diff["total"] == diff["passed"] == count and diff["failed"] == 0
    assert read(AUDIT / "gate.json")["passed"]
    assert all(check["passed"] for check in read(AUDIT / "workspace.json").values())
    assert all(gate["passed"] for gate in read(AUDIT / "affected-gates.json").values())
    assert all(mode["mismatches"] == 0 and mode["cases"] == count for mode in read(AUDIT / "shadows.json").values())
    retained_receipt = read(AUDIT / "retained.json")
    assert final_replay["passed"] and final_replay["adapters"] == len(units())
    assert final_replay["cases"] == retained_receipt["cases"] + count
    assert read(AUDIT / "bench.json")[0]["cases"] == count
    sources = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
               "rust/arm-context-core/src/execution_simd.rs", "rust/arm-context-core/tests/aarch64_simd.rs",
               "rust/research/aarch64-simd-contracts.md"]
    sources += [str(p.relative_to(ROOT)).replace("\\", "/") for folder in (UNIT / "src", FIXTURES)
                for p in sorted(folder.glob("*")) if p.is_file() and p.suffix in (".py", ".rs", ".json", ".jsonl")]
    sources += ["rust/reference/aarch64_simd.py", "rust/aarch64-simd-unit/Cargo.toml",
                "rust/aarch64-simd-unit/verify.py", "rust/aarch64-simd-unit/rust-anything.json"]
    write(AUDIT / "validation.json", {"passed": True, "capability": "F4i AArch64 native SIMD programs",
        "cases": len(rows(UNIT / "cases.jsonl")), "gate": read(AUDIT / "gate.json"),
        "workspace": read(AUDIT / "workspace.json"), "retained": read(AUDIT / "retained.json"),
        "affected_gates": read(AUDIT / "affected-gates.json"),
        "shadows": read(AUDIT / "shadows.json"), "bench": read(AUDIT / "bench.json"),
        "coverage": coverage, "native_contracts": contracts,
        "native_dispatch_inventory": dispatch,
        "final_retained_rust": read(final_replay_path) if final_replay_path.exists() else None,
        "map_adapters": len(read(AUDIT / "measured-port-map.json")["ports"]),
        "source_sha256": {name: digest(ROOT / name) for name in sources}})


def main():
    """Run isolated phases so loaded DLLs never block subsequent compilation."""
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("workspace", "retained", "unit", "bench", "map", "affected-gates", "final-rust", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
        return
    preserve()
    if args.phase:
        if args.phase == "bench":
            write(AUDIT / "bench.json", json.loads(run("rust-anything", "bench", UNIT, "--json", log="bench")))
        else:
            {"workspace": workspace, "retained": retained, "unit": unit_check, "map": measured_map, "report": report, "affected-gates": affected_gates, "final-rust": final_rust}[args.phase]()
        return
    for phase in ("workspace", "retained", "unit", "affected-gates", "bench", "map", "final-rust"):
        output = run(sys.executable, __file__, "--phase", phase, log="phase-" + phase)
        print(output, end="", flush=True)
    report()


if __name__ == "__main__":
    main()
