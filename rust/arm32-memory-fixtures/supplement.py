"""Append native STRH register-post-index cases before enabling that decoded form."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm32-memory-unit"
AUDIT = ROOT / "rust/arm32-memory-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Freeze the initial prefix, append three input programs and repeat new native observations."""
    assert not (HERE / "supplemental-recording.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    sys.path[:0] = [str(ROOT / "target/f4f-tools"), str(ROOT / "rust/reference")]
    from keystone import Ks, KS_ARCH_ARM, KS_MODE_ARM
    from arm32_memory import scenario
    for source, target in ((UNIT / "cases.jsonl", HERE / "initial-cases.jsonl"),
                           (HERE / "recording-seal.json", HERE / "initial-recording-seal.json"),
                           (HERE / "programs.json", HERE / "initial-programs.json")):
        if not target.exists():
            shutil.copyfile(source, target)
    programs = json.loads((HERE / "initial-programs.json").read_text(encoding="utf-8"))
    initial_count = len(programs)
    assembler = Ks(KS_ARCH_ARM, KS_MODE_ARM)
    for name, assembly in (("arm-strh-post-reg", "strh r2, [r11], r1"),
                           ("arm-strh-post-reg-negative", "strh r2, [r11], -r1"),
                           ("arm-strh-post-reg-conditional", "strheq r2, [r11], r1")):
        data, _ = assembler.asm(assembly, 0x4000)
        programs.append(dict(name=name, thumb=False, assembly=assembly,
                             blocks=[dict(address=0x4000, code=[bytes(data).hex()])]))
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    requests = []
    for index in range(initial_count, len(programs)):
        for seed in range(16):
            for entry in range(6):
                requests.append(dict(program=index, seed=seed, modes=seed % 8, entry=entry, hook=0))
        for hook in range(1, 13):
            for entry in (0, 4):
                requests.append(dict(program=index, seed=7, modes=2, entry=entry, hook=hook))
    inputs = HERE / "supplemental-inputs.jsonl"
    inputs.write_text("".join(json.dumps(dict(fn="scenario", args=[json.dumps(r, separators=(",", ":"))])) + "\n" for r in requests), encoding="utf-8")
    stage = AUDIT / "supplement-record"
    stage.mkdir(exist_ok=True)
    shutil.copyfile(UNIT / "rust-anything.json", stage / "rust-anything.json")
    result = subprocess.run([str(TOOL), "record", str(stage), "--count", "0", "--inputs", str(inputs)], cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace")
    (AUDIT / "supplement-record.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    assert result.returncode == 0, result.stdout + result.stderr
    wanted = {json.dumps(r, separators=(",", ":")) for r in requests}
    cases = [json.loads(r) for r in (stage / "cases.jsonl").read_text(encoding="utf-8").split("\n") if r]
    cases = [r for r in cases if r["args"][0] in wanted]
    assert len(cases) == len(requests)
    assert all(scenario(*r["args"]) == r["ok"] for r in cases)
    with (UNIT / "cases.jsonl").open("a", encoding="utf-8") as stream:
        stream.write("".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in cases))
    initial = (HERE / "initial-cases.jsonl").read_bytes()
    assert (UNIT / "cases.jsonl").read_bytes().startswith(initial)
    receipt = dict(initial_cases=8331, added_cases=len(cases), native_repeat_matches=len(cases),
        initial_sha256=hashlib.sha256(initial).hexdigest(), initial_programs=initial_count,
        reason="Native STRH accepts register post-index and spreads offset-register taint into base writeback; record before enabling the form.")
    (HERE / "supplemental-recording.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    seal = json.loads((HERE / "initial-recording-seal.json").read_text(encoding="utf-8"))
    for name in seal["sha256"]:
        seal["sha256"][name] = hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
    seal["recorded_cases"] = seal["native_repeat_matches"] = 8331 + len(cases)
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
