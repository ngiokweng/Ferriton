"""Preserve the F4b boundary and prepare input-only arithmetic characterization."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/aarch64-arithmetic-integration"


def main():
    """Save entry bytes before claiming or modifying the arithmetic capability."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
                "rust/arm-context-core/tests/aarch64_dataflow.rs", "rust/MAP.md",
                "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md",
                "rust/semantics-plan.md", "rust/GLOSSARY.md"]
    baseline = AUDIT / "baseline.json"
    if not baseline.exists():
        names = subprocess.check_output(
            ["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT
        ).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/aarch64-arithmetic-",
                 "rust/research/aarch64-arithmetic-")) and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        for name in approved:
            destination = AUDIT / "before" / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        baseline.write_text(json.dumps(dict(approved=approved, files=files), indent=2) + "\n", encoding="utf-8")
    reference = ROOT / "rust/reference/aarch64_arithmetic.py"
    if not reference.exists():
        source = (ROOT / "rust/reference/aarch64_bitops.py").read_text(encoding="utf-8")
        reference.write_text(source.replace("AArch64 bit manipulation", "AArch64 arithmetic")
            .replace("aarch64-bitops", "aarch64-arithmetic"), encoding="utf-8")
    for name in ("setup.py", "characterize.py", "devcheck.py"):
        target = HERE / name
        if not target.exists():
            source = (ROOT / "rust/aarch64-bitops-fixtures" / name).read_text(encoding="utf-8")
            source = source.replace("aarch64-bitops", "aarch64-arithmetic").replace("aarch64_bitops", "aarch64_arithmetic")
            target.write_text(source.replace("F4a", "F4b").replace("f4a_", "f4b_"), encoding="utf-8")


if __name__ == "__main__":
    main()
