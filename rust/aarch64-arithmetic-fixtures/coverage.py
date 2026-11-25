"""Measure native arithmetic handlers and retain finite bytecode/error boundaries."""

from collections import Counter
import json
from pathlib import Path


def main():
    """Require successful observations for every claimed handler and valid program."""
    root = Path(__file__).resolve().parents[2]
    programs = json.loads((root / "rust/aarch64-arithmetic-fixtures/programs.json").read_text(encoding="utf-8"))
    counts, errors = Counter(), Counter()
    successful, invalid, valid = set(), 0, 0
    for line in (root / "rust/aarch64-arithmetic-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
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
    claimed = {2, 202, 211, 212, 264, 267, 286, 299, 300, 302, 401, 404, 416, 417, 419, 455, 456, 457, 464, 491}
    invalid_programs = {i for i, p in enumerate(programs) if p["name"].startswith(("adcs-carry-chain-", "sbcs-borrow-chain-"))}
    assert claimed <= counts.keys(), claimed - counts.keys()
    assert successful == set(range(len(programs))) - invalid_programs
    assert len(invalid_programs) == 4
    result = dict(passed=True, programs=len(programs), valid_requests=valid, generated_invalid=invalid,
                  successful_programs=len(successful), retained_invalid_encoding_programs=sorted(invalid_programs),
                  errors=dict(errors), new_native_handler_ids=sorted(claimed),
                  successful_observation_instruction_counts=dict(sorted(counts.items())),
                  limit="Finite scalar forms; histogram does not establish exhaustive equivalence.")
    (root / "rust/aarch64-arithmetic-integration/coverage.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in result.items() if k != "successful_observation_instruction_counts"}))


if __name__ == "__main__":
    main()
