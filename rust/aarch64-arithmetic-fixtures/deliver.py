"""Finish final review in isolated processes, then publish and audit the delivery."""

import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/aarch64-arithmetic-integration"


def main():
    """Require every fresh receipt and preserved source before marking F4b delivered."""
    verify = ROOT / "rust/aarch64-arithmetic-unit/verify.py"
    subprocess.run([sys.executable, str(HERE / "final_review.py")], check=True)
    subprocess.run([sys.executable, str(verify), "--phase", "report"], check=True)
    subprocess.run([sys.executable, str(HERE / "finalize.py")], check=True)
    module_spec = importlib.util.spec_from_file_location("f4b_delivery_audit", verify)
    verifier = importlib.util.module_from_spec(module_spec)
    module_spec.loader.exec_module(verifier)
    verifier.preserve()
    receipt = verifier.read(AUDIT / "validation.json")
    for name, wanted in receipt["source_sha256"].items():
        assert verifier.digest(ROOT / name) == wanted, name
    checkpoint = ROOT / "rust/aarch64-arithmetic-unit/CHECKPOINT.md"
    verifier.write(AUDIT / "final-audit.json", dict(
        passed=True, current_sources_match_validation=True,
        final_retained_rust=receipt["final_retained_rust"],
        preservation=verifier.read(AUDIT / "preservation.json"),
        checkpoint_sha256=hashlib.sha256(checkpoint.read_bytes()).hexdigest()))
    print(json.dumps(dict(delivered=True, cases=receipt["cases"], workspace_tests=receipt["workspace"]["tests"]["passed_tests"])))


if __name__ == "__main__":
    main()
