"""Show semantic differences inside the exact serialized characterization channel."""
import collections
import json
from pathlib import Path


def main():
    """Print first distinct output differences with their reproducing input."""
    root = Path(__file__).resolve().parents[2]
    path = root / "rust/engine-lifecycle-integration/diff-initial.json"
    raw = path.read_bytes()
    diff = json.loads(raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig"))
    groups = collections.Counter()
    for row in diff["mismatches"]:
        if "ok" not in row["actual"]:
            print(row["args"], row["actual"]); continue
        expected, actual = [json.loads(row[side]["ok"]) for side in ("expected", "actual")]
        if expected == actual: groups["serialization"] += 1; continue
        for left, right in zip(expected["outputs"], actual["outputs"]):
            if left != right:
                label = left[0]
                groups[label] += 1
                if groups[label] == 1: print(row["args"], label, str(left)[:700], str(right)[:700], sep="\n")
                break
    print({k:diff[k] for k in ("total","passed","failed")}, dict(groups))


if __name__ == "__main__": main()
