"""Separate native callback observation while preserving every initial expected byte."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/concolic-unit"


def main():
    """Retain before-images, extract nested observers, and refresh only source provenance."""
    assert not (HERE / "observer-seal.json").exists()
    reference = ROOT / "rust/reference/concolic.py"
    if not (HERE / "initial-reference.py").exists():
        shutil.copyfile(reference, HERE / "initial-reference.py")
        shutil.copyfile(UNIT / "recorded-from.json", HERE / "initial-recorded-from.json")
    source = reference.read_text(encoding="utf-8")
    start, end = source.index("    def hook(kind):"), source.index("    def capture(name, operation):")
    source = source[:start] + '    install_callbacks(ctx, arg["hook"], phase, events, register_var, t)\n\n' + source[end:]
    source = source.replace("from aarch64_dataflow import _native, _node", "from aarch64_dataflow import _native, _node\nfrom concolic_callbacks import install_callbacks")
    reference.write_text(source, encoding="utf-8")
    expected = (UNIT / "cases.jsonl").read_bytes()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    tool = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
    result = subprocess.run([str(tool), "record", str(UNIT), "--inputs", str(HERE / "inputs.jsonl")], capture_output=True, text=True, encoding="utf-8", cwd=ROOT)
    if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    assert (UNIT / "cases.jsonl").read_bytes() == expected, "Native expected bytes must remain unchanged"
    manifest = json.loads((UNIT / "rust-anything.json").read_text())
    manifest["size_sources"] = ["../oracle-native/triton-pinned/src/libtriton/context/context.cpp", "../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp", "../oracle-native/triton-pinned/src/libtriton/engines/symbolic/pathManager.cpp"]
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n")
    paths = [reference, ROOT / "rust/reference/concolic_callbacks.py", UNIT / "recorded-from.json", UNIT / "cases.jsonl"]
    (HERE / "observer-seal.json").write_text(json.dumps(dict(expected_bytes_unchanged=True, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n")


if __name__ == "__main__":
    main()
