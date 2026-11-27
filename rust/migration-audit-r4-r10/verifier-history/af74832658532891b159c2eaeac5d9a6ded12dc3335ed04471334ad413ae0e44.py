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


def source_pin(native_only=False):
    """Fingerprint sources/recordings and native binaries, separating native replay from Rust edits."""
    pin = PREVIOUS.source_pin()
    pin["rust/migration-audit-r4-r10/verify.py"] = digest(Path(__file__))
    for folder in (ROOT / "rust/vendor/capstone", ROOT / "rust/vendor/capstone-sys"):
        for path in folder.rglob("*"):
            if path.is_file() and path.suffix in {".rs", ".c", ".h", ".inc", ".toml"}:
                pin[path.relative_to(ROOT).as_posix()] = digest(path)
    if native_only:
        pin = {name: value for name, value in pin.items() if name.startswith("rust/reference/")
               or name.endswith(("/cases.jsonl", "/rust-anything.json", "/recorded-from.json", ".pyd", ".dll"))
               or name == "rust/migration-audit-r4-r10/verify.py"}
        # New adapters may be recorded while independent retained native replay runs.
        pin = {name: value for name, value in pin.items() if not ("-unit/" in name and Path(name).parts[1] not in RETAINED)}
    return pin


def artifact_pin():
    """Fingerprint rebuilt debug modules independently from all source and native identities."""
    return {f"target/debug/{tomllib.loads((u / 'Cargo.toml').read_text(encoding='utf-8-sig'))['package']['name'].replace('-', '_')}.dll":
            digest(ROOT / "target/debug" / (tomllib.loads((u / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"].replace("-", "_") + ".dll"))
            for u in unit_paths()}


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
    if name in {"solver-unit", "synthesis-unit", "llvm-unit", "arm-instruction-forms-unit"} | PREVIOUS.NEW_UNITS:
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
    if name not in RETAINED:
        raise RuntimeError(f"Adapter is not retained: {name}")
    if side == "native":
        return native_unit(name)
    PREVIOUS.AUDIT = AUDIT
    return PREVIOUS.rust_replay(ROOT / "rust" / name)


def replay(side):
    """Replay all retained adapters and bind results to unchanged sources/artifacts."""
    native = side == "native"
    pin = source_pin(native_only=native)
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
    assert source_pin(native_only=native) == pin, "Sources changed during replay"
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
    parser.add_argument("--phase", choices=("preserve", "native", "rust"))
    parser.add_argument("--worker", choices=("native", "rust"))
    parser.add_argument("--unit")
    parser.add_argument("--run-folder", type=Path)
    arguments = parser.parse_args()
    if arguments.run_folder:
        AUDIT = arguments.run_folder.resolve()
        assert AUDIT.is_relative_to(HERE)
    if arguments.worker:
        print(json.dumps(worker(arguments.worker, arguments.unit)))
    elif arguments.phase == "preserve":
        write(HERE / "preservation.json", preserve())
        print("verified historical evidence preservation")
    else:
        replay(arguments.phase)


if __name__ == "__main__":
    main()
