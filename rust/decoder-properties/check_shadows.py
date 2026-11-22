"""Replay retained corpora in fresh processes for each generated shadow mode."""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
RUST = HERE.parent
SHADOWS = {
    "aarch64": RUST / "aarch64-unit/shadow/ferriton_aarch64_shadow.py",
    "arm32": HERE / "ferriton_arm32_shadow.py",
    "arm-operands": RUST / "arm-operands-unit/shadow/ferriton_arm_operands_shadow.py",
}


def worker(unit, mode):
    spec = importlib.util.spec_from_file_location("checked_shadow", SHADOWS[unit])
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    count = 0
    cases = RUST / f"{unit}-unit/cases.jsonl"
    for index, line in enumerate(cases.read_text(encoding="utf-8").splitlines()):
        case = json.loads(line)
        result = module.scenario(*case["args"])
        if result != case["ok"]:
            raise AssertionError(f"{unit} {mode}: recorded case {index} differs")
        count += 1
    expected_mode = "old" if mode == "kill-switch" else mode
    if module._MODE != expected_mode:
        raise AssertionError(f"{unit}: expected {expected_mode}, got {module._MODE}")
    expected_calls = count if mode == "shadow" else 0
    if module.stats != {"calls": expected_calls, "mismatches": 0}:
        raise AssertionError(f"{unit} {mode}: {module.stats}")
    return {"unit": unit, "mode": mode, "cases": count, **module.stats}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--unit", choices=list(SHADOWS))
    parser.add_argument("--mode", choices=["old", "shadow", "new", "kill-switch"])
    args = parser.parse_args()
    if args.unit:
        if not args.mode:
            parser.error("--unit requires --mode")
        print(json.dumps(worker(args.unit, args.mode)))
        return
    if args.mode:
        parser.error("--mode requires --unit")
    results = []
    for unit in SHADOWS:
        for mode in ["old", "shadow", "new", "kill-switch"]:
            env = os.environ.copy()
            env["PYTHONUTF8"] = "1"
            for name in SHADOWS:
                env.pop("RUST_ANYTHING_UNIT_FERRITON_" + name.upper().replace("-", "_"), None)
            env["RUST_ANYTHING_MODE"] = "new" if mode == "kill-switch" else mode
            if mode == "kill-switch":
                env["RUST_ANYTHING_UNIT_FERRITON_" + unit.upper().replace("-", "_")] = "original"
            output = subprocess.check_output(
                [sys.executable, str(Path(__file__).resolve()), "--unit", unit, "--mode", mode],
                env=env,
                text=True,
                encoding="utf-8",
                timeout=120,
            )
            results.append(json.loads(output))
    report = {"checks": results, "passed": True}
    (HERE / "shadow-result.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
