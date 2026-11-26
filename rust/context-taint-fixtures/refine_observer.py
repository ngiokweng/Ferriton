"""Separate caught callback failures from the scenario's exported result."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/context-taint-unit"
RECORD = ROOT / "rust/context-taint-integration/complete-record"


def main():
    """Refresh source provenance only after confirming every expected byte is identical."""
    assert not (HERE / "observer-seal.json").exists()
    reference = ROOT / "rust/reference/context_taint_complete.py"
    shutil.copyfile(reference, HERE / "initial-complete-reference.py")
    shutil.copyfile(UNIT / "recorded-from.json", HERE / "complete-recorded-from.json")
    source = reference.read_text(encoding="utf-8")
    start, end = source.index("        def callback(owner, register):"), source.index('        capture("callback",', source.index("        def callback(owner, register):"))
    source = source[:start] + '        install(ctx, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, arg["entry"], events, work)\n' + source[end:]
    source = source.replace("from aarch64_dataflow import _native", "from aarch64_dataflow import _native\nfrom context_taint_callbacks import install")
    reference.write_text(source, encoding="utf-8")
    expected = (RECORD / "cases.jsonl").read_bytes()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    tool = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
    result = subprocess.run([str(tool), "record", str(RECORD), "--inputs", str(HERE / "complete-inputs.jsonl")], capture_output=True, text=True, encoding="utf-8", cwd=ROOT)
    if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    assert (RECORD / "cases.jsonl").read_bytes() == expected
    shutil.copyfile(RECORD / "recorded-from.json", UNIT / "recorded-from.json")
    paths = [reference, ROOT / "rust/reference/context_taint_callbacks.py", UNIT / "recorded-from.json", UNIT / "cases.jsonl"]
    (HERE / "observer-seal.json").write_text(json.dumps(dict(expected_bytes_unchanged=True, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n")


if __name__ == "__main__":
    main()
