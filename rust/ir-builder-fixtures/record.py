"""Record and seal the complete IR-builder module before production edits."""

import hashlib
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/ir-builder-unit"
AUDIT = ROOT / "rust/ir-builder-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Record module routes, all post modes and targeted reentry/failure combinations."""
    initial = AUDIT / "callback-extraction/recording-seal.json"
    assert not (HERE / "recording-seal.json").exists() or initial.exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    keys = ("arch", "mode", "seed", "path", "entry", "hook", "shape")
    combinations = set(itertools.product(range(3), range(4), range(3), range(8), range(3), [0], range(3)))
    combinations.update(itertools.product(range(3), range(4), [1], (0, 1, 2, 3, 7), range(3), range(1, 5), range(3)))
    inputs = [dict(zip(keys, row)) for row in sorted(combinations)]
    path = HERE / "inputs.jsonl"
    path.write_text("".join(json.dumps(dict(fn="scenario", args=[json.dumps(row, separators=(",", ":"))])) + "\n" for row in inputs), encoding="utf-8")
    for command in (["analyze", ROOT / "rust/reference", "--json"], ["bridge", ROOT / "rust/reference", "ir_builder.py", "--name", "ferriton-ir-builder", "--out", UNIT], ["record", UNIT, "--inputs", path]):
        if command[0] == "bridge" and (UNIT / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (AUDIT / (command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
        print(command[0] + " passed", flush=True)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from ir_builder import scenario
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    for repeat in range(2):
        for case in cases: assert scenario(*case["args"]) == case["ok"], case["args"]
        print(f"Native repeat {repeat + 1}: {len(cases)} exact", flush=True)
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/ir_builder.py", path, HERE / "native/observe.cpp", HERE / "native/CMakeLists.txt", HERE / "native-build/Release/_ir_builder_oracle.pyd"]
    if initial.exists():
        paths.append(ROOT / "rust/reference/ir_builder_callbacks.py")
        assert (UNIT / "cases.jsonl").read_bytes() == (AUDIT / "callback-extraction/cases.jsonl").read_bytes(), "Callback extraction must preserve every recorded expected byte"
    production = ROOT / "rust/arm-context-core/src"
    before = json.loads(initial.read_text())["production_before"] if initial.exists() else {p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in production.glob("*.rs")}
    (HERE / "recording-seal.json").write_text(json.dumps(dict(cases=len(cases), combinations=len(inputs), native_repeats=2, production_before=before, callback_extraction_preserved_case_bytes=initial.exists(), sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
