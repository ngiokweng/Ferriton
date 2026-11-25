"""Repeat and seal native F4e observations before connecting new execution dispatch."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from arm32_integer import scenario


def main():
    """Require every saved native observation to repeat exactly and fingerprint ground truth."""
    unit = ROOT / "rust/arm32-integer-unit"
    cases = [json.loads(s) for s in (unit / "cases.jsonl").read_text(encoding="utf-8").split("\n") if s]
    errors = Counter()
    for i, case in enumerate(cases):
        actual = scenario(*case["args"])
        assert actual == case["ok"], i
        value = json.loads(actual)
        if isinstance(value, dict) and value["error"]:
            errors[value["error"]] += 1
    names = ["rust/reference/arm32_integer.py", "rust/arm32-integer-fixtures/programs.json",
             "rust/arm32-integer-fixtures/inputs.jsonl", "rust/arm32-integer-unit/cases.jsonl",
             "rust/arm32-integer-unit/recorded-from.json", "rust/arm32-integer-unit/src/lib.rs"]
    seal = dict(recorded_cases=len(cases), native_repeat_matches=len(cases), errors=dict(errors),
                sha256={n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names})
    (ROOT / "rust/arm32-integer-fixtures/recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in seal.items() if k != "sha256"}))


if __name__ == "__main__":
    main()
