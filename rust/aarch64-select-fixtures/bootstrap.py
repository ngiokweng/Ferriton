"""Preserve the entry boundary and prepare F4c characterization helpers."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/aarch64-select-integration"


def convert(source):
    """Adapt retained mechanics to the new capability without changing their originals."""
    return (source.replace("aarch64-arithmetic", "aarch64-select")
            .replace("aarch64_arithmetic", "aarch64_select")
            .replace("AARCH64_ARITHMETIC", "AARCH64_SELECT")
            .replace("AArch64 arithmetic", "AArch64 conditional selection")
            .replace("F4b", "F4c").replace("f4b_", "f4c_"))


def main():
    """Save source before-images, then create a fresh input-only verification seam."""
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
        names = [n for n in names if not n.startswith(("rust/aarch64-select-",
                 "rust/research/aarch64-select-")) and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        for name in approved:
            destination = AUDIT / "before" / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        baseline.write_text(json.dumps(dict(approved=approved, files=files), indent=2) + "\n", encoding="utf-8")
    reference = ROOT / "rust/reference/aarch64_select.py"
    if not reference.exists():
        reference.write_text(convert((ROOT / "rust/reference/aarch64_arithmetic.py").read_text(encoding="utf-8")), encoding="utf-8")
    for name in ("setup.py", "characterize.py", "devcheck.py", "entry_audit.py"):
        target = HERE / name
        if not target.exists():
            target.write_text(convert((ROOT / "rust/aarch64-arithmetic-fixtures" / name).read_text(encoding="utf-8")), encoding="utf-8")


if __name__ == "__main__":
    main()
