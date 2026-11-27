"""Reproduce native DOT identity comparison, unchanged legacy cases, shadows and seal checks."""

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import types

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
FIXTURES = ROOT / "rust/dot-fixtures"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"
PYTHON = ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"


def write(name, value):
    """Write one current validation receipt without changing any historical evidence."""
    (FIXTURES / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def rows(path):
    """Read an immutable JSONL characterization corpus."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def run(*args):
    """Run a strict tool command under its matching retained native Python runtime."""
    environment = dict(os.environ, PYO3_PYTHON=str(PYTHON), PYTHONIOENCODING="utf-8")
    environment["PATH"] = str(PYTHON.parent) + os.pathsep + environment["PATH"]
    process = subprocess.run([str(TOOL), *map(str, args)], cwd=ROOT, env=environment,
                             capture_output=True, encoding="utf-8", errors="replace")
    if process.returncode:
        raise RuntimeError(process.stdout + process.stderr)
    return process.stdout


def native():
    """Repeat every current native case and the exact retained initial observation algorithm."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import dot
    cases = rows(UNIT / "cases.jsonl")
    raw = []
    original = dot._canonical
    def capture(text, identities):
        """Preserve full native text and the separately measured pointer correspondence."""
        raw.append(dict(dot=text, identities=identities))
        return original(text, identities)
    dot._canonical = capture
    raw_path = FIXTURES / "native-raw.jsonl"
    raw_rows = []
    try:
        for case in cases:
            raw.clear()
            assert dot.scenario(*case["args"]) == case["ok"], case["args"]
            raw_rows.append(json.dumps(dict(args=case["args"], outputs=raw), ensure_ascii=False))
    finally:
        dot._canonical = original
    raw_path.write_text("\n".join(raw_rows) + "\n", encoding="utf-8")
    for _ in range(1):
        for case in cases:
            assert dot.scenario(*case["args"]) == case["ok"], case["args"]
    archive = FIXTURES / "before-canonical-block-repair"
    legacy = types.ModuleType("dot_legacy_observer")
    legacy.__file__ = str(ROOT / "rust/reference/dot.py")
    source = archive / "dot.py"
    exec(compile(source.read_bytes(), str(source), "exec"), legacy.__dict__)
    old = rows(archive / "cases.jsonl")
    for case in old:
        assert legacy.scenario(*case["args"]) == case["ok"], case["args"]
    initial = (FIXTURES / "before-shared-root-extension/cases.jsonl").read_bytes()
    assert (UNIT / "cases.jsonl").read_bytes().startswith(initial)
    write("native-replay.json", dict(passed=True, cases=len(cases), repeats=2,
                                    legacy_cases=len(old), legacy_exact_replay=True,
                                    raw_sha256=hashlib.sha256(raw_path.read_bytes()).hexdigest()))


def checks():
    """Build and verify exact behavior with every strict gate check enabled."""
    run("build", UNIT)
    for command in ("diff", "gate"):
        value = json.loads(run(command, UNIT, "--json"))
        write(command + ".json", value)
        assert value["passed"] and (command != "diff" or value["failed"] == 0), value


def shadows():
    """Replay all four generated shadow modes against the current native corpus."""
    target = UNIT / "shadow/ferriton_dot_shadow.py"
    if target.exists():
        with tempfile.TemporaryDirectory(prefix="dot-shadow-") as temporary:
            generated = Path(temporary) / "shadow.py"
            run("shadow", UNIT, "--out", generated)
            assert generated.read_bytes() == target.read_bytes()
    else:
        run("shadow", UNIT)
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python"), str(ROOT / "rust/reference")]
    import importlib
    cases = rows(UNIT / "cases.jsonl")
    output = {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_DOT"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[switch] = "original"
        sys.modules.pop("ferriton_dot_shadow", None)
        module = importlib.import_module("ferriton_dot_shadow")
        for case in cases:
            assert getattr(module, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert module.stats["mismatches"] == 0
        output[mode] = dict(cases=len(cases), **module.stats)
    write("shadows.json", output)


def seal():
    """Check the native/reference/recording seal or establish it once after repeated replay."""
    paths = [ROOT / name for name in (
        "rust/reference/dot.py", "rust/reference/symbolic_export.py",
        "rust/symbolic-export-fixtures/programs.json", "rust/dot-fixtures/inputs.jsonl",
        "rust/dot-fixtures/native/observe.cpp", "rust/dot-fixtures/native/CMakeLists.txt",
        "rust/dot-fixtures/native-build/Release/_dot_oracle.pyd",
        "rust/dot-fixtures/native-build/Release/triton.dll",
        "rust/oracle-native/triton.pyd",
        "rust/dot-unit/cases.jsonl", "rust/dot-unit/recorded-from.json",
        "rust/dot-fixtures/before-canonical-block-repair/cases.jsonl",
        "rust/dot-fixtures/before-canonical-block-repair/observer.py",
        "rust/dot-fixtures/before-canonical-block-repair/dot.py",
        "rust/dot-fixtures/before-shared-root-extension/cases.jsonl",
        "rust/dot-fixtures/native/map-order.cpp", "rust/dot-fixtures/map_order_check.py",
        "rust/dot-fixtures/native/map-order-validation.json",
    )]
    paths.extend((ROOT / "rust/oracle-native/triton-pinned/src/libtriton" / name) for name in (
        "engines/lifters/liftingToDot.cpp", "includes/triton/liftingToDot.hpp",
        "includes/triton/liftingEngine.hpp", "ast/ast.cpp"))
    value = dict(sha256={path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
                         for path in paths})
    path = FIXTURES / "recording-seal.json"
    if path.exists():
        assert json.loads(path.read_text(encoding="utf-8")) == value
    else:
        write("recording-seal.json", value)


def main():
    """Run selected evidence phases; the seal forbids changed expected results thereafter."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=("native", "checks", "shadows", "bench", "seal", "all"), default="all")
    phase = parser.parse_args().phase
    if (FIXTURES / "recording-seal.json").exists():
        seal()
    if phase in ("native", "all"):
        native()
    if phase in ("checks", "all"):
        checks()
    if phase in ("shadows", "all"):
        shadows()
    if phase in ("bench", "all"):
        write("bench.json", json.loads(run("bench", UNIT, "--min-ms", "200", "--json")))
    if phase in ("seal", "all"):
        seal()


if __name__ == "__main__":
    main()
