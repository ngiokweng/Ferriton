"""Exact replay of generated shadows, including the default and kill switch."""
import importlib.util
import json
import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
UNITS = {"path-constraint": 891, "ast-foundation": 879, "ast-bitvector": 3227,
         "ast-transform": 2081, "ast-predicate": 1554, "ast-statement": 994,
         "ast-array": 166, "numeric": 3409}


def check(unit):
    crate = ROOT / "rust" / (unit + "-unit")
    module_name = "ferriton_" + unit.replace("-", "_")
    shadow = crate / "shadow" / (module_name + "_shadow.py")
    if unit == "ast-foundation":
        shadow = crate / "shadow/ast-foundation.final.shadow.py"
    switch = "RUST_ANYTHING_UNIT_" + module_name.upper()
    cases = [json.loads(line) for line in (crate / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    assert len(cases) == UNITS[unit]
    reports = []
    for index, mode in enumerate((None, "old", "shadow", "new", "kill-switch")):
        os.environ.pop(switch, None)
        os.environ.pop("RUST_ANYTHING_MODE", None)
        if mode == "kill-switch":
            os.environ["RUST_ANYTHING_MODE"] = "new"
            os.environ[switch] = "original"
        elif mode:
            os.environ["RUST_ANYTHING_MODE"] = mode
        name = "_pc_shadow_" + unit.replace("-", "_") + str(index)
        spec = importlib.util.spec_from_file_location(name, shadow)
        module = importlib.util.module_from_spec(spec)
        sys.modules[name] = module
        spec.loader.exec_module(module)
        if mode not in ("old", "kill-switch"):
            assert module._native is not None, (unit, mode, "Rust module not loaded")
        for number, case in enumerate(cases):
            assert case["fn"] == "scenario" and "ok" in case
            assert module.scenario(*case["args"]) == case["ok"], (unit, mode, number)
        comparisons = len(cases) if mode in (None, "shadow") else 0
        assert module.stats == {"calls": comparisons, "mismatches": 0}, (unit, mode, module.stats)
        reports.append({"mode": mode or "default", "cases": len(cases), **module.stats})
    os.environ.pop(switch, None)
    os.environ.pop("RUST_ANYTHING_MODE", None)
    return reports


if __name__ == "__main__":
    selected = sys.argv[1:] or list(UNITS)
    print(json.dumps({unit: check(unit) for unit in selected}, indent=2))
