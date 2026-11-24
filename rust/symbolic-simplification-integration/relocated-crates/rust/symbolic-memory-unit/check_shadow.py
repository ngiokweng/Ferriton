"""Replay all pinned recordings through the generated shadow adapter."""
import importlib.util
import json
import os
from pathlib import Path


CRATE = Path(__file__).resolve().parent
SHADOW = CRATE / "shadow/ferriton_symbolic_memory_shadow.py"
CASES = [
    json.loads(row)
    for row in (CRATE / "cases.jsonl").read_text(encoding="utf-8").splitlines()
]
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_MEMORY"


def replay(mode, override=False):
    os.environ["RUST_ANYTHING_MODE"] = mode
    if override:
        os.environ[SWITCH] = "original"
    else:
        os.environ.pop(SWITCH, None)
    label = "original override" if override else mode
    spec = importlib.util.spec_from_file_location("symbolic_memory_shadow", SHADOW)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    for index, case in enumerate(CASES):
        assert module.scenario(*case["args"]) == case["ok"], (label, index)
    assert module.stats == {
        "calls": len(CASES) if mode == "shadow" else 0,
        "mismatches": 0,
    }
    return {"mode": label, "matched": len(CASES), **module.stats}


if __name__ == "__main__":
    results = [replay(mode) for mode in ("old", "shadow", "new")]
    results.append(replay("new", override=True))
    print(json.dumps(results, indent=2))
