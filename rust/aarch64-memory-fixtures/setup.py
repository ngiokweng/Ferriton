"""Analyze, bridge, record and repeat native memory observations before wiring dispatch."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/aarch64-memory-unit"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def run(*args, log):
    """Run a checked migration operation with complete retained diagnostics."""
    result = subprocess.run([str(TOOL), *map(str, args)], cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace")
    (HERE / (log + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr)[-4000:])
    return result.stdout


def main():
    """Freeze native cases and their source fingerprints before production integration."""
    assert not (UNIT / "CHECKPOINT.md").exists()
    assert sys.version.split()[0] == "3.14.6"
    os.environ["PYO3_PYTHON"] = sys.executable
    run("analyze", ROOT / "rust/reference", "--lang", "python", "--json", log="analyze")
    if not UNIT.exists():
        run("bridge", ROOT / "rust/reference", "aarch64_memory.py", "--name", "ferriton-aarch64-memory", "--out", UNIT, log="bridge")
    run("record", UNIT, "--inputs", HERE / "inputs.jsonl", log="record")
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from aarch64_memory import scenario
    cases = [json.loads(s) for s in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if s]
    for index, case in enumerate(cases):
        assert scenario(*case["args"]) == case["ok"], index
    names = ["rust/reference/aarch64_memory.py", "rust/aarch64-memory-fixtures/programs.json",
             "rust/aarch64-memory-fixtures/inputs.jsonl", "rust/aarch64-memory-unit/cases.jsonl",
             "rust/aarch64-memory-unit/recorded-from.json", "rust/aarch64-memory-unit/src/lib.rs",
             "rust/arm-context-core/src/execution.rs"]
    seal = dict(recorded_cases=len(cases), native_repeat_matches=len(cases),
                sha256={n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names})
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in seal.items() if k != "sha256"}), flush=True)


if __name__ == "__main__":
    main()
