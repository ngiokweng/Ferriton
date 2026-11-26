"""Record and seal the original's manual symbolic assignment observations."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/symbolic-assignment-integration"
UNIT = ROOT / "rust/symbolic-assignment-unit"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Bridge once, record ground truth and repeat each recorded input twice."""
    assert not (HERE / "recording-seal.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import symbolic_assignment
    for arch in range(4):
        arg = dict(arch=arch, mode=0, seed=1, action=0, hook=0, entry=0)
        print(arch, symbolic_assignment.scenario(json.dumps(arg))[:200], flush=True)
    for command in (["analyze", ROOT / "rust/reference", "--json"], ["bridge", ROOT / "rust/reference", "symbolic_assignment.py", "--name", "ferriton-symbolic-assignment", "--out", UNIT], ["record", UNIT, "--inputs", HERE / "inputs.jsonl"]):
        if command[0] == "bridge" and (UNIT / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (AUDIT / (command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines() if line]
    for repeat in range(2):
        for case in cases: assert symbolic_assignment.scenario(*case["args"]) == case["ok"], case["args"]
        print(f"Native repeat {repeat + 1}: {len(cases)} exact", flush=True)
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/symbolic_assignment.py", ROOT / "rust/reference/symbolic_assignment_callbacks.py", HERE / "inputs.jsonl"]
    (HERE / "recording-seal.json").write_text(json.dumps(dict(cases=len(cases), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n")


if __name__ == "__main__":
    main()
