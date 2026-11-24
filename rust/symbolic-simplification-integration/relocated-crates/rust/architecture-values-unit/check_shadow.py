"""Replay every recorded case through each generated shadow mode in fresh processes."""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SWITCH = "RUST_ANYTHING_UNIT_FERRITON_ARCHITECTURE_VALUES"


def worker(mode):
    spec = importlib.util.spec_from_file_location(
        "checked_shadow", HERE / "shadow/ferriton_architecture_values_shadow.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    count = 0
    for index, line in enumerate((HERE / "cases.jsonl").read_text(encoding="utf-8").split("\n")):
        if not line:
            continue
        case = json.loads(line)
        assert module.scenario(*case["args"]) == case["ok"], (mode, index)
        count += 1
    assert module._MODE == ("old" if mode == "kill-switch" else mode)
    assert module.stats == {"calls": count if mode == "shadow" else 0, "mismatches": 0}
    if mode in ("shadow", "new"):
        assert module._native is not None, "Rust extension must be loaded"
    return {"mode": mode, "cases": count, **module.stats}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=["old", "shadow", "new", "kill-switch"])
    args = parser.parse_args()
    if args.mode:
        print(json.dumps(worker(args.mode)))
        return
    results = []
    for mode in ["old", "shadow", "new", "kill-switch"]:
        env = os.environ.copy()
        env["PYTHONUTF8"] = "1"
        env.pop(SWITCH, None)
        env["RUST_ANYTHING_MODE"] = "new" if mode == "kill-switch" else mode
        if mode == "kill-switch":
            env[SWITCH] = "original"
        output = subprocess.check_output(
            [sys.executable, str(Path(__file__).resolve()), "--mode", mode],
            env=env, text=True, encoding="utf-8", timeout=120)
        results.append(json.loads(output))
    report = {"passed": True, "checks": results}
    (HERE / "shadow-result.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
