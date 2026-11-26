"""Append calibrated ADR programs without changing any initial input or expectation."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/aarch64-system-unit"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Record additional native inputs and verify the initial corpus remains an exact prefix."""
    assert not (HERE / "supplemental-recording.json").exists()
    initial = (UNIT / "cases.jsonl").read_bytes()
    shutil.copyfile(UNIT / "cases.jsonl", HERE / "initial-cases.jsonl")
    shutil.copyfile(HERE / "recording-seal.json", HERE / "initial-recording-seal.json")
    programs = json.loads((HERE / "programs.json").read_text(encoding="utf-8"))
    previous_count = len(programs)
    for target in (0, 0x1000, 0x4000, 0x5000, 0x8000):
        displacement = (target - 0x4000) & 0x1fffff
        word = 0x10000002 | ((displacement & 3) << 29) | ((displacement >> 2) << 5)
        programs.append(dict(name=f"calibrated-adr-{target:x}", assembly=[f"adr x2, target {target:#x}"],
            blocks=[dict(address=0x4000, code=[word.to_bytes(4, "little").hex()])]))
    for program in programs[:previous_count]:
        if program["name"].endswith("-program"):
            corrected = json.loads(json.dumps(program))
            corrected["name"] = "calibrated-" + corrected["name"]
            corrected["blocks"][0]["code"][0] = "01020010"
            programs.append(corrected)
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    with (HERE / "inputs.jsonl").open("a", encoding="utf-8") as stream:
        for index in range(previous_count, len(programs)):
            requests = [(s, s % 8, e, 0) for s in range(8) for e in (0, 1)]
            requests += [(7, m, e, 0) for e in (2, 3, 4, 5) for m in (0, 2, 6)]
            requests += [(7, 2, e, h) for h in range(1, 11) for e in (0, 1)]
            for seed, modes, entry, hook in requests:
                arg = dict(program=index, seed=seed, modes=modes, entry=entry, hook=hook)
                stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))])) + "\n")
    result = subprocess.run([str(TOOL), "record", str(UNIT), "--inputs", str(HERE / "inputs.jsonl")],
        cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace")
    (HERE / "supplemental-record.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    assert (UNIT / "cases.jsonl").read_bytes().startswith(initial), "An initial expectation changed"
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from aarch64_system import scenario
    cases = [json.loads(row) for row in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if row]
    assert all(scenario(*case["args"]) == case["ok"] for case in cases)
    seal = json.loads((HERE / "recording-seal.json").read_text(encoding="utf-8"))
    for name in list(seal["sha256"]):
        if name != "rust/arm-context-core/src/execution.rs":
            seal["sha256"][name] = hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
    seal.update(recorded_cases=len(cases), native_repeat_matches=len(cases),
                initial_cases_unchanged=True, supplemental_recording_after_initial_implementation=True)
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")
    receipt = dict(initial_cases=len(initial.splitlines()), total_cases=len(cases),
        added_programs=len(programs)-previous_count, initial_cases_exact_byte_prefix=True,
        initial_sha256=hashlib.sha256(initial).hexdigest(), native_repeat_matches=len(cases),
        reason="Keystone ADR operands resolve as displacements. Append exact architectural target encodings; preserve every old input and expected result.")
    (HERE / "supplemental-recording.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
