"""Measure successful memory forms and partial-error routes in the frozen native corpus."""

from collections import Counter
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Require every claimed native memory handler and input program to succeed."""
    counts, successful, errors = Counter(), set(), Counter()
    valid = invalid = 0
    routes, modes, hooks = Counter(), Counter(), Counter()
    for line in (ROOT / "rust/aarch64-memory-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        result = json.loads(case["ok"])
        if not isinstance(result, dict):
            invalid += 1
            continue
        valid += 1
        arg = json.loads(case["args"][0])
        routes[arg["entry"]] += 1
        modes[arg["modes"]] += 1
        hooks[arg["hook"]] += 1
        if result["error"] is None and not any(result["faults"]):
            successful.add(arg["program"])
            for row in result["trace"]:
                if row[0] == "block":
                    counts.update(i["type"] for i in row[2])
        else:
            errors[result["error"] or str(result["faults"])] += 1
    claimed = (set(range(159, 200)) - {171}) | (set(range(348, 373)) - {354})
    programs = json.loads((ROOT / "rust/aarch64-memory-fixtures/programs.json").read_text(encoding="utf-8"))
    missing = sorted(set(range(len(programs))) - successful)
    assert not missing, [(i, programs[i]["name"]) for i in missing]
    assert claimed <= counts.keys(), sorted(claimed - counts.keys())
    result = dict(passed=True, programs=len(programs), successful_programs=len(successful),
        native_handler_ids=sorted(claimed), native_handlers=len(claimed), newly_supported_handlers=len(claimed)-2,
        successful_instruction_counts=dict(counts), valid_requests=valid, generated_invalid=invalid,
        routes=dict(routes), modes=dict(modes), callbacks=dict(hooks), errors=dict(errors),
        limits="Finite decoded scalar and scalar-vector memory forms. LD3/LD4 structure loads remain in the SIMD capability. LDAXP and STLXP have no native dispatch and remain unported.")
    (ROOT / "rust/aarch64-memory-integration/coverage.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
