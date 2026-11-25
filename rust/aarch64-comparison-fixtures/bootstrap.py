"""Preserve the entry boundary and prepare F4d's native characterization seam."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/aarch64-comparison-integration"


def convert(source):
    """Reuse F4c mechanics under fresh names without altering historical evidence."""
    return (source.replace("aarch64-select", "aarch64-comparison")
            .replace("aarch64_select", "aarch64_comparison")
            .replace("AARCH64_SELECT", "AARCH64_COMPARISON")
            .replace("conditional selection", "conditional comparison")
            .replace("conditional-selection", "conditional-comparison")
            .replace("F4c", "F4d").replace("f4c_", "f4d_"))


def main():
    """Freeze existing files before claiming one complete conditional-comparison capability."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
                "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                "rust/delivery-plan.md", "rust/semantics-plan.md", "rust/GLOSSARY.md"]
    baseline = AUDIT / "baseline.json"
    if not baseline.exists():
        names = subprocess.check_output(
            ["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT
        ).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/aarch64-comparison-",
                 "rust/research/aarch64-comparison-")) and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        for name in approved:
            destination = AUDIT / "before" / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        # Preserve generated artifacts too, so rebuilding can restore exact entry bytes.
        caches = [n for n in names if n.endswith(".rlib")]
        for name in caches:
            destination = AUDIT / "cache-before" / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        baseline.write_text(json.dumps(dict(approved=approved, files=files,
                                            saved_caches=caches), indent=2) + "\n", encoding="utf-8")
    reference = ROOT / "rust/reference/aarch64_comparison.py"
    if not reference.exists():
        reference.write_text(convert((ROOT / "rust/reference/aarch64_select.py").read_text(encoding="utf-8")), encoding="utf-8")
    for name in ("setup.py", "characterize.py", "devcheck.py", "entry_audit.py", "coverage.py"):
        target = HERE / name
        if not target.exists():
            target.write_text(convert((ROOT / "rust/aarch64-select-fixtures" / name).read_text(encoding="utf-8")), encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    row = "| F4d: AArch64 conditional comparisons | Claimed by `codex-f4d-2026-11-25` | [Acceptance, dependencies and test impact](aarch64-comparison-plan.md). |\n"
    if row not in source:
        source = source.replace("| F4 remaining ARM execution coverage |", row + "| F4 remaining ARM execution coverage |", 1)
        path.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
