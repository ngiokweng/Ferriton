"""Measure successful native comparison handlers and finite program coverage."""

from collections import Counter
import json
from pathlib import Path


def main():
    """Require successful observations for every claimed handler and bytecode program."""
    root = Path(__file__).resolve().parents[2]
    programs = json.loads((root / "rust/arm32-integer-fixtures/programs.json").read_text(encoding="utf-8"))
    counts, errors = Counter(), Counter()
    successful, invalid, valid = set(), 0, 0
    for line in (root / "rust/arm32-integer-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        result = json.loads(case["ok"])
        if not isinstance(result, dict):
            invalid += 1
            continue
        valid += 1
        if result["error"] is None:
            successful.add(json.loads(case["args"][0])["program"])
            for row in result["trace"]:
                if row[0] == "block":
                    counts.update(instruction["type"] for instruction in row[2])
        else:
            errors[result["error"]] += 1
    claimed = {1, 8, 11, 21, 34, 80, 81, 91, 92, 93, 117, 118, 122, 124, 148, 173, 225, 227, 233, 241, 242, 408, 415, 416, 417}
    assert claimed <= counts.keys(), claimed - counts.keys()
    assert successful == set(range(len(programs))), set(range(len(programs))) - successful
    result = dict(passed=True, programs=len(programs), valid_requests=valid, generated_invalid=invalid,
                  successful_programs=len(successful), errors=dict(errors),
                  new_native_handler_ids=sorted(claimed),
                  successful_observation_instruction_counts=dict(sorted(counts.items())),
                  limit="Finite scalar forms and condition/flag matrix; histogram is not exhaustive equivalence.")
    (root / "rust/arm32-integer-integration/coverage.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in result.items() if k != "successful_observation_instruction_counts"}))


if __name__ == "__main__":
    main()
