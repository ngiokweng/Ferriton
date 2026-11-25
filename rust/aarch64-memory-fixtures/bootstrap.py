"""Preserve the entry state and claim one AArch64 memory capability."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-memory-integration"


def main():
    """Snapshot changed shared sources and retain hashes of historical evidence."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
                "rust/arm-context-core/src/cpu.rs", "rust/arm-context-core/src/lib.rs", "rust/MAP.md", "rust/HANDOFF.md",
                "rust/DECISIONS.md", "rust/delivery-plan.md", "rust/semantics-plan.md",
                "rust/GLOSSARY.md"]
    if not (AUDIT / "baseline.json").exists():
        names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/aarch64-memory-", "rust/research/aarch64-memory-"))
                 and (ROOT / n).is_file() and not any(s in n for s in ("/gate-target/", "/cache-before/", "/tool-target/", "/target/"))]
        for name in approved:
            target = AUDIT / "before" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        (AUDIT / "baseline.json").write_text(json.dumps(dict(approved=approved,
            files={n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}), indent=2) + "\n", encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    row = "| F4g: AArch64 memory programs | Claimed by `codex-f4g-2026-11-25` | [Acceptance, dependencies and impact](aarch64-memory-plan.md). |\n"
    if row not in source:
        source = source.replace("| F4 remaining ARM execution coverage |", row + "| F4 remaining ARM execution coverage |", 1)
        path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    source = path.read_text(encoding="utf-8")
    note = "\nCurrent priority (2026-11-25): complete the AArch64 architecture before\nfurther ARM32/Thumb porting. Keep capability-sized units. AArch64 W-register\nforms remain part of the 64-bit architecture. F4g groups scalar memory families,\npairs and exclusive programs; remaining AArch64 system/control and SIMD groups\nfollow before resuming 32-bit coverage.\n"
    if note not in source:
        source = source.replace("## Delivery boundary", note + "\n## Delivery boundary", 1)
        path.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
