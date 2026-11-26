"""Add full tail-image coverage without changing any existing recorded case."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys


def main():
    """Re-record with one additional input and verify the exact earlier byte prefix."""
    root = Path(__file__).resolve().parents[2]
    here = Path(__file__).resolve().parent
    unit = root / "rust/libc-stubs-unit"
    audit = root / "rust/libc-stubs-integration/tail-coverage"
    audit.mkdir(exist_ok=True)
    for path in (here / "recording-seal.json", here / "inputs.jsonl", unit / "cases.jsonl", unit / "recorded-from.json"):
        shutil.copyfile(path, audit / path.name)
    old = (unit / "cases.jsonl").read_bytes()
    lines = (here / "inputs.jsonl").read_text(encoding="utf-8").splitlines()
    arg = json.loads(json.loads(lines[0])["args"][0])
    arg.update(op="slice", index=65536, size=65536)
    lines.append(json.dumps(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))])))
    (here / "inputs.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")
    result = subprocess.run([sys.executable, str(here / "tool.py"), "record", "--inputs", str(here / "inputs.jsonl")], cwd=root)
    assert result.returncode == 0
    assert (unit / "cases.jsonl").read_bytes().startswith(old)
    sys.path.insert(0, str(root / "rust/reference"))
    from libc_stubs import scenario
    cases = [json.loads(line) for line in (unit / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    for _ in range(2):
        for case in cases: assert scenario(*case["args"]) == case["ok"]
    seal = json.loads((here / "recording-seal.json").read_text())
    seal.update(cases=len(cases), inputs=len(lines), original_case_bytes_preserved=True)
    for name in seal["sha256"]:
        seal["sha256"][name] = hashlib.sha256((root / name).read_bytes()).hexdigest()
    (here / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n")
    manifest = unit / "rust-anything.json"
    data = json.loads(manifest.read_text())
    data["size_sources"] = ["../reference/libc_stubs.py", "../oracle-native/triton-pinned/src/libtriton/stubs/aarch64-libc.cpp"]
    manifest.write_text(json.dumps(data, indent=2) + "\n")
    print(f"All {len(cases)} native cases repeat twice; earlier case bytes remain an exact prefix")


if __name__ == "__main__":
    main()
