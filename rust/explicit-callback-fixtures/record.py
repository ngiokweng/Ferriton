"""Record and seal pinned native callback behavior before production edits."""

import hashlib
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/explicit-callback-unit"
AUDIT = ROOT / "rust/explicit-callback-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Capture every declared combination, then repeat the native recording twice."""
    assert not (HERE / "recording-seal.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    bounds = dict(arch=4, operand=5, kind=5, hook=7, state=3, entry=2)
    inputs = [dict(zip(bounds, row)) for row in itertools.product(*map(range, bounds.values()))]
    path = HERE / "inputs.jsonl"
    path.write_text("".join(json.dumps(dict(fn="scenario", args=[json.dumps(row, separators=(",", ":"))])) + "\n" for row in inputs), encoding="utf-8")
    for command in (["analyze", ROOT / "rust/reference", "--json"], ["bridge", ROOT / "rust/reference", "explicit_callback.py", "--name", "ferriton-explicit-callback", "--out", UNIT], ["record", UNIT, "--inputs", path]):
        if command[0] == "bridge" and (UNIT / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (AUDIT / (command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
        print(command[0] + " passed", flush=True)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from explicit_callback import scenario
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    for repeat in range(2):
        for case in cases: assert scenario(*case["args"]) == case["ok"], case["args"]
        print(f"Native repeat {repeat + 1}: {len(cases)} exact", flush=True)
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/explicit_callback.py", ROOT / "rust/reference/explicit_callback_callbacks.py", path, HERE / "native/observe.cpp", HERE / "native/CMakeLists.txt", HERE / "native-build/Release/_explicit_callback_oracle.pyd"]
    (HERE / "recording-seal.json").write_text(json.dumps(dict(cases=len(cases), combinations=len(inputs), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
