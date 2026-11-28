"""Reproduce R11 native repeats, exact diff, shadows, benchmark and gate receipts."""

import argparse
import hashlib
import importlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
UNIT = Path(__file__).resolve().parent
OUT = ROOT / "rust/libc-stubs-execution-integration"
FIXTURES = ROOT / "rust/libc-stubs-execution-fixtures"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(name, value):
    path = OUT / name
    data = (json.dumps(value, indent=2) + "\n").encode()
    if path.exists() and path.read_bytes() != data:
        previous = OUT / "history" / (path.stem + "-" + digest(path) + path.suffix)
        previous.parent.mkdir(exist_ok=True)
        shutil.copyfile(path, previous)
    path.write_bytes(data)


def source_pin():
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__),
             ROOT / "rust/reference/libc_stubs_execution.py", UNIT / "cases.jsonl",
             FIXTURES / "inputs.jsonl", UNIT / "Cargo.toml"}
    for folder in (ROOT / "rust").glob("*-core"):
        paths.add(folder / "Cargo.toml")
        paths.update(folder.rglob("*.rs"))
    for folder in (ROOT / "rust").glob("*-unit/src"):
        paths.update(folder.rglob("*.rs"))
    return {path.relative_to(ROOT).as_posix(): digest(path) for path in sorted(paths)}


