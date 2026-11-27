"""Verify R04–R10 while retaining every earlier recording, receipt and native source pin."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PREVIOUS_HERE = ROOT / "rust/migration-audit-r1-r3"
SPEC = importlib.util.spec_from_file_location("audit_previous_read_only", PREVIOUS_HERE / "verify.py")
PREVIOUS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PREVIOUS)
read, rows, digest = PREVIOUS.read, PREVIOUS.rows, PREVIOUS.digest
AUDIT = HERE
OLD = read(PREVIOUS_HERE / "validation.json")
RETAINED = sorted(Path(name).parent.name for name in OLD["source_sha256"]
                  if name.endswith("-unit/rust-anything.json"))
NEW = ("ast-lowlevel-unit", "decoder-alignment-unit", "lifetime-audit-unit",
       "metadata-bytes-unit", "value-container-unit")


def write(path, value):
    """Preserve replaced attempts by hash before writing a new milestone receipt."""
    PREVIOUS.write(Path(path), value)


def unit_paths():
    """Return exactly the 91 adapters completed before this authorization."""
    assert len(RETAINED) == 91
    return [ROOT / "rust" / name for name in RETAINED]


def preserve():
    """Check immutable historical evidence and archive source changes authorized by this audit."""
    baseline = read(PREVIOUS_HERE / "baseline.json")
    archived = {}
    for name, wanted in baseline["files"].items():
        original = ROOT / name
        if name in PREVIOUS.APPROVED_EVIDENCE_SOURCE:
            original = PREVIOUS_HERE / "before" / name
        if digest(original) == wanted:
            continue
        parts = Path(name).parts
        authorized = ((len(parts) > 3 and parts[0] == "rust" and parts[1].endswith("-unit")
                       and parts[2] == "src" and name.endswith(".rs"))
                      or name == "rust/vendor/capstone/Cargo.toml")
        if not authorized:
            raise RuntimeError(f"Historical evidence changed: {name}")
        target = HERE / "before" / name
        if not target.exists():
            raw = subprocess.check_output(["git", "show", "HEAD:" + name], cwd=ROOT)
            if hashlib.sha256(raw).hexdigest() != wanted:
                # Git's normalized blobs may need the original Windows checkout's
                # line endings to reconstruct the exact previously sealed bytes.
                raw = raw.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
                if hashlib.sha256(raw).hexdigest() != wanted:
                    raise RuntimeError(f"Cannot recover exact historical source: {name}")
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(raw)
        if digest(target) != wanted:
            raise RuntimeError(f"Historical source archive changed: {name}")
        archived[name] = wanted
    for name, wanted in OLD["source_sha256"].items():
        if name.endswith(("/cases.jsonl", "/recorded-from.json", "/rust-anything.json")) or name.startswith("rust/reference/"):
            if digest(ROOT / name) != wanted:
                raise RuntimeError(f"R01–R03 source/recording changed: {name}")
    old_lock = tomllib.loads((PREVIOUS_HERE / "before-Cargo.lock").read_text(encoding="utf-8-sig"))["package"]
    current = {(p["name"], p["version"]): p for p in tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))["package"]}
    for package in old_lock:
        value = current[(package["name"], package["version"])]
        if package["name"] == "capstone-sys":
            assert value["version"] == "0.18.0" and "source" not in value and "checksum" not in value
            continue
        if any(package.get(field) != value.get(field) for field in ("source", "checksum")):
            raise RuntimeError(f"Dependency pin changed: {package['name']}")
    return dict(passed=True, historical_files=len(baseline["files"]), retained_adapters=91,
                archived_authorized_source=archived, retained_cases=sum(len(rows(u / "cases.jsonl")) for u in unit_paths()),
                dependency_exception="capstone-sys 0.18.0 registry source becomes verified local bindings plus Capstone 5.0.7; all versions unchanged")


def source_pin(native_only=False, include_new=True):
    """Fingerprint sources/recordings and native binaries, separating native replay from Rust edits."""
    pin = PREVIOUS.source_pin()
    pin["rust/migration-audit-r4-r10/verify.py"] = digest(Path(__file__))
    for folder in (ROOT / "rust/vendor/capstone", ROOT / "rust/vendor/capstone-sys"):
        for path in folder.rglob("*"):
            if path.is_file() and path.suffix in {".rs", ".c", ".h", ".inc", ".toml"}:
                pin[path.relative_to(ROOT).as_posix()] = digest(path)
    if include_new:
        for name in ("ast-lowlevel", "lifetime-audit", "metadata-bytes", "value-container"):
            folder = ROOT / "rust" / (name + "-fixtures")
            paths = [*(folder / "native").glob("*.cpp"), *(folder / "native").glob("*.hpp"),
                     *(folder / "native").glob("CMakeLists.txt"),
                     *(folder / "native-build/Release").glob("*.pyd"),
                     *(folder / "native-build/Release").glob("*.dll"),
                     *(folder.glob("recording-seal.json"))]
            pin.update({path.relative_to(ROOT).as_posix(): digest(path) for path in paths})
    if not include_new:
        new_references = {"rust/reference/" + read(ROOT / "rust" / name / "rust-anything.json")["unit"] for name in NEW}
        pin = {name: value for name, value in pin.items() if name not in new_references
               and not any(name.startswith("rust/" + unit + "/") for unit in NEW)}
    if native_only:
        pin = {name: value for name, value in pin.items() if name.startswith("rust/reference/")
               or name.endswith(("/cases.jsonl", "/rust-anything.json", "/recorded-from.json", ".pyd", ".dll"))
               or name == "rust/migration-audit-r4-r10/verify.py"}
        # New adapters may be recorded while independent retained native replay runs.
        pin = {name: value for name, value in pin.items() if not ("-unit/" in name and Path(name).parts[1] not in RETAINED)}
    return pin


def artifact_pin(selected=None):
    """Fingerprint rebuilt debug modules independently from all source and native identities."""
    return {f"target/debug/{tomllib.loads((u / 'Cargo.toml').read_text(encoding='utf-8-sig'))['package']['name'].replace('-', '_')}.dll":
            digest(ROOT / "target/debug" / (tomllib.loads((u / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"].replace("-", "_") + ".dll"))
            for u in (selected if selected is not None else unit_paths())}


def run(*arguments, log=None):
    """Execute a checked subprocess with independent logs under this milestone."""
    result = subprocess.run(list(map(str, arguments)), cwd=ROOT,
                            env=dict(os.environ, PYTHONIOENCODING="utf-8"),
                            capture_output=True, encoding="utf-8", errors="replace")
    if log:
        path = AUDIT / "logs" / (log + ".log")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{log}: exit {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def native_unit(name):
    """Independently call the original implementation for every immutable historical case."""
    unit = ROOT / "rust" / name
    if name in {"solver-unit", "synthesis-unit", "llvm-unit", "arm-instruction-forms-unit"} | PREVIOUS.NEW_UNITS | set(NEW):
        sys.path.insert(0, str(ROOT / "rust/reference"))
        manifest = read(unit / "rust-anything.json")
        functions = {export["name"]: getattr(importlib.import_module(Path(export["file"]).stem), export["name"])
                     for export in manifest["exports"]}
        corpus = rows(unit / "cases.jsonl")
        for index, case in enumerate(corpus, 1):
            actual = functions[case["fn"]](*case["args"])
            if actual != case["ok"]:
                raise RuntimeError(f"Native mismatch {name}, case {index}")
        return dict(native=len(corpus), binary_pin_rebindings=0)
    PREVIOUS.preserve = preserve
    return PREVIOUS.legacy().native_replay(name.removesuffix("-unit").replace("-", "_"))


def worker(side, name):
    """Replay one requested side in a process with its own matching runtime and native DLLs."""
    if name not in set(RETAINED) | set(NEW):
        raise RuntimeError(f"Adapter is not retained: {name}")
    if side == "native":
        return native_unit(name)
    handles = [os.add_dll_directory(str(path)) for path in (
        ROOT / "target/solver-native/z3-4.13.3-x64-win/bin",
        ROOT / "target/solver-native/bitwuzla-shared",
        ROOT / "target/llvm-native/clang+llvm-20.1.8-x86_64-pc-windows-msvc/bin",
        Path(sys.base_prefix),
    ) if os.name == "nt" and path.exists()]
    PREVIOUS.AUDIT = AUDIT
    return PREVIOUS.rust_replay(ROOT / "rust" / name)


def new_units():
    """Independently replay both original and rebuilt Rust for every newly delivered adapter."""
    selected = [ROOT / "rust" / name for name in NEW]
    pin = source_pin()
    artifacts = artifact_pin(selected)
    run_id = hashlib.sha256(json.dumps(dict(sources=pin, artifacts=artifacts), sort_keys=True).encode()).hexdigest()
    folder = HERE / "new" / run_id[:16]
    folder.mkdir(parents=True, exist_ok=True)
    write(folder / "source-pin.json", dict(run_id=run_id, source_sha256=pin, artifact_sha256=artifacts))
    result = {}
    for unit in selected:
        value = {}
        for side in ("native", "rust"):
            value.update(json.loads(run(PREVIOUS.runtime(unit), __file__, "--worker", side, "--unit", unit.name,
                                        "--run-folder", folder, log="new-" + side + "-" + unit.name)))
        assert value["native"] == value["total"] == value["rust"] and value["rust_failed"] == 0, value
        result[unit.name] = value
        write(folder / (unit.name + ".json"), value)
        print(f"new {unit.name}: {value['total']}/{value['total']}", flush=True)
    assert source_pin() == pin and artifact_pin(selected) == artifacts
    value = dict(passed=True, run_id=run_id, adapters=len(result), cases=sum(v["total"] for v in result.values()),
                 replays=result, source_sha256=pin, artifact_sha256=artifacts)
    write(folder / "summary.json", value)
    write(HERE / "latest-new.json", dict(folder=folder.relative_to(ROOT).as_posix(), run_id=run_id))


def current_worker(name):
    """Reuse the prior native MOV recorder against this milestone's unchanged conflict inputs."""
    filename = "current_upstream.py" if name == "aarch64-simd-unit" else "current_arm_forms.py"
    helper = PREVIOUS.module("current_mov_read_only", PREVIOUS_HERE / filename)
    helper.HERE = HERE
    sys.argv = [str(PREVIOUS_HERE / filename), "--run", str(AUDIT)]
    helper.main()


