"""Reproduce arbitrary-byte metadata native evidence, exact diffs, strict gates and shadows."""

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
FIXTURES = ROOT / "rust/metadata-bytes-fixtures"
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
    import metadata_bytes
    for _ in range(2):
        for case in cases:
            assert metadata_bytes.scenario(*case["args"]) == case["ok"], case["args"]
    write("native-replay.json", dict(passed=True, cases=len(cases), repeats=2))
    run(TOOL, "build", UNIT)
    write("diff.json", json.loads(run(TOOL, "diff", UNIT, "--json")))
    gate = json.loads(run(SOURCE_TOOL, "gate", UNIT, "--json"))
    assert gate["passed"], gate
    write("gate.json", gate)
    write("bench.json", json.loads(run(TOOL, "bench", UNIT, "--min-ms", "200", "--json")))
    shadow = UNIT / "shadow/ferriton_metadata_bytes_shadow.py"
    if shadow.exists():
        with tempfile.TemporaryDirectory(prefix="metadata-bytes-shadow-") as directory:
            generated = Path(directory) / "shadow.py"
            run(TOOL, "shadow", UNIT, "--out", generated)
            assert generated.read_bytes() == shadow.read_bytes()
    else:
        run(TOOL, "shadow", UNIT)
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python")]
    shadows = {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_METADATA_BYTES"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[switch] = "original"
        sys.modules.pop("ferriton_metadata_bytes_shadow", None)
        module = importlib.import_module("ferriton_metadata_bytes_shadow")
        for case in cases:
            assert module.scenario(*case["args"]) == case["ok"], case["args"]
        assert module.stats["mismatches"] == 0
        shadows[mode] = dict(cases=len(cases), **module.stats)
    write("shadows.json", shadows)
    paths = [ROOT / name for name in (
        "rust/reference/metadata_bytes.py", "rust/metadata-bytes-fixtures/native/observe.cpp",
        "rust/metadata-bytes-fixtures/native/CMakeLists.txt", "rust/metadata-bytes-fixtures/inputs.jsonl",
        "rust/metadata-bytes-fixtures/native-build/Release/_metadata_bytes_oracle.pyd",
        "rust/metadata-bytes-fixtures/native-build/Release/triton.dll",
        "rust/oracle-native/triton-pinned/src/libtriton/ast/ast.cpp",
        "rust/oracle-native/triton-pinned/src/libtriton/ast/astContext.cpp",
        "rust/metadata-bytes-unit/cases.jsonl", "rust/metadata-bytes-unit/recorded-from.json",
        "rust/metadata-bytes-unit/rust-anything.json",
    )]
    paths.extend([TOOL, SOURCE_TOOL])
    seal = {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in paths}
    target = FIXTURES / "recording-seal.json"
    supplement = json.loads((FIXTURES / "supplement-seal.json").read_text(encoding="utf-8"))
    assert supplement["files"] == seal
    archive = FIXTURES / "before-context-bytes"
    protected = json.loads((archive / "preservation.json").read_text(encoding="utf-8"))["sha256"]
    for name, wanted in protected.items():
        path = archive / name
        assert hashlib.sha256(path.read_bytes()).hexdigest() == wanted, name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((archive / "rust/metadata-bytes-unit/cases.jsonl").read_bytes())
    staged = FIXTURES / "before-staged-bytes"
    protected_staged = json.loads((staged / "preservation.json").read_text(encoding="utf-8"))["sha256"]
    for name, wanted in protected_staged.items():
        assert hashlib.sha256((staged / name).read_bytes()).hexdigest() == wanted, name
    assert (UNIT / "cases.jsonl").read_bytes().startswith((staged / "rust/metadata-bytes-unit/cases.jsonl").read_bytes())
    write("recording-seal.json", seal)
    production = [ROOT / name for name in (
        "Cargo.toml", "Cargo.lock", "rust/metadata-bytes-unit/src/port.rs", "rust/metadata-bytes-unit/src/observe.rs",
        "rust/ast-foundation-unit/src/port.rs", "rust/ast-foundation-unit/src/dot.rs",
        "rust/symbolic-variable-unit/src/port.rs", "rust/symbolic-variable-unit/src/metadata.rs",
        "rust/arm-context-core/src/dot.rs", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/concolic.rs", "rust/solver-core/src/z3_backend.rs", "rust/solver-core/src/bitwuzla_backend.rs",
    )]
    write("source-pin.json", {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in production})


if __name__ == "__main__":
    main()
