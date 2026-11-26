"""Measure native handler and complete caller coverage in the immutable corpus."""

from collections import Counter
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm32-completion-integration"


def main():
    """Require all fifteen handlers, all public routes and complete stack/table workloads."""
    programs = json.loads((ROOT / "rust/arm32-completion-fixtures/programs.json").read_text(encoding="utf-8"))
    counts, errors, routes, modes, hooks = (Counter() for _ in range(5))
    successful, callers = set(), set()
    caller_names = {f"{arch}-{name}" for arch in ("arm", "thumb") for name in ("stack-dsp", "multi-copy", "wide-dot", "stack-return")}
    caller_names |= {"thumb-tbb-dispatch", "thumb-tbh-dispatch"}
    valid = invalid = 0
    for line in (ROOT / "rust/arm32-completion-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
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
        if result["error"] is None and all(fault == 0 for fault in result["faults"]):
            successful.add(arg["program"])
            for row in result["trace"]:
                if row[0] == "block":
                    counts.update(i["type"] for i in row[2])
            program = programs[arg["program"]]
            last = program["blocks"][-1]
            final_pc = last["address"] + sum(len(bytes.fromhex(code)) for code in last["code"])
            if program["name"] in caller_names and not arg["hook"] and int(result["registers"]["pc"][0]) == final_pc:
                callers.add((arg["program"], arg["entry"]))
        elif result["error"]:
            errors[result["error"]] += 1
    claimed = {3, 59, 94, 95, 144, 145, 155, 156, 202, 203, 240, 419, 420, 423, 424}
    assert claimed <= counts.keys(), claimed - counts.keys()
    assert len(successful) == len(programs)
    assert len(callers) == len(caller_names) * 6, (len(callers), len(caller_names))
    assert set(hooks) == set(range(13)) and set(routes) == set(range(6)) and set(modes) == set(range(8))
    receipt = dict(passed=True, programs=len(programs), successful_programs=len(successful),
        native_handler_ids=sorted(claimed), native_handlers=len(claimed), caller_programs=len(caller_names),
        completed_caller_routes=len(callers), valid_requests=valid, generated_invalid=invalid,
        successful_instruction_counts=dict(counts), routes=dict(routes), modes=dict(modes), callbacks=dict(hooks), errors=dict(errors),
        limits="Finite decoded ARM/Thumb forms; optimized overlapping SMLA native crashes excluded, no hardware conformance claim.")
    (AUDIT / "coverage.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    previous = json.loads((ROOT / "rust/aarch64-simd-integration/dispatch-inventory.json").read_text(encoding="utf-8"))
    for name, wanted in previous["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted
    assert previous["passed"] and previous["native_dispatched_ids"] == previous["rust_routed_ids"] == 175
    (AUDIT / "dispatch-inventory.json").write_text(json.dumps(previous, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
