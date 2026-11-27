"""Record native ARM form ground truth with rust-anything and seal an independent repeat."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm-instruction-forms-unit"
AUDIT = ROOT / "rust/arm-instruction-forms-integration"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"


def main():
    """Record validated requests, compare preflight returns and fingerprint immutable evidence."""
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    command = [str(TOOL), "record", str(UNIT), "--inputs", str(HERE / "inputs.jsonl")]
    result = subprocess.run(command, cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace")
    (AUDIT / "record.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr)[-5000:])
    expected = {row["args"][0]: row["ok"] for row in map(json.loads, (HERE / "native-outputs.jsonl").read_text(encoding="utf-8").splitlines())}
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    initial = HERE / "initial-cases.jsonl"
    if initial.exists():
        assert (UNIT / "cases.jsonl").read_bytes().startswith(initial.read_bytes()), "Recorded prefix changed"
    prior = AUDIT / "before-branch-extension/rust/arm-instruction-forms-unit/cases.jsonl"
    if prior.exists():
        before = [json.loads(line) for line in prior.read_text(encoding="utf-8").split("\n") if line]
        assert cases[:len(before)] == before, "Previously recorded cases changed"
    prior = AUDIT / "before-helper-extension/rust/arm-instruction-forms-unit/cases.jsonl"
    if prior.exists():
        assert (UNIT / "cases.jsonl").read_bytes().startswith(prior.read_bytes()), "Supplemental prefix changed"
    prior = AUDIT / "before-final-conditions/rust/arm-instruction-forms-unit/cases.jsonl"
    if prior.exists():
        assert (UNIT / "cases.jsonl").read_bytes().startswith(prior.read_bytes()), "Helper prefix changed"
    prior = AUDIT / "before-original-tests/rust/arm-instruction-forms-unit/cases.jsonl"
    if prior.exists():
        assert (UNIT / "cases.jsonl").read_bytes().startswith(prior.read_bytes()), "Condition prefix changed"
    prior = AUDIT / "before-native-boundaries/rust/arm-instruction-forms-unit/cases.jsonl"
    if prior.exists():
        assert (UNIT / "cases.jsonl").read_bytes().startswith(prior.read_bytes()), "Original-test prefix changed"
    prior = AUDIT / "before-program-routes/rust/arm-instruction-forms-unit/cases.jsonl"
    if prior.exists():
        assert (UNIT / "cases.jsonl").read_bytes().startswith(prior.read_bytes()), "Boundary prefix changed"
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from arm_instruction_forms import scenario
    for case in cases:
        assert scenario(*case["args"]) == case["ok"], case["args"]
        if case["args"][0] in expected:
            assert case["ok"] == expected[case["args"][0]], case["args"]
    files = [HERE / name for name in ("programs.json", "inputs.jsonl", "native-outputs.jsonl")]
    files += [UNIT / name for name in ("cases.jsonl", "recorded-from.json", "src/lib.rs", "build.rs", "python/ferriton_arm_instruction_forms/__init__.py")]
    files += [ROOT / "rust/reference/arm_instruction_forms.py"]
    receipt = {"cases": len(cases), "independent_preflight_cases": len(expected), "repeated_exact": len(cases),
               "sha256": {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in files}}
    (HERE / "recording-seal.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: value for key, value in receipt.items() if key != "sha256"}), flush=True)


if __name__ == "__main__":
    main()
