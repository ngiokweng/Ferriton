"""Seal repeated pinned-native truth before implementing block simplification."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/block-simplification-unit"
AUDIT = ROOT / "rust/block-simplification-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Probe, analyze, bridge, record, repeat and fingerprint the native corpus."""
    assert not (HERE / "recording-seal.json").exists(), "Never overwrite native truth"
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import block_simplification as original
    requests = [json.loads(line) for line in (HERE / "inputs.jsonl").read_text().split("\n") if line]
    for index in range(len(original._programs())):
        arg = json.dumps(dict(program=index, padding=False, seed=0, hook=0))
        output = json.loads(original.scenario(arg))
        print(index, original._programs()[index]["name"], str(output["outputs"])[:200], flush=True)
    commands = [["analyze", ROOT / "rust/reference", "--json"]]
    if not (UNIT / "rust-anything.json").exists():
        commands.append(["bridge", ROOT / "rust/reference", "block_simplification.py", "--name", "ferriton-block-simplification", "--out", UNIT])
    commands.append(["record", UNIT, "--inputs", HERE / "inputs.jsonl"])
    for command in commands:
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (AUDIT / (command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stderr + result.stdout)
        if command[0] == "analyze":
            (AUDIT / "analysis.json").write_text(result.stdout, encoding="utf-8")
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for repeat in range(2):
        for case in cases:
            assert original.scenario(*case["args"]) == case["ok"], case["args"]
        print(f"Native pass {repeat + 1}: {len(cases)} exact", flush=True)
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/block_simplification.py", HERE / "programs.json", HERE / "inputs.jsonl"]
    seal = dict(cases=len(cases), native_repeats=2, sha256={p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
