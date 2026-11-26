"""Locate structured observation mismatches without changing recorded expectations."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def differences(a, b, path=""):
    """Yield concise field differences, preserving array order and exact strings."""
    if type(a) is not type(b): yield path, a, b
    elif isinstance(a, dict):
        for key in a.keys() | b.keys():
            if key not in a or key not in b: yield path + "/" + key, a.get(key), b.get(key)
            else: yield from differences(a[key], b[key], path + "/" + key)
    elif isinstance(a, list):
        if len(a) != len(b): yield path + "/length", len(a), len(b)
        for index, (x, y) in enumerate(zip(a, b)): yield from differences(x, y, path + "/" + str(index))
    elif a != b: yield path, a, b


def main():
    """Print the first differing fields for the recorder's reported failures."""
    result = json.loads((ROOT / "rust/concolic-integration/logs/diff.log").read_text(encoding="utf-8"))
    print({k:v for k,v in result.items() if k not in ("mismatches", "failures")})
    failures = result.get("mismatches", result.get("failures", []))
    for case in failures[:8]:
        print(case["args"])
        if "ok" in case["actual"]:
            for item in list(differences(json.loads(case["expected"]["ok"]), json.loads(case["actual"]["ok"])))[:8]: print(item)
        else: print(case["actual"])


if __name__ == "__main__":
    main()
