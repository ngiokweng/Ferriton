"""Analyze, bridge and characterize the pinned native F4k capability."""

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm32-completion-unit"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def run(*args, log):
    """Run a checked rust-anything operation and retain its full output."""
    result = subprocess.run([str(TOOL), *map(str, args)], cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace")
    (HERE / (log + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{log}: {result.stderr[-4000:]}")
    return result.stdout


def main():
    """Capture native ground truth before editing the existing execution dispatch."""
    assert sys.version.split()[0] == "3.14.6"
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    analysis = run("analyze", ROOT / "rust/reference", "--lang", "python", "--json", log="analyze")
    (HERE / "analysis.json").write_text(analysis, encoding="utf-8")
    if not UNIT.exists():
        run("bridge", ROOT / "rust/reference", "arm32_completion.py", "--name", "ferriton-arm32-completion",
            "--out", UNIT, log="bridge")
    run("record", UNIT, "--inputs", HERE / "inputs.jsonl", log="record")
    spec = importlib.util.spec_from_file_location("f4k_characterize", HERE / "characterize.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.main()


if __name__ == "__main__":
    main()