def current_target():
    """Re-record and resolve only the previously authorized 168 MOV behavior changes."""
    rust_folder = ROOT / read(HERE / "latest-rust.json")["folder"]
    rust = read(rust_folder / "summary.json")
    native_folder = ROOT / read(HERE / "latest-native.json")["folder"]
    native = read(native_folder / "summary.json")
    assert native["passed"] and native["cases"] == rust["cases"] == 385516
    assert source_pin(include_new=False) == rust["source_sha256"], "Retained source replay is stale"
    new_references = {"rust/reference/" + read(ROOT / "rust" / name / "rust-anything.json")["unit"] for name in NEW}
    for name, wanted in native["source_sha256"].items():
        if name in new_references:
            continue
        if name == "rust/migration-audit-r4-r10/verify.py":
            assert digest(HERE / "verifier-history" / (wanted + ".py")) == wanted
        else:
            assert digest(ROOT / name) == wanted, name
    assert artifact_pin() == rust["artifact_sha256"]
    expected = {"aarch64-simd-unit": 162, "arm-instruction-forms-unit": 6}
    assert rust["differences"] == expected
    supplements = {}
    for name, count in expected.items():
        run(PREVIOUS.CURRENT_PYTHON, __file__, "--current-native", name, "--run-folder", rust_folder,
            log="current-native-" + name)
        seal = read(rust_folder / "current-upstream" / (name + ".json"))
        assert seal["passed"] and seal["native_repeats"] == 2 and seal["current_native_matches"] == count
        for filename, wanted in seal["files"].items():
            assert digest(Path(filename)) == wanted, filename
        conflicts = read(rust_folder / "conflicts" / (name + ".json"))["mismatches"]
        observations = rows(rust_folder / "current-upstream" / (name + ".jsonl"))
        old_path = ROOT / OLD["run"] / "current-upstream" / (name + ".jsonl")
        assert observations == rows(old_path), "Changes exceed the previously authorized MOV outputs"
        by_index = {row["historical_index"]: row for row in observations}
        assert len(by_index) == count
        for conflict in conflicts:
            observed = by_index[conflict["index"]]
            assert observed["args"] == conflict["args"] and observed["fn"] == conflict["fn"]
            assert {"ok": observed["ok"]} == conflict["actual"] != conflict["expected"]
        supplements[name] = dict(cases=count, native_repeats=2,
                                 seal=(rust_folder / "current-upstream" / (name + ".json")).relative_to(ROOT).as_posix())
    assert source_pin(include_new=False) == rust["source_sha256"], "Sources changed during current-native replay"
    assert artifact_pin() == rust["artifact_sha256"]
    value = dict(passed=True, retained_adapters=91, historical_native_exact_matches=385516,
                 historical_rust_original_expected_matches=385348, authorized_mov_rerecorded_inputs=168,
                 current_target_exact_matches=385516, historical_raw_replay_remains_false=not rust["passed"],
                 supplements=supplements, rust_run=rust_folder.relative_to(ROOT).as_posix(),
                 native_run=native_folder.relative_to(ROOT).as_posix(),
                 source_sha256=rust["source_sha256"], artifact_sha256=rust["artifact_sha256"])
    write(HERE / "current-target-resolution.json", value)
    print("verified current target: 385516/385516; historical 168 conflicts retained", flush=True)


