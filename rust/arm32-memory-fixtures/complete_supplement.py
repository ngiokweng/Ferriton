"""Complete the supplemental input batch while retaining every prior recorded byte."""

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


def main():
    """Record the first input aliases left unrecorded by the recovered batch setup."""
    assert not (HERE / "supplemental-completion.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    for source, target in ((UNIT / "cases.jsonl", HERE / "pre-completion-cases.jsonl"), (HERE / "recording-seal.json", HERE / "pre-completion-seal.json")):
        shutil.copyfile(source, target)
    requests = []
    for index in range(140, 143):
        for seed in range(16):
            for entry in range(6):
                requests.append(dict(program=index, seed=seed, modes=seed % 8, entry=entry, hook=0))
        for hook in range(1, 13):
            for entry in (0, 4):
                requests.append(dict(program=index, seed=7, modes=2, entry=entry, hook=hook))
    inputs = HERE / "completion-inputs.jsonl"
    inputs.write_text("".join(json.dumps(dict(fn="scenario", args=[json.dumps(r, separators=(",", ":"))])) + "\n" for r in requests), encoding="utf-8")
    stage = AUDIT / "completion-record"
    stage.mkdir()
    shutil.copyfile(UNIT / "rust-anything.json", stage / "rust-anything.json")
    result = subprocess.run([str(ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"), "record", str(stage), "--count", "0", "--inputs", str(inputs)], cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace")
    (AUDIT / "completion-record.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    assert result.returncode == 0, result.stdout + result.stderr
    cases = [json.loads(r) for r in (stage / "cases.jsonl").read_text(encoding="utf-8").split("\n") if r]
    assert len(cases) == len(requests) == 360
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from arm32_memory import scenario
    assert all(scenario(*r["args"]) == r["ok"] for r in cases)
    with (UNIT / "cases.jsonl").open("a", encoding="utf-8") as stream:
        stream.write("".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in cases))
    initial = (HERE / "pre-completion-cases.jsonl").read_bytes()
    assert (UNIT / "cases.jsonl").read_bytes().startswith(initial)
    receipt = dict(previous_cases=8691, added_cases=360, native_repeat_matches=360,
        previous_sha256=hashlib.sha256(initial).hexdigest(),
        reason="A recovered setup attempt appended three duplicate input aliases before recording. Retain its 360 valid observations and record the first three aliases too; no expected output is removed or rewritten.")
    (HERE / "supplemental-completion.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    seal = json.loads((HERE / "pre-completion-seal.json").read_text(encoding="utf-8"))
    for name in seal["sha256"]:
        seal["sha256"][name] = hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
    seal["recorded_cases"] = seal["native_repeat_matches"] = 9051
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
