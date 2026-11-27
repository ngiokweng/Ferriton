"""Measure successful recorded Synthesis paths with the Python/native bridge included."""

import hashlib
import importlib
import json
from pathlib import Path
import statistics
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / "rust/synthesis-unit"


def main():
    """Write alternating warmed samples for oracle, constant, opaque and children callers."""
    sys.path[:0] = [str(ROOT / "rust/reference"), str(UNIT / "python")]
    functions = {"native": importlib.import_module("synthesis").scenario,
                 "rust": importlib.import_module("ferriton_synthesis").scenario}
    groups = {name: [] for name in ("oracle", "constant", "opaque", "children")}
    for index, line in enumerate((UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n")):
        if not line: continue
        case = json.loads(line)
        try: arg, result = json.loads(case["args"][0]), json.loads(case["ok"])
        except (ValueError, TypeError): continue
        if not isinstance(arg, dict) or not isinstance(result, dict) or not result.get("output"): continue
        if arg["arch"] != 1 or arg["representation"] != 0: continue
        flags = arg["flags"]
        if not any(flags): group = "oracle"
        elif flags == [True, False, False] and result["next_id"] > len(result["values_after"]): group = "constant"
        elif flags[2] and result["output"]["type"] == 139: group = "opaque"
        elif flags[1] and len(result["values_after"]) >= 3: group = "children"
        else: continue
        if len(groups[group]) < 8: groups[group].append((index, case))
    assert all(groups.values())
    rows = []
    for name, cases in groups.items():
        for function in functions.values():
            for _, case in cases: assert function(*case["args"]) == case["ok"]
        samples = {side: [] for side in functions}
        for repeat in range(9):
            for side in (("native", "rust") if repeat % 2 == 0 else ("rust", "native")):
                start = time.perf_counter_ns()
                for _, case in cases: functions[side](*case["args"])
                samples[side].append((time.perf_counter_ns() - start) / len(cases))
        medians = {side: statistics.median(values) for side, values in samples.items()}
        rows.append(dict(operation=name, case_indices=[index for index, _ in cases], samples_ns=samples,
                         median_ns=medians, speedup=medians["native"] / medians["rust"]))
    digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
    receipt = dict(passed=True, bridge_included=True, repeats=9, groups=rows,
                   recording_sha256=digest(UNIT / "cases.jsonl"), script_sha256=digest(Path(__file__)),
                   artifact_sha256=digest(ROOT / "target/debug/ferriton_synthesis.dll"),
                   bridge_library_sha256=digest(UNIT / "python/ferriton_synthesis/_native.pyd"))
    (Path(__file__).parent / "bench-workloads.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    for row in rows: print(row["operation"], row["median_ns"], f"{row['speedup']:.3f}x")


if __name__ == "__main__":
    main()
