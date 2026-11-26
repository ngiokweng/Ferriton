"""Record the final shared widening/scalar SIMD forms before adding their Rust routes."""

import hashlib
import json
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
    """Append native-only cases and preserve all prior programs and observations exactly."""
    assert not (HERE / "widening-recording.json").exists()
    sys.path[:0] = [str(ROOT / "target/f4f-tools"), str(ROOT / "rust/reference")]
    from keystone import Ks, KS_ARCH_ARM64
    assembler = Ks(KS_ARCH_ARM64, 0)
    shutil.copyfile(HERE / "programs.json", HERE / "pre-widening-programs.json")
    shutil.copyfile(UNIT / "cases.jsonl", HERE / "pre-widening-cases.jsonl")
    programs = json.loads((HERE / "programs.json").read_text(encoding="utf-8"))
    first = len(programs)
    for name in ("smull", "umull"):
        for dst, src in (("8h", "8b"), ("4s", "4h"), ("2d", "2s")):
            text = f"{name} v2.{dst}, v1.{src}, v3.{src}"
            programs.append(dict(name=f"{name}-{dst}", assembly=[text], blocks=[dict(address=0x4000, code=[bytes(assembler.asm(text)[0]).hex()])]))
        for dst, src, lane in (("4s", "4h", "h[3]"), ("2d", "2s", "s[1]")):
            text = f"{name} v2.{dst}, v1.{src}, v3.{lane}"
            programs.append(dict(name=f"{name}-lane-{dst}", assembly=[text], blocks=[dict(address=0x4000, code=[bytes(assembler.asm(text)[0]).hex()])]))
    for text in ("add d2, d1, d3", "sub d2, d1, d3", "neg d2, d1",
                 "mul v2.4s, v1.4s, v3.s[1]", "mul v2.8h, v1.8h, v3.h[3]"):
        programs.append(dict(name="final-" + text, assembly=[text], blocks=[dict(address=0x4000, code=[bytes(assembler.asm(text)[0]).hex()])]))
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    requests = []
    for index in range(first, len(programs)):
        matrix = [(s, s % 8, e, 0) for s in range(8) for e in (0, 1)]
        matrix += [(7, m, e, 0) for e in (2, 3, 4, 5) for m in (0, 2, 6)]
        matrix += [(7, 2, e, h) for h in range(1, 15) for e in (0, 1)]
        for seed, modes, entry, hook in matrix:
            arg = dict(program=index, seed=seed, modes=modes, entry=entry, hook=hook)
            requests.append(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))]))
    inputs = HERE / "widening-inputs.jsonl"
    inputs.write_text("".join(json.dumps(r) + "\n" for r in requests), encoding="utf-8")
    stage = AUDIT / "widening-record"
    stage.mkdir()
    shutil.copyfile(UNIT / "rust-anything.json", stage / "rust-anything.json")
    result = subprocess.run([str(TOOL), "record", str(stage), "--count", "0", "--inputs", str(inputs)], cwd=ROOT,
                            capture_output=True, encoding="utf-8", errors="replace")
    (AUDIT / "widening-record.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    assert result.returncode == 0, result.stdout + result.stderr
    wanted = {r["args"][0] for r in requests}
    cases = [json.loads(r) for r in (stage / "cases.jsonl").read_text(encoding="utf-8").split("\n") if r]
    cases = [r for r in cases if r["args"][0] in wanted]
    assert len(cases) == len(requests) and all("ok" in r for r in cases)
    with (UNIT / "cases.jsonl").open("a", encoding="utf-8") as stream:
        stream.write("".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in cases))
    shutil.copyfile(stage / "recorded-from.json", UNIT / "recorded-from.json")
    from aarch64_simd import scenario
    assert all(scenario(*case["args"]) == case["ok"] for case in cases)
    receipt = dict(added_programs=len(programs) - first, added_cases=len(cases), previous_programs=first,
        previous_cases_sha256=hashlib.sha256((HERE / "pre-widening-cases.jsonl").read_bytes()).hexdigest(),
        previous_programs_sha256=hashlib.sha256((HERE / "pre-widening-programs.json").read_bytes()).hexdigest(),
        recorded_before_widening_dispatch=True, native_repeat_matches=len(cases))
    (HERE / "widening-recording.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    seal = json.loads((HERE / "recording-seal.json").read_text(encoding="utf-8"))
    for name in seal["sha256"]:
        if name != "rust/arm-context-core/src/execution.rs":
            seal["sha256"][name] = hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
    seal["recorded_cases"] = seal["native_repeat_matches"] = len((UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines())
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
