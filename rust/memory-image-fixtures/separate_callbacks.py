"""Separate callback fixtures without changing any expected observation."""

import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Archive the first recording, rerecord natively, and require identical expected bytes."""
    for source, name in ((ROOT / "rust/reference/memory_image.py", "initial-reference.py"),
                         (HERE / "recording-seal.json", "initial-recording-seal.json"),
                         (ROOT / "rust/memory-image-unit/cases.jsonl", "initial-cases.jsonl"),
                         (ROOT / "rust/memory-image-unit/recorded-from.json", "initial-recorded-from.json")):
        assert not (HERE / name).exists()
        shutil.copyfile(source, HERE / name)
    path = ROOT / "rust/reference/memory_image.py"
    text = path.read_text(encoding="utf-8")
    start, end = text.index("    def write(owner"), text.index("    def actions():")
    text = text[:start] + "    install(ctx, t, arg, events, base)\n\n" + text[end:]
    text = text.replace("from aarch64_dataflow import _native, _node", "from aarch64_dataflow import _native, _node\nfrom memory_image_callbacks import install")
    path.write_text(text, encoding="utf-8")
    (HERE / "recording-seal.json").unlink()
    subprocess.run([sys.executable, HERE / "record.py"], cwd=ROOT, check=True)
    assert (HERE / "initial-cases.jsonl").read_bytes() == (ROOT / "rust/memory-image-unit/cases.jsonl").read_bytes()
    print("Separated callback fixture; every expected byte unchanged", flush=True)


if __name__ == "__main__":
    main()
