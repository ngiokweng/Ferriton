"""Preserve the current port and prepare one ARM32 completion characterization seam."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/arm32-completion-integration"


def convert(source):
    """Adapt retained verification mechanics in new files, preserving historical bytes."""
    return (source.replace("arm32-memory", "arm32-completion")
            .replace("arm32_memory", "arm32_completion")
            .replace("ARM32_MEMORY", "ARM32_COMPLETION")
            .replace("F4j", "F4k").replace("f4j", "f4k"))


def main():
    """Snapshot entry files and create the adapter before changing native execution routes."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution_arm32.rs",
                "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md",
                "rust/delivery-plan.md", "rust/semantics-plan.md"]
    if not (AUDIT / "baseline.json").exists():
        names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/arm32-completion-", "rust/research/arm32-completion-", "rust/reference/arm32_completion.py"))
                 and not any(s in n for s in ("/target/", "/gate-target/", "/tool-target/", "/cache-before/")) and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        for name in approved:
            target = AUDIT / "before" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        (AUDIT / "baseline.json").write_text(json.dumps(dict(approved=approved, files=files), indent=2) + "\n", encoding="utf-8")
    reference = convert((ROOT / "rust/reference/arm32_memory.py").read_text(encoding="utf-8"))
    reference = reference.replace('"pc", "n", "z", "c", "v")', '"pc", "n", "z", "c", "v", "sp", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r12")')
    reference = reference.replace('(arg["seed"] >> 3) & 1)):', '(arg["seed"] >> 3) & 1, 0x1020, seed ^ 0x12345678, seed, 6, 7, 8, 9, 10, 12)):')
    (ROOT / "rust/reference/arm32_completion.py").write_text(reference, encoding="utf-8")
    for name in ("setup.py", "characterize.py", "devcheck.py"):
        (HERE / name).write_text(convert((ROOT / "rust/arm32-memory-fixtures" / name).read_text(encoding="utf-8")), encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    row = '| F4k: ARM32 stack, table dispatch and DSP programs | Claimed by `codex-f4k-2026-11-25` | [Acceptance and impact](arm32-completion-plan.md). |\n'
    path.write_text(source.replace("| F4 remaining ARM execution coverage |", row + "| F4 remaining ARM execution coverage |", 1), encoding="utf-8")


if __name__ == "__main__":
    main()
