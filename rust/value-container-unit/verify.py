"""Reproduce value-container native evidence, exact diffs, strict gates and shadows."""

import hashlib
import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
FIXTURES = ROOT / "rust/value-container-fixtures"
PYTHON = ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"
SOURCE_TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def write(name, value):
    """Persist a new receipt while preserving distinct earlier attempts."""
    path = FIXTURES / name
    data = (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
    if path.exists() and path.read_bytes() != data:
        history = FIXTURES / "history"
        history.mkdir(exist_ok=True)
        (history / (path.stem + "-" + hashlib.sha256(path.read_bytes()).hexdigest() + path.suffix)).write_bytes(path.read_bytes())
    path.write_bytes(data)


def run(tool, *args):
    """Use the retained Python runtime required by the native observation DLL."""
    environment = dict(os.environ, PYO3_PYTHON=str(PYTHON), PYTHONIOENCODING="utf-8")
    environment["PATH"] = str(PYTHON.parent) + os.pathsep + environment["PATH"]
    result = subprocess.run([str(tool), *map(str, args)], cwd=ROOT, env=environment,
                            capture_output=True, encoding="utf-8", errors="replace")
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def main():
    """Run all module milestone checks without editing the recorded characterization."""
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import value_container
    for _ in range(2):
        for case in cases:
            assert value_container.scenario(*case["args"]) == case["ok"], case["args"]
    write("native-replay.json", dict(passed=True, cases=len(cases), repeats=2))
    run(TOOL, "build", UNIT)
    write("diff.json", json.loads(run(TOOL, "diff", UNIT, "--json")))
    gate = json.loads(run(TOOL, "gate", UNIT, "--json"))
    assert gate["passed"], gate
    write("gate.json", gate)
    write("bench.json", json.loads(run(TOOL, "bench", UNIT, "--min-ms", "200", "--json")))
    target = UNIT / "shadow/ferriton_value_container_shadow.py"
    if target.exists():
        with tempfile.TemporaryDirectory(prefix="value-container-shadow-") as temporary:
            generated = Path(temporary) / "shadow.py"
            run(TOOL, "shadow", UNIT, "--out", generated)
            assert generated.read_bytes() == target.read_bytes()
    else:
        run(TOOL, "shadow", UNIT)
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python")]
    shadows = {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_AST_LOWLEVEL"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[switch] = "original"
        sys.modules.pop("ferriton_value_container_shadow", None)
        module = importlib.import_module("ferriton_value_container_shadow")
        for case in cases:
            assert module.scenario(*case["args"]) == case["ok"], case["args"]
        assert module.stats["mismatches"] == 0
        shadows[mode] = dict(cases=len(cases), **module.stats)
    write("shadows.json", shadows)
    paths = [ROOT / name for name in (
        "rust/reference/value_container.py", "rust/value-container-fixtures/native/observe.cpp",
        "rust/value-container-fixtures/native/CMakeLists.txt", "rust/value-container-fixtures/inputs.jsonl",
        "rust/value-container-fixtures/native-build/Release/_value_container_oracle.pyd",
        "rust/value-container-fixtures/native-build/Release/triton.dll",
        "rust/oracle-native/triton-pinned/src/libtriton/arch/instruction.cpp",
        "rust/oracle-native/triton-pinned/src/libtriton/arch/basicBlock.cpp",
        "rust/value-container-unit/cases.jsonl", "rust/value-container-unit/recorded-from.json",
        "rust/value-container-unit/rust-anything.json",
    )]
    paths.extend([TOOL, SOURCE_TOOL])
    seal = {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in paths}
    target = FIXTURES / "recording-seal.json"
    if target.exists():
        assert json.loads(target.read_text(encoding="utf-8")) == seal
    else:
        write("recording-seal.json", seal)


if __name__ == "__main__":
    main()
