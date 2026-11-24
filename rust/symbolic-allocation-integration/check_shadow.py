"""Replay the symbolic-allocation cases through each generated shadow mode."""

import importlib
import json
import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / "rust/symbolic-allocation-unit"
SHADOW_NAME = "ferriton_symbolic_allocation_shadow"
MODE_ENV = "RUST_ANYTHING_MODE"
OVERRIDE_ENV = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_ALLOCATION"


def main() -> None:
    """Check original, shadow, Rust-only and per-unit original-override modes."""
    sys.path.insert(0, str(UNIT / "shadow"))
    sys.path.insert(0, str(UNIT / "python"))
    cases = [
        json.loads(line)
        for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()
    ]
    results = {}
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(OVERRIDE_ENV, None)
        if mode == "original-override":
            os.environ[MODE_ENV] = "new"
            os.environ[OVERRIDE_ENV] = "original"
        else:
            os.environ[MODE_ENV] = mode
        sys.modules.pop(SHADOW_NAME, None)
        shadow = importlib.import_module(SHADOW_NAME)
        for case in cases:
            actual = shadow.scenario(*case["args"])
            assert actual == case["ok"], (mode, case, actual)
        assert shadow.stats["mismatches"] == 0, (mode, shadow.stats)
        results[mode] = {
            "cases": len(cases),
            "calls": shadow.stats["calls"],
            "mismatches": shadow.stats["mismatches"],
        }
    print(json.dumps(results, sort_keys=True))


if __name__ == "__main__":
    main()
