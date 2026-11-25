"""Measure recorded native handler coverage without inferring exhaustive equivalence."""

from collections import Counter
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Verify every claimed new handler appears in successful, frozen native observations."""
    programs = json.loads((ROOT / "rust/aarch64-bitops-fixtures/programs.json").read_text(encoding="utf-8"))
    counts, invalid, valid = Counter(), 0, 0
    successful_programs = set()
    for line in (ROOT / "rust/aarch64-bitops-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        result = json.loads(case["ok"])
        if not isinstance(result, dict):
            invalid += 1
            continue
        valid += 1
        if result["error"] is None:
            request = json.loads(case["args"][0])
            successful_programs.add(request["program"])
            for row in result["trace"]:
                if row[0] == "block":
                    counts.update(instruction["type"] for instruction in row[2])
    claimed = {14, 15, 18, 39, 40, 70, 71, 73, 200, 201, 216, 217, 240, 242, 243, 245, 246, 472}
    assert claimed <= counts.keys(), claimed - counts.keys()
    assert successful_programs == set(range(len(programs)))
    result = dict(passed=True, programs=len(programs), valid_requests=valid, generated_invalid=invalid,
                  successful_programs=len(successful_programs), new_native_handler_ids=sorted(claimed),
                  successful_observation_instruction_counts=dict(sorted(counts.items())),
                  limit="Finite recorded scalar forms; histogram is not exhaustive ISA coverage.")
    (ROOT / "rust/aarch64-bitops-integration/coverage.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in result.items() if k != "successful_observation_instruction_counts"}))


if __name__ == "__main__":
    main()
