"""Preserve entry evidence and reuse verification mechanics for one integer capability."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/arm32-integer-integration"


def convert(source):
    """Rename the retained transport without changing its historical files."""
    return source.replace("arm32-execution", "arm32-integer").replace("arm32_execution", "arm32_integer").replace("ARM32_EXECUTION", "ARM32_INTEGER")


def main():
    """Save exact entry bytes before modifying existing implementation or status."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution_arm32.rs",
                "rust/arm-context-core/src/execution_arm32_dataflow.rs", "rust/MAP.md",
                "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md",
                "rust/semantics-plan.md", "rust/GLOSSARY.md"]
    if not (AUDIT / "baseline.json").exists():
        names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/arm32-integer-", "rust/research/arm32-integer-")) and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        caches = [n for n in names if n.endswith(".rlib")]
        for name in approved + caches:
            target = AUDIT / ("before" if name in approved else "cache-before") / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        (AUDIT / "baseline.json").write_text(json.dumps(dict(approved=approved, files=files, saved_caches=caches), indent=2) + "\n", encoding="utf-8")
    for name in ("characterize.py", "coverage.py"):
        target = HERE / name
        if not target.exists():
            source = (ROOT / "rust/aarch64-comparison-fixtures" / name).read_text(encoding="utf-8")
            source = source.replace("aarch64-comparison", "arm32-integer").replace("aarch64_comparison", "arm32_integer").replace("F4d", "F4e")
            target.write_text(source, encoding="utf-8")
    reference = ROOT / "rust/reference/arm32_integer.py"
    if not reference.exists():
        reference.write_text(convert((ROOT / "rust/reference/arm32_execution.py").read_text(encoding="utf-8")), encoding="utf-8")
    for name in ("setup.py", "devcheck.py"):
        target = HERE / name
        if not target.exists():
            source = (ROOT / "rust/aarch64-comparison-fixtures" / name).read_text(encoding="utf-8")
            source = source.replace("aarch64-comparison", "arm32-integer").replace("aarch64_comparison", "arm32_integer").replace("F4d", "F4e").replace("f4d_", "f4e_")
            target.write_text(source, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    row = "| F4e: ARM32/Thumb integer programs | Claimed by `codex-f4e-2026-11-25` | [Acceptance, dependencies and test impact](arm32-integer-plan.md). |\n"
    if row not in source:
        path.write_text(source.replace("| F4 remaining ARM execution coverage |", row + "| F4 remaining ARM execution coverage |", 1), encoding="utf-8")


if __name__ == "__main__":
    main()
