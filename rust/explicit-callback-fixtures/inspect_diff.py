"""Group exact native/Rust observation differences without changing either side."""

from collections import Counter
import json
from pathlib import Path
import sys


def main():
    """Replay the built adapter and print first distinct observation differences."""
    root = Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(root / "rust/explicit-callback-unit/python"))
    from ferriton_explicit_callback import scenario
    groups, first = Counter(), {}
    for line in (root / "rust/explicit-callback-unit/cases.jsonl").read_text(encoding="utf-8").splitlines():
        case = json.loads(line)
        expected, actual = json.loads(case["ok"]), json.loads(scenario(*case["args"]))
        if expected == actual: continue
        for name, value in expected["outputs"]:
            other = dict(actual["outputs"])[name]
            if value == other: continue
            key = (name, json.dumps(value), json.dumps(other))
            groups[key] += 1
            first.setdefault(key, case["args"])
        if expected["events"] != actual["events"]:
            key = ("events", json.dumps(expected["events"]), json.dumps(actual["events"]))
            groups[key] += 1
            first.setdefault(key, case["args"])
    for key, count in groups.most_common():
        print(count, key, first[key])


if __name__ == "__main__":
    main()
