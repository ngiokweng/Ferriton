"""Explain actual structured differences without truncating whole scenario strings."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]


def difference(a, b, path=""):
    """Return the first differing path and values in two JSON trees."""
    if type(a) is not type(b): return path, a, b
    if isinstance(a, dict):
        if a.keys() != b.keys(): return path, list(a), list(b)
        for key in a:
            row = difference(a[key], b[key], path + "/" + key)
            if row: return row
    elif isinstance(a, list):
        if len(a) != len(b): return path + "/length", len(a), len(b)
        for index, (left, right) in enumerate(zip(a, b)):
            row = difference(left, right, path + "/" + str(index))
            if row: return row
    elif a != b: return path, a, b


def main():
    """Replay actual built exports and group failures by first structural difference."""
    sys.path.insert(0, str(ROOT / "rust/concrete-state-unit/python"))
    import ferriton_concrete_state as rust
    groups = {}
    for line in (ROOT / "rust/concrete-state-unit/cases.jsonl").read_text(encoding="utf-8").splitlines():
        case = json.loads(line)
        actual = getattr(rust, case["fn"])(*case["args"])
        row = difference(json.loads(case["ok"]), json.loads(actual))
        if row:
            key = case["fn"] + row[0]
            if key not in groups: groups[key] = dict(count=0, args=case["args"], difference=row)
            groups[key]["count"] += 1
    print(json.dumps(groups, indent=2))


if __name__ == "__main__":
    main()
