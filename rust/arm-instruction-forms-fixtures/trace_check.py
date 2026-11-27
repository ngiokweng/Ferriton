"""Measure actual native source branch witnesses while proving tracing preserves outputs."""

import ctypes
import json
import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / "target/arm-instruction-forms-trace"
AUDIT = ROOT / "rust/arm-instruction-forms-integration"


def main():
    """Replay recorded native cases with isolated counters and retain each taken branch witness."""
    directory = os.add_dll_directory(str(BUILD))
    reference_directory = os.add_dll_directory(str(ROOT / "rust/oracle-native"))
    sys.path.insert(0, str(BUILD))
    import triton
    assert Path(triton.__file__).resolve().parent == BUILD
    library = ctypes.CDLL(str(BUILD / "triton.pyd"))
    library.forms_counts.restype = ctypes.POINTER(ctypes.c_uint)
    library.forms_reset.restype = None
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from arm_instruction_forms import scenario
    points = json.loads((HERE / "trace-points.json").read_text(encoding="utf-8"))
    totals = [[0, 0] for _ in points]
    witnesses = [[None, None] for _ in points]
    cases = 0
    for line in (ROOT / "rust/arm-instruction-forms-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        library.forms_reset()
        actual = scenario(*case["args"])
        assert actual == case["ok"], case["args"]
        counts = library.forms_counts()
        for index in range(len(points)):
            for outcome in (0, 1):
                value = counts[index * 2 + outcome]
                totals[index][outcome] += value
                if value and witnesses[index][outcome] is None:
                    witnesses[index][outcome] = case["args"][0]
        cases += 1
    rows = [point | {"counts": totals[index], "witnesses": witnesses[index]}
            for index, point in enumerate(points)]
    receipt = {"exact_original_matches": cases, "points": len(rows), "hit_points": sum(any(row["counts"]) for row in rows),
               "conditions_both_outcomes": sum(all(row["counts"]) for row in rows if row["kind"] == "condition"), "rows": rows}
    (AUDIT / "native-branch-witnesses.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print({key: value for key, value in receipt.items() if key != "rows"})


if __name__ == "__main__":
    main()
