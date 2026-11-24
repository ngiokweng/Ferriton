"""Replay the captured register cases through each generated shadow mode."""
import importlib.util
import json
import os
from pathlib import Path
import sys


CRATE = Path(__file__).resolve().parent
SHADOW = CRATE / "shadow/ferriton_symbolic_register_shadow.py"
CASES = [json.loads(row) for row in (CRATE / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_REGISTER"


def replay(mode, original=False):
    os.environ["RUST_ANYTHING_MODE"] = mode
    if original:
        os.environ[SWITCH] = "original"
    else:
        os.environ.pop(SWITCH, None)
    name = f"symbolic_register_shadow_{mode}_{int(original)}"
    spec = importlib.util.spec_from_file_location(name, SHADOW)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    for index, case in enumerate(CASES):
        assert module.scenario(*case["args"]) == case["ok"], (name, index)
    assert module.stats == {
        "calls": len(CASES) if mode == "shadow" else 0,
        "mismatches": 0,
    }
    return {"mode": "original override" if original else mode, "matched": len(CASES), **module.stats}


if __name__ == "__main__":
    runs = [replay(mode) for mode in ("old", "shadow", "new")]
    runs.append(replay("new", original=True))
    print(json.dumps(runs, indent=2))
