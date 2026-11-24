"""Scaffold and record the approved memory-creation unit before production edits."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PLAN = ROOT / "rust/instruction-memory-write-planning"
UNIT = ROOT / "rust/instruction-memory-write-unit"


def run(*args):
    """Run a migration step, retaining its full diagnostics in this boundary."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    (HERE / (str(args[1]) + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def main():
    """Verify the boundary, copy the frozen facade and save all original observations."""
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    for name, wanted in baseline["files"].items():
        assert sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    source = (PLAN / "adapter/instruction_memory_write.py").read_text(encoding="utf-8")
    source = source.replace('/ "native-build/Release/',
                            '/ "instruction-memory-write-planning/native-build/Release/')
    reference = ROOT / "rust/reference/instruction_memory_write.py"
    reference.write_text(source, encoding="utf-8", newline="\n")
    analyzed = run("rust-anything", "analyze", reference.parent, "--lang", "python", "--json")
    (HERE / "analysis.json").write_text(analyzed, encoding="utf-8")
    run("rust-anything", "bridge", reference.parent, "instruction_memory_write.py", "--name",
        "ferriton-instruction-memory-write", "--out", UNIT)
    run("rust-anything", "record", UNIT, "--inputs", PLAN / "inputs.jsonl")
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    frozen = [json.loads(line) for line in (PLAN / "observations.jsonl").read_text(encoding="utf-8").split("\n") if line]
    assert all(row in cases for row in frozen)
    for name in ("rust/arm-context-core/src/lib.rs", "rust/ast-foundation-unit/src/port.rs"):
        assert sha256((ROOT / name).read_bytes()).hexdigest() == baseline["files"][name], name
    paths = ["cases.jsonl", "recorded-from.json", "src/lib.rs", "build.rs",
             "python/ferriton_instruction_memory_write/__init__.py"]
    receipt = {"cases": len(cases), "frozen_inputs": len(frozen), "before_production_edits": True,
               "sha256": {str((UNIT / name).relative_to(ROOT).as_posix()):
                          sha256((UNIT / name).read_bytes()).hexdigest() for name in paths}}
    receipt["sha256"][reference.relative_to(ROOT).as_posix()] = sha256(reference.read_bytes()).hexdigest()
    (HERE / "recording.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    (HERE / "recorded-manifest.json").write_bytes((UNIT / "rust-anything.json").read_bytes())
    print(json.dumps({key: value for key, value in receipt.items() if key != "sha256"}, indent=2))


if __name__ == "__main__":
    main()
