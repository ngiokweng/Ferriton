"""Repeat source alignment, native replay and strict rust-anything decoder acceptance."""

import argparse
import hashlib
import importlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
UNIT = ROOT / "rust/decoder-alignment-unit"
PYTHON = ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"


def digest(path):
    """Return an exact file's SHA256 fingerprint."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def write(name, value):
    """Preserve an earlier attempt before writing a current validation receipt."""
    path = HERE / name
    if path.exists():
        history = HERE / "history" / (path.stem + "-" + digest(path) + path.suffix)
        history.parent.mkdir(exist_ok=True)
        if not history.exists():
            shutil.copyfile(path, history)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def run(*arguments):
    """Run the strict tool against the matching native Python and retain stdout/stderr."""
    env = dict(os.environ, PYO3_PYTHON=str(PYTHON), PYTHONIOENCODING="utf-8")
    env["PATH"] = str(PYTHON.parent) + os.pathsep + env["PATH"]
    result = subprocess.run([str(TOOL), *map(str, arguments)], cwd=ROOT, env=env,
                            capture_output=True, encoding="utf-8", errors="replace")
    log = HERE / (str(arguments[0]) + "-tool.log")
    log.write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{arguments[0]} failed: {result.stderr[-5000:]}")
    return result.stdout


def cases():
    """Read immutable LF-delimited characterization records."""
    return [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]


def source():
    """Verify all vendored C files against the exact release archive manifest and ABI headers."""
    manifest = json.loads((HERE / "source-manifest.json").read_text(encoding="utf-8"))
    base = ROOT / "rust/vendor/capstone-sys/capstone"
    for name, wanted in manifest["files"].items():
        assert digest(base / name) == wanted, name
    bindings = json.loads((HERE / "binding-manifest.json").read_text(encoding="utf-8"))
    for name, wanted in bindings["unmodified_upstream_files"].items():
        assert digest(base.parent / name) == wanted, name
    native = ROOT / "rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include/capstone"
    headers = ["arm.h", "arm64.h", "capstone.h", "platform.h"]
    for name in headers:
        assert (native / name).read_text() == (base / "include/capstone" / name).read_text(), name
    alignment = dict(passed=True, commit=manifest["commit"], version="5.0.7",
                     vendored_files=len(manifest["files"]), matching_native_headers=headers,
                     native_header_comparison="exact text, CRLF/LF ignored",
                     manifest_sha256=digest(HERE / "source-manifest.json"),
                     binding_manifest_sha256=digest(HERE / "binding-manifest.json"))
    write("source-validation.json", alignment)
    return alignment


def native():
    """Replay every recording twice through the original CPU implementation."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from decoder_alignment import scenario
    records = cases()
    for _ in range(2):
        for case in records:
            assert scenario(*case["args"]) == case["ok"], case["args"]
    value = dict(passed=True, scenarios=len(records), repeats=2,
                 cases_sha256=digest(UNIT / "cases.jsonl"),
                 reference_sha256=digest(ROOT / "rust/reference/decoder_alignment.py"),
                 native_sha256=digest(ROOT / "rust/oracle-native/triton.pyd"),
                 capstone_sha256=digest(ROOT / "rust/oracle-native/capstone.dll"))
    write("native-replay.json", value)


def checks():
    """Rebuild, compare every case and run the complete strict gate and benchmark."""
    run("build", UNIT)
    for command in ("diff", "gate", "bench"):
        value = json.loads(run(command, UNIT, "--json"))
        write(command + ".json", value)
        if command == "diff":
            assert value["failed"] == 0 and value["passed"] == value["total"], value
        elif command == "gate":
            assert value["passed"], value


def shadows():
    """Replay all four shadow modes with result and mismatch-counter assertions."""
    run("shadow", UNIT)
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python"), str(ROOT / "rust/reference")]
    records = cases()
    results = {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_DECODER_ALIGNMENT"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[switch] = "original"
        sys.modules.pop("ferriton_decoder_alignment_shadow", None)
        module = importlib.import_module("ferriton_decoder_alignment_shadow")
        for case in records:
            assert getattr(module, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert module.stats["mismatches"] == 0, module.stats
        results[mode] = dict(cases=len(records), **module.stats)
    write("shadows.json", results)


def main():
    """Run one selected verification phase, keeping native and Rust evidence independently repeatable."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("source", "native", "checks", "shadows"), required=True)
    arguments = parser.parse_args()
    globals()[arguments.phase]()
    print("verified", arguments.phase, flush=True)


if __name__ == "__main__":
    main()
