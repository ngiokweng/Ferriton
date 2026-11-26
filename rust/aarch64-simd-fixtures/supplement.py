"""Append native parent-register callback cases without replacing the initial recording."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/aarch64-simd-unit"
AUDIT = ROOT / "rust/aarch64-simd-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Retain the original corpus as an exact prefix and seal new native-only observations."""
    assert not (HERE / "supplemental-recording.json").exists()
    for source, target in ((UNIT / "cases.jsonl", HERE / "initial-cases.jsonl"),
                           (HERE / "recording-seal.json", HERE / "initial-recording-seal.json"),
                           (ROOT / "rust/reference/aarch64_simd.py", HERE / "initial-reference.py")):
        shutil.copyfile(source, target)
    source = (ROOT / "rust/reference/aarch64_simd.py").read_text(encoding="utf-8")
    source = source.replace('arg["hook"] < 13', 'arg["hook"] < 15')
    source = source.replace('        trace.append(["write-register", register.getId(), str(value)])', '''        trace.append(["write-register", register.getId(), str(value)])
        if hook == 13 and not fired and register.getName() in ("q1", "q2"):
            fired = True
            raise RuntimeError("simd-vector-write-stop")
        if hook == 14 and not fired and register.getName() == "q0":
            fired = True
            owner.setConcreteRegisterValue(owner.registers.x11, 0x2000, False)''')
    (ROOT / "rust/reference/aarch64_simd.py").write_text(source, encoding="utf-8")
    programs = json.loads((HERE / "programs.json").read_text(encoding="utf-8"))
    requests = []
    for index, program in enumerate(programs):
        routes = range(6) if program["name"] in ("deinterleave-transform-store", "replicate-pack-store", "constant-vector-roundtrip") else (0, 1)
        for entry in routes:
            for hook in (13, 14):
                arg = dict(program=index, seed=7, modes=2, entry=entry, hook=hook)
                requests.append(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))]))
    inputs = HERE / "supplemental-inputs.jsonl"
    inputs.write_text("".join(json.dumps(r) + "\n" for r in requests), encoding="utf-8")
    stage = AUDIT / "supplement-record"
    stage.mkdir()
    shutil.copyfile(UNIT / "rust-anything.json", stage / "rust-anything.json")
    result = subprocess.run([str(TOOL), "record", str(stage), "--count", "0", "--inputs", str(inputs)], cwd=ROOT,
                            capture_output=True, encoding="utf-8", errors="replace")
    (AUDIT / "supplement-record.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    assert result.returncode == 0, result.stdout + result.stderr
    cases = [json.loads(r) for r in (stage / "cases.jsonl").read_text(encoding="utf-8").split("\n") if r]
    # Generated invalid requests are redundant; append exactly the requested native observations.
    wanted = {r["args"][0] for r in requests}
    cases = [r for r in cases if r["args"][0] in wanted]
    assert len(cases) == len(requests) and all("ok" in r for r in cases)
    with (UNIT / "cases.jsonl").open("a", encoding="utf-8") as stream:
        stream.write("".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in cases))
    shutil.copyfile(stage / "recorded-from.json", UNIT / "recorded-from.json")
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from aarch64_simd import scenario
    all_cases = [json.loads(r) for r in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if r]
    assert all(scenario(*r["args"]) == r["ok"] for r in all_cases)
    initial = (HERE / "initial-cases.jsonl").read_bytes()
    assert (UNIT / "cases.jsonl").read_bytes().startswith(initial)
    receipt = dict(initial_cases=len(all_cases) - len(cases), added_cases=len(cases),
                   initial_sha256=hashlib.sha256(initial).hexdigest(), native_repeat_matches=len(all_cases),
                   reason="Native writes use parent q-registers; add actual publication failure and live-base callback cases.")
    (HERE / "supplemental-recording.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    seal = json.loads((HERE / "initial-recording-seal.json").read_text(encoding="utf-8"))
    for name in seal["sha256"]:
        if name != "rust/arm-context-core/src/execution.rs":
            seal["sha256"][name] = hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
    seal["recorded_cases"] = seal["native_repeat_matches"] = len(all_cases)
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
