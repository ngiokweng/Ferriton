"""Measure executed native SIMD handlers, intentional failures and complete public callers."""

from collections import Counter
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Require all claimed handlers and successful caller execution across six routes."""
    programs = json.loads((ROOT / "rust/aarch64-simd-fixtures/programs.json").read_text(encoding="utf-8"))
    counts, errors, routes, modes, hooks = (Counter() for _ in range(5))
    covered, successful, callers = set(), set(), set()
    valid = invalid = 0
    caller_names = {"deinterleave-transform-store", "replicate-pack-store", "constant-vector-roundtrip"}
    vector_failures = live_base = 0
    for line in (ROOT / "rust/aarch64-simd-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        result = json.loads(case["ok"])
        if not isinstance(result, dict):
            invalid += 1
            continue
        valid += 1
        arg = json.loads(case["args"][0])
        covered.add(arg["program"])
        routes[arg["entry"]] += 1
        modes[arg["modes"]] += 1
        hooks[arg["hook"]] += 1
        if result["error"] is None:
            successful.add(arg["program"])
            for row in result["trace"]:
                if row[0] == "block":
                    counts.update(i["type"] for i in row[2])
            program = programs[arg["program"]]
            final_pc = program["blocks"][-1]["address"] + 4 * len(program["blocks"][-1]["code"])
            if (program["name"] in caller_names and arg["hook"] == 0
                    and all(fault == 0 for fault in result["faults"])
                    and int(result["registers"]["pc"][0]) == final_pc):
                callers.add((arg["program"], arg["entry"]))
        else:
            errors[result["error"]] += 1
        vector_failures += result["error"] == "simd-vector-write-stop"
        live_base += arg["hook"] == 14 and int(result["registers"]["x11"][0]) >= 0x2000
    claimed = {124, 155, 156, 157, 158, 205, 415, 449}
    assert claimed <= counts.keys(), claimed - counts.keys()
    assert {302, 419} <= counts.keys()
    assert len(covered) == len(programs)
    assert len(callers) == len(caller_names) * 6
    assert set(hooks) == set(range(15)) and set(routes) == set(range(6)) and set(modes) == set(range(8))
    assert vector_failures and live_base
    receipt = dict(passed=True, programs=len(programs), successful_programs=len(successful),
        native_handler_ids=sorted(claimed), native_handlers=len(claimed),
        caller_programs=len(caller_names), completed_caller_routes=len(callers),
        valid_requests=valid, generated_invalid=invalid, successful_instruction_counts=dict(counts),
        routes=dict(routes), modes=dict(modes), callbacks=dict(hooks), errors=dict(errors),
        actual_parent_register_failures=vector_failures, actual_live_base_mutations=live_base,
        limits="Finite decoded native SIMD forms; preserves packed scalar-handler semantics and explicit native errors.")
    (ROOT / "rust/aarch64-simd-integration/coverage.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
