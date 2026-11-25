"""Measure successful native forms and error/reentry routes in the frozen corpus."""

from collections import Counter
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Require every claimed handler and program to occur in a successful observation."""
    counts, successful, errors = [Counter(), Counter()], [set(), set()], Counter()
    valid, invalid = 0, 0
    for line in (ROOT / "rust/arm-field-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        result = json.loads(case["ok"])
        if not isinstance(result, dict):
            invalid += 1
            continue
        valid += 1
        arg = json.loads(case["args"][0])
        if result["error"] is None:
            successful[arg["arch"]].add(arg["program"])
            for row in result["trace"]:
                if row[0] == "block":
                    counts[arg["arch"]].update(i["type"] for i in row[2])
        else:
            errors[result["error"]] += 1
    claimed = [set([9, 10, 109, 110, 111, 112, 123, 219, 220, 221, 222, 223, 224, 231, 256, 257, 258, 259, 260, 261]),
               set([465, 466, 467, 468, 469, 470, 479, 480, 481, 483, 484])]
    coverage = {}
    for arch, name in enumerate(("arm32", "aarch64")):
        programs = json.loads((ROOT / "rust/arm-field-fixtures" / (name + "-programs.json")).read_text(encoding="utf-8"))
        assert successful[arch] == set(range(len(programs)))
        assert claimed[arch] <= counts[arch].keys(), claimed[arch] - counts[arch].keys()
        coverage[name] = dict(programs=len(programs), successful_programs=len(successful[arch]),
            new_native_handler_ids=sorted(claimed[arch]), successful_instruction_counts=dict(counts[arch]))
    receipt = dict(passed=True, valid_requests=valid, generated_invalid=invalid, errors=dict(errors), architectures=coverage,
        limit="Finite decoded scalar forms; Thumb DSP add/paired encodings and arbitrary malformed prepared operands are not recorded.")
    (ROOT / "rust/arm-field-integration/coverage.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
