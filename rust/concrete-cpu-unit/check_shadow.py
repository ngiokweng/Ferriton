"""Replay the retained concrete CPU corpus through each generated shadow mode."""
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SHADOW = HERE / "shadow/ferriton_concrete_cpu_shadow.py"
CASES = HERE / "cases.jsonl"
MODES = ("old", "shadow", "new", "kill-switch")


def child(mode: str) -> dict:
    if mode not in MODES:
        raise ValueError(f"unknown mode: {mode}")
    env = os.environ.copy()
    env["PYTHONUTF8"] = "1"
    env["RUST_ANYTHING_MODE"] = "new" if mode == "kill-switch" else mode
    env.pop("RUST_ANYTHING_UNIT_FERRITON_CONCRETE_CPU", None)
    if mode == "kill-switch":
        env["RUST_ANYTHING_UNIT_FERRITON_CONCRETE_CPU"] = "original"
    result = subprocess.run(
        [sys.executable, str(Path(__file__).resolve()), "--child", mode],
        cwd=HERE.parents[1],
        env=env,
        text=True,
        encoding="utf-8",
        capture_output=True,
        check=False,
    )
    if result.returncode:
        raise RuntimeError(f"{mode} shadow replay failed:\n{result.stderr}")
    return json.loads(result.stdout)


def run(mode: str) -> dict:
    import importlib.util

    spec = importlib.util.spec_from_file_location("ferriton_concrete_cpu_shadow", SHADOW)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {SHADOW}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    mismatches = []
    module.on_mismatch(mismatches.append)
    total = 0
    # Keep LF splitting: Unicode traps include characters treated as line breaks by splitlines().
    for line in CASES.read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        actual = module.scenario(*case["args"])
        expected = case["ok"]
        if actual != expected:
            raise AssertionError(f"{mode} output differs at case {total}")
        total += 1
    stats = module.stats
    if total != 2131:
        raise AssertionError(f"expected 2131 cases, replayed {total}")
    if mode == "shadow" and (stats["calls"] != total or stats["mismatches"] or mismatches):
        raise AssertionError(f"shadow mismatches: {mismatches[:3]}")
    return {"mode": mode, "cases": total,
            "shadow_comparisons": stats["calls"],
            "mismatches": stats["mismatches"]}


def main() -> None:
    if len(sys.argv) == 3 and sys.argv[1] == "--child":
        print(json.dumps(run(sys.argv[2])))
        return
    modes = MODES if len(sys.argv) == 1 or sys.argv[1] == "all" else (sys.argv[1],)
    results = [child(mode) for mode in modes]
    print(json.dumps({"passed": True, "checks": results}, indent=2))


if __name__ == "__main__":
    main()
