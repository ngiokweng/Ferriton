"""Run the recorded corpus through old, shadow, new, and the original kill switch."""
import importlib.util
import json
import os
from pathlib import Path
import sys


CRATE = Path(__file__).resolve().parent
SHADOW = CRATE / "shadow/ast-foundation.final.shadow.py"
CASES = [
    json.loads(line)
    for line in (CRATE / "cases.jsonl").read_text(encoding="utf-8").splitlines()
]


def load(name):
    spec = importlib.util.spec_from_file_location(name, SHADOW)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def run(mode, kill_switch=False):
    os.environ["RUST_ANYTHING_MODE"] = mode
    if kill_switch:
        os.environ["RUST_ANYTHING_UNIT_FERRITON_AST_FOUNDATION"] = "original"
    else:
        os.environ.pop("RUST_ANYTHING_UNIT_FERRITON_AST_FOUNDATION", None)
    module = load(f"ast_foundation_shadow_{mode}_{int(kill_switch)}")
    for index, case in enumerate(CASES):
        actual = module.scenario(*case["args"])
        if actual != case["ok"]:
            raise AssertionError((mode, kill_switch, index, actual, case["ok"]))
    expected_calls = len(CASES) if mode == "shadow" and not kill_switch else 0
    if module.stats != {"calls": expected_calls, "mismatches": 0}:
        raise AssertionError((mode, kill_switch, module.stats))
    print(
        f"{mode}{' (kill switch)' if kill_switch else ''}: "
        f"{len(CASES)}/{len(CASES)}, comparisons={module.stats['calls']}, "
        f"mismatches={module.stats['mismatches']}"
    )


for selected_mode in ("old", "shadow", "new"):
    run(selected_mode)
run("new", kill_switch=True)
