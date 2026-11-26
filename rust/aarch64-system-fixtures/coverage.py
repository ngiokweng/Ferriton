"""Measure native handler, public-route and completed caller-program coverage."""

from collections import Counter
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Require all 21 claimed handlers and actual calibrated call/return execution."""
    programs = json.loads((ROOT / "rust/aarch64-system-fixtures/programs.json").read_text(encoding="utf-8"))
    counts, errors, routes, modes, hooks = (Counter() for _ in range(5))
    successful, called = set(), set()
    valid = invalid = 0
    for line in (ROOT / "rust/aarch64-system-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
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
        if result["error"] is None:
            successful.add(arg["program"])
            for row in result["trace"]:
                if row[0] == "block":
                    counts.update(i["type"] for i in row[2])
                    if programs[arg["program"]]["name"].startswith("calibrated-") and any(i["type"] == 241 for i in row[2]):
                        called.add((arg["program"], arg["entry"]))
        else:
            errors[result["error"]] += 1
    claimed = {8, 9, 32, 66, 68, 150, 209, 210, 223, 227, 231, 232, 377} | set(range(23, 27)) | set(range(28, 32))
    assert claimed <= counts.keys(), sorted(claimed - counts.keys())
    assert len(successful) == len(programs)
    callers = {index for index, program in enumerate(programs) if program["name"].startswith("calibrated-") and program["name"].endswith("-program")}
    assert {(index, route) for index in callers for route in range(6)} <= called
    receipt = dict(passed=True, programs=len(programs), successful_programs=len(successful),
        native_handler_ids=sorted(claimed), native_handlers=len(claimed), calibrated_callers=len(callers),
        calibrated_caller_routes=len(called), valid_requests=valid, generated_invalid=invalid,
        successful_instruction_counts=dict(counts), routes=dict(routes), modes=dict(modes), callbacks=dict(hooks), errors=dict(errors),
        limits="Finite system-register encodings, native PAC passthrough and single-thread barrier model. Initial Keystone ADR inputs retained; calibrated supplements execute every caller through RET.")
    (ROOT / "rust/aarch64-system-integration/coverage.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
