"""Measure successful native instruction forms and complete six-route memory programs."""

from collections import Counter
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm32-memory-integration"


def main():
    """Require all ten handlers, modes, callbacks and caller routes in the sealed corpus."""
    programs = json.loads((ROOT / "rust/arm32-memory-fixtures/programs.json").read_text(encoding="utf-8"))
    counts, errors, routes, modes, hooks = (Counter() for _ in range(5))
    successful, callers = set(), set()
    valid = invalid = 0
    caller_names = {f"{arch}-{name}" for arch in ("arm", "thumb") for name in ("packet", "pair-copy", "exclusive-success")}
    for line in (ROOT / "rust/arm32-memory-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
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
            final_pc = 0x4000 + sum(len(bytes.fromhex(c)) for c in program["blocks"][0]["code"])
            if program["name"] in caller_names and arg["hook"] == 0 and int(result["registers"]["pc"][0]) == final_pc:
                callers.add((arg["program"], arg["entry"]))
        elif result["error"]:
            errors[result["error"]] += 1
    claimed = {62, 63, 64, 68, 70, 72, 205, 206, 207, 211}
    assert claimed <= counts.keys(), claimed - counts.keys()
    assert len(successful) == len(programs)
    assert len(callers) == len(caller_names) * 6
    assert set(hooks) == set(range(13)) and set(routes) == set(range(6)) and set(modes) == set(range(8))
    receipt = dict(passed=True, programs=len(programs), successful_programs=len(successful),
        native_handler_ids=sorted(claimed), native_handlers=len(claimed), caller_programs=len(caller_names),
        completed_caller_routes=len(callers), valid_requests=valid, generated_invalid=invalid,
        successful_instruction_counts=dict(counts), routes=dict(routes), modes=dict(modes), callbacks=dict(hooks), errors=dict(errors),
        limits="Finite native ARM/Thumb narrow/pair/word-exclusive forms; no hardware atomicity claim.")
    (AUDIT / "coverage.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    # Recheck the AArch64-first decision against current production bytes without rewriting old evidence.
    previous = json.loads((ROOT / "rust/aarch64-simd-integration/dispatch-inventory.json").read_text(encoding="utf-8"))
    for name, wanted in previous["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted
    assert previous["passed"] and previous["native_dispatched_ids"] == previous["rust_routed_ids"] == 175
    (AUDIT / "dispatch-inventory.json").write_text(json.dumps(previous, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
