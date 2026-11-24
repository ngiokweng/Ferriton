"""Print concise, per-operation details from rust-anything's verbose diff JSON."""

import json
from collections import Counter
from pathlib import Path


def first_difference(expected, actual, path="$" ):
    if type(expected) is not type(actual):
        return path, expected, actual
    if isinstance(expected, dict):
        for key in sorted(set(expected) | set(actual)):
            if key not in expected or key not in actual:
                return f"{path}.{key}", expected.get(key, "<missing>"), actual.get(key, "<missing>")
            mismatch = first_difference(expected[key], actual[key], f"{path}.{key}")
            if mismatch:
                return mismatch
        return None
    if isinstance(expected, list):
        for index, (left, right) in enumerate(zip(expected, actual)):
            mismatch = first_difference(left, right, f"{path}[{index}]")
            if mismatch:
                return mismatch
        if len(expected) != len(actual):
            return f"{path}.length", len(expected), len(actual)
        return None
    return None if expected == actual else (path, expected, actual)


report_path = Path(__file__).with_name("last-diff.json")
report = json.loads(report_path.read_text(encoding="utf-16"))
print(f"{report['passed']}/{report['total']} passed; {report['failed']} failed")
summary = Counter()
examples = {}
details = {}
for mismatch in report["mismatches"]:
    request = json.loads(mismatch["args"][0])
    operations = request.get("ops", [])
    expected = json.loads(mismatch["expected"]["ok"])
    actual = json.loads(mismatch["actual"]["ok"])
    for index, (op, left, right) in enumerate(zip(operations, expected, actual)):
        difference = first_difference(left, right)
        if difference:
            key = difference[0]
            summary[key] += 1
            examples.setdefault(key, (op, difference))
            details.setdefault(key, []).append((op, left, right))
for path, count in summary.most_common():
    print(f"{count} x {path}: {examples[path]}")
    for op, expected, actual in details[path][:3]:
        print(f"  {op['code']}: expected={expected}; actual={actual}")
