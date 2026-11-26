"""Retain the initial binding-error recording and add a complete independent observer."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/concrete-state-unit"
OTHER = ROOT / "rust/concrete-state-integration/complete-record"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Record full snapshots without altering any previously recorded case or reference."""
    assert not (HERE / "complete-seal.json").exists()
    source = ROOT / "rust/reference/concrete_state.py"
    complete = source.with_name("concrete_state_complete.py")
    complete.write_text(source.read_text().replace("def scenario(", "def complete(").replace("target.getSizeOfPathConstraints()", "len(target.getPathConstraints())"), encoding="utf-8")
    inputs = HERE / "complete-inputs.jsonl"
    inputs.write_text((HERE / "inputs.jsonl").read_text().replace('"fn": "scenario"', '"fn": "complete"'), encoding="utf-8")
    for name in ("cases.jsonl", "recorded-from.json", "rust-anything.json"):
        if not (HERE / ("initial-" + name)).exists(): shutil.copyfile(UNIT / name, HERE / ("initial-" + name))
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    for command in (["bridge", ROOT / "rust/reference", complete.name, "--name", "concrete-state-complete-record", "--out", OTHER], ["record", OTHER, "--inputs", inputs]):
        if command[0] == "bridge" and (OTHER / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (HERE / ("complete-" + command[0] + ".log")).write_text(result.stdout + result.stderr)
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from concrete_state_complete import complete as observe
    cases = [json.loads(line) for line in (OTHER / "cases.jsonl").read_text().splitlines() if line]
    for repeat in range(2):
        for case in cases: assert observe(*case["args"]) == case["ok"], case["args"]
        print(f"Complete native repeat {repeat+1}: {len(cases)} exact", flush=True)
    manifest = json.loads((HERE / "initial-rust-anything.json").read_text())
    manifest["unit"] = complete.name
    manifest["exports"] += json.loads((OTHER / "rust-anything.json").read_text())["exports"]
    manifest["size_sources"] = ["../oracle-native/triton-pinned/src/libtriton/context/context.cpp", "../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Cpu.cpp", "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp"]
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (UNIT / "cases.jsonl").write_bytes((HERE / "initial-cases.jsonl").read_bytes() + (OTHER / "cases.jsonl").read_bytes())
    shutil.copyfile(OTHER / "recorded-from.json", UNIT / "recorded-from.json")
    paths = [complete, inputs, OTHER / "cases.jsonl", OTHER / "recorded-from.json", UNIT / "cases.jsonl", UNIT / "recorded-from.json", UNIT / "rust-anything.json"]
    (HERE / "complete-seal.json").write_text(json.dumps(dict(cases=len(cases), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n")
    print(observe(json.dumps(dict(arch=0, mode=0, seed=1, hook=0, action=0, entry=0)))[:1800])


if __name__ == "__main__":
    main()
