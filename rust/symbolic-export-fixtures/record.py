"""Record and repeat native truth before any export implementation is installed."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/symbolic-export-unit"
AUDIT = ROOT / "rust/symbolic-export-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Bridge and record the native adapter, then verify every frozen request twice."""
    assert not (HERE / "recording-seal.json").exists(), "Never overwrite sealed native ground truth"
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import symbolic_export as original
    fixture_path = HERE / "programs.json"
    fixtures = json.loads(fixture_path.read_text(encoding="utf-8"))
    for fixture in fixtures:
        fixture["ops"] = [op for op in fixture["ops"] if op[0] != "disassembly"]
    fixture_path.write_text(json.dumps(fixtures, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    # Probe complete fixture construction before the recorder generates its edge cases.
    for i, fixture in enumerate(original._programs()):
        request = json.dumps(dict(case=i, representation=2, comments=True, assertions=True))
        original.scenario(request)
        print(i, fixture["name"], flush=True)
    commands = [
        ["analyze", ROOT / "rust/reference", "--json"],
        ["bridge", ROOT / "rust/reference", "symbolic_export.py", "--name", "ferriton-symbolic-export", "--out", UNIT],
        ["record", UNIT, "--inputs", HERE / "inputs.jsonl"],
    ]
    for command in commands:
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (AUDIT / (command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError(result.stderr + result.stdout)
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for repeat in range(2):
        for case in cases:
            assert original.scenario(*case["args"]) == case["ok"], case["args"]
        print(f"Native pass {repeat + 1}: {len(cases)} exact", flush=True)
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/symbolic_export.py",
             HERE / "programs.json", HERE / "inputs.jsonl"]
    seal = dict(cases=len(cases), native_repeats=2,
                sha256={p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