def command(name, args, *, machine=False):
    started = time.perf_counter()
    result = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    (OUT / (name + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    if machine:
        write(name + ".json", json.loads(result.stdout))
    elif result.returncode:
        print(result.stdout + result.stderr)
    if result.returncode: raise RuntimeError(f"{name} exited {result.returncode}; see {OUT / (name + '.log')}")
    print(f"{name}: passed ({time.perf_counter() - started:.2f}s)", flush=True)


def native_repeats():
    sys.path.insert(0, str(ROOT / "rust/reference"))
    native = importlib.import_module("libc_stubs_execution")
    t, _ = native._native()
    image = ROOT / "rust/arm-context-core/src/stubs/aarch64-libc.bin"
    symbols_source = ROOT / "rust/arm-context-core/src/stubs/symbols.rs"
    symbols = [(name, int(offset, 16)) for name, offset in re.findall(r'\("([^"]+)", (0x[0-9a-f]+)\)', symbols_source.read_text(encoding="utf-8"))]
    assert t.STUBS.AARCH64.LIBC.code == image.read_bytes()
    assert list(t.STUBS.AARCH64.LIBC.symbols.items()) == symbols
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    summaries = []
    for repeat in range(2):
        names, calls, failures = set(), 0, []
        started = time.perf_counter()
        actual_hash = hashlib.sha256()
        for index, case in enumerate(cases):
            actual = native.scenario(*case["args"])
            actual_hash.update(actual.encode("utf-8"))
            if case.get("ok") != actual: failures.append(index)
            result = json.loads(actual)
            if isinstance(result, dict):
                for call in result["calls"]:
                    names.add(call["name"])
                    calls += 1
                    if call["reason"] != "return": failures.append([index, call["name"], call["reason"]])
        summary = dict(cases=len(cases), guest_calls=calls, symbols=sorted(names), failures=failures, output_sha256=actual_hash.hexdigest(), elapsed_seconds=time.perf_counter() - started)
        summaries.append(summary)
        print(f"native repeat {repeat + 1}: {len(cases)} exact cases, {calls} returned calls, {len(names)} symbols", flush=True)
    inventory = json.loads((FIXTURES / "inventory.json").read_text(encoding="utf-8"))
    passed = all(not item["failures"] and item["symbols"] == inventory["symbols"] for item in summaries)
    write("native-repeats.json", dict(passed=passed, repeats=summaries, native_module_sha256=digest(Path(t.__file__)), image_bytes=image.stat().st_size, image_sha256=digest(image), symbols=len(symbols), cases_sha256=digest(UNIT / "cases.jsonl"), inputs_sha256=digest(FIXTURES / "inputs.jsonl"), reference_sha256=digest(ROOT / "rust/reference/libc_stubs_execution.py")))
    assert passed


def shadows():
    if not list((UNIT / "shadow").glob("*shadow.py")):
        command("shadow-generate", ["rust-anything", "shadow", str(UNIT)])
    sys.path.insert(0, str(ROOT / "rust/reference"))
    sys.path.insert(0, str(UNIT / "python"))
    importlib.import_module("libc_stubs_execution")
    importlib.import_module("ferriton_libc_stubs_execution")
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    results = []
    # The generated shadow's branches use old/new plus the RUST_ANYTHING_MODE
    # environment. Its own module is loaded separately for every mode below.
    shadow_path = next((UNIT / "shadow").glob("*shadow.py"))
    for mode in (None, "old", "shadow", "new"):
        if mode is None: os.environ.pop("RUST_ANYTHING_MODE", None)
        else: os.environ["RUST_ANYTHING_MODE"] = mode
        spec = importlib.util.spec_from_file_location("r11_shadow_" + str(mode), shadow_path)
        shadow = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(shadow)
        mismatches = []
        for index, case in enumerate(cases):
            actual = shadow.scenario(*case["args"])
            if actual != case.get("ok"): mismatches.append(index)
        if mode != "old": assert shadow._native is not None
        assert shadow.stats["mismatches"] == 0
        if mode in (None, "shadow"): assert shadow.stats["calls"] == len(cases)
        results.append(dict(mode="default" if mode is None else mode, total=len(cases), mismatches=mismatches, native_loaded=shadow._native is not None, compared=shadow.stats["calls"], comparison_mismatches=shadow.stats["mismatches"]))
        print(f"shadow {mode}: {len(mismatches)} mismatches", flush=True)
    os.environ.pop("RUST_ANYTHING_MODE", None)
    write("shadows.json", dict(passed=all(not item["mismatches"] for item in results), modes=results))
    assert all(not item["mismatches"] for item in results)


def validation(start):
    if source_pin() != start:
        raise RuntimeError("Production changed during libc execution verification")
    names = ("native-repeats", "diff", "shadows", "gate", "bench")
    data = {name: json.loads((OUT / (name + ".json")).read_text(encoding="utf-8")) for name in names}
    passed = data["native-repeats"]["passed"] and data["diff"]["failed"] == 0 and data["shadows"]["passed"] and data["gate"]["passed"]
    inventory = json.loads((FIXTURES / "inventory.json").read_text(encoding="utf-8"))
    write("validation.json", dict(passed=passed, symbols=data["native-repeats"]["symbols"], domain_scenarios=inventory["cases"], recorded_cases=data["diff"]["total"], guest_calls_per_native_repeat=data["native-repeats"]["repeats"][0]["guest_calls"], gate_checks=len(data["gate"]["checks"]), benchmark=data["bench"], benchmark_scope="Full image loading/readback, guest calls, register/memory JSON and bridge. R12 final performance receipts supersede the preserved initial baseline.", source_hashes={str(path.relative_to(ROOT)).replace("\\", "/"): digest(path) for path in (UNIT / "src/port.rs", ROOT / "rust/reference/libc_stubs_execution.py", UNIT / "cases.jsonl", FIXTURES / "inputs.jsonl")}, production_native_dependency=False, native_source="../Triton", behavior_differences=[]))
    result = json.loads((OUT / "validation.json").read_text(encoding="utf-8"))
    result["source_hashes"] = start
    result["evidence_sha256"] = {name + ".json": digest(OUT / (name + ".json")) for name in names}
    write("validation.json", result)
    assert passed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--native-dir", type=Path, default=ROOT / "target/migration-audit-r11-r13/native/triton-baseline/src/libtriton/Release")
    parser.add_argument("--phase", choices=("native", "build", "diff", "shadow", "bench", "gate", "validation", "all"), default="all")
    args = parser.parse_args()
    start = source_pin()
    OUT.mkdir(exist_ok=True)
    os.environ["FERRITON_TRITON_MODULE_DIR"] = str(args.native_dir.resolve())
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PYTHONUTF8"] = "1"
    if not shutil.which("rust-anything"): raise RuntimeError("rust-anything must be on PATH")
    phases = ("native", "build", "diff", "shadow", "bench", "gate", "validation") if args.phase == "all" else (args.phase,)
    for phase in phases:
        if phase == "native": native_repeats()
        elif phase == "shadow":
            if args.phase == "all":
                # Windows cannot replace a .pyd still loaded by this process.
                command("shadow", [sys.executable, str(Path(__file__).resolve()), "--phase", "shadow", "--native-dir", str(args.native_dir)])
            else: shadows()
        elif phase == "validation": validation(start)
        elif phase == "build": command("build", ["rust-anything", "build", str(UNIT)])
        else: command(phase, ["rust-anything", phase, str(UNIT), "--json"], machine=True)


if __name__ == "__main__": main()
