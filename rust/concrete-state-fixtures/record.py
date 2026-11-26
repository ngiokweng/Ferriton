"""Record and independently repeat native transplant ground truth before Rust edits."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/concrete-state-integration"
UNIT = ROOT / "rust/concrete-state-unit"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Bridge once, record the original and seal two exact repeat runs."""
    assert not (HERE / "recording-seal.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import concrete_state
    for arch in range(6):
        arg = dict(arch=arch, mode=0, seed=1, action=0, hook=0, entry=0)
        print(arch, concrete_state.scenario(json.dumps(arg))[:500], flush=True)
    for command in (["analyze", ROOT / "rust/reference", "--json"], ["bridge", ROOT / "rust/reference", "concrete_state.py", "--name", "ferriton-concrete-state", "--out", UNIT], ["record", UNIT, "--inputs", HERE / "inputs.jsonl"]):
        if command[0] == "bridge" and (UNIT / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (AUDIT / (command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines() if line]
    for repeat in range(2):
        for case in cases:
            actual = concrete_state.scenario(*case["args"])
            assert actual == case["ok"], (case["args"], actual, case["ok"])
        print(f"Native repeat {repeat + 1}: {len(cases)} exact", flush=True)
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/concrete_state.py", HERE / "inputs.jsonl", HERE / "native/observe.cpp", HERE / "native-build/Release/_concrete_state_oracle.pyd"]
    (HERE / "recording-seal.json").write_text(json.dumps(dict(cases=len(cases), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n")


if __name__ == "__main__":
    main()
