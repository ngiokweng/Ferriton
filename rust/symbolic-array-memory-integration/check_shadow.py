"""Replay the frozen corpus through every generated shadow mode."""
import importlib.util
import json
import os
from pathlib import Path

CRATE = Path(__file__).resolve().parents[1] / "symbolic-array-memory-unit"
CASES = [json.loads(row) for row in (CRATE / "cases.jsonl").read_text(encoding="utf-8").split("\n") if row]
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_ARRAY_MEMORY"

def replay(mode, override=False):
    os.environ["RUST_ANYTHING_MODE"] = mode
    if override:
        os.environ[SWITCH] = "original"
    else:
        os.environ.pop(SWITCH, None)
    spec = importlib.util.spec_from_file_location("array_memory_shadow", CRATE / "shadow/ferriton_symbolic_array_memory_shadow.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    for index, case in enumerate(CASES):
        assert module.scenario(*case["args"]) == case["ok"], (mode, override, index)
    assert module.stats == {"calls": len(CASES) if mode == "shadow" else 0, "mismatches": 0}
    return {"mode": "original override" if override else mode, "matched": len(CASES), **module.stats}

if __name__ == "__main__":
    print(json.dumps([replay(mode) for mode in ("old", "shadow", "new")] + [replay("new", override=True)], indent=2))