def replay(side):
    """Replay all retained adapters and bind results to unchanged sources/artifacts."""
    native = side == "native"
    pin = source_pin(native_only=native, include_new=False)
    artifacts = {} if native else artifact_pin()
    run_id = hashlib.sha256(json.dumps(dict(sources=pin, artifacts=artifacts), sort_keys=True).encode()).hexdigest()
    folder = HERE / side / run_id[:16]
    folder.mkdir(parents=True, exist_ok=True)
    write(folder / "source-pin.json", dict(run_id=run_id, source_sha256=pin, artifact_sha256=artifacts))

    def one(unit):
        path = folder / (unit.name + ".json")
        if path.exists() and read(path).get("run_id") == run_id:
            return unit.name, read(path)
        output = run(PREVIOUS.runtime(unit), __file__, "--worker", side, "--unit", unit.name,
                     "--run-folder", folder, log=side + "-" + unit.name)
        value = json.loads(output)
        expected = len(rows(unit / "cases.jsonl"))
        assert value["native" if native else "total"] == expected
        value["run_id"] = run_id
        write(path, value)
        print(f"{side} {unit.name}: {expected}", flush=True)
        return unit.name, value

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = dict(pool.map(one, unit_paths()))
    assert source_pin(native_only=native, include_new=False) == pin, "Sources changed during replay"
    if not native:
        assert artifact_pin() == artifacts, "Rust artifacts changed during replay"
    differences = {} if native else {name: value["rust_failed"] for name, value in results.items() if value["rust_failed"]}
    if not native and differences != {"aarch64-simd-unit": 162, "arm-instruction-forms-unit": 6}:
        raise RuntimeError(f"Unexpected retained Rust conflicts: {differences}")
    value = dict(passed=native or not differences, run_id=run_id, adapters=len(results),
                 cases=sum(len(rows(unit / "cases.jsonl")) for unit in unit_paths()),
                 differences=differences, replays=results, source_sha256=pin, artifact_sha256=artifacts,
                 conflicts_note="Raw historical expectations retained; the 168 authorized MOV changes resolve separately against current native.")
    write(folder / "summary.json", value)
    write(HERE / ("latest-" + side + ".json"), dict(folder=folder.relative_to(ROOT).as_posix(), run_id=run_id))
    print(f"verified {side}: {len(results)} adapters, {value['cases']} cases", flush=True)


def main():
    """Run an independently resumable preservation or original/Rust replay phase."""
    global AUDIT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--phase", choices=("preserve", "native", "rust", "new", "current"))
    parser.add_argument("--worker", choices=("native", "rust"))
    parser.add_argument("--current-native", choices=("aarch64-simd-unit", "arm-instruction-forms-unit"))
    parser.add_argument("--unit")
    parser.add_argument("--run-folder", type=Path)
    arguments = parser.parse_args()
    archive = HERE / "verifier-history" / (digest(Path(__file__)) + ".py")
    archive.parent.mkdir(exist_ok=True)
    if not archive.exists():
        shutil.copyfile(__file__, archive)
    if arguments.run_folder:
        AUDIT = arguments.run_folder.resolve()
        assert AUDIT.is_relative_to(HERE)
    if arguments.current_native:
        current_worker(arguments.current_native)
    elif arguments.worker:
        print(json.dumps(worker(arguments.worker, arguments.unit)))
    elif arguments.phase == "preserve":
        write(HERE / "preservation.json", preserve())
        print("verified historical evidence preservation")
    elif arguments.phase == "new":
        new_units()
    elif arguments.phase == "current":
        current_target()
    else:
        replay(arguments.phase)


if __name__ == "__main__":
    main()
