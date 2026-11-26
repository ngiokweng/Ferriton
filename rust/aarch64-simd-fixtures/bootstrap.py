"""Preserve entry evidence and claim the complete remaining native SIMD capability."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-simd-integration"


def main():
    """Save exact shared-file before-images and all existing tracked evidence hashes."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
                "rust/arm-context-core/src/lib.rs", "rust/MAP.md", "rust/HANDOFF.md",
                "rust/DECISIONS.md", "rust/delivery-plan.md", "rust/semantics-plan.md",
                "rust/GLOSSARY.md"]
    path = AUDIT / "baseline.json"
    if not path.exists():
        names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/aarch64-simd-", "rust/research/aarch64-simd-"))
                 and (ROOT / n).is_file() and not any(s in n for s in ("/gate-target/", "/cache-before/", "/tool-target/", "/target/"))]
        for name in approved:
            target = AUDIT / "before" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        path.write_text(json.dumps(dict(approved=approved,
            files={n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}), indent=2) + "\n", encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    row = "| F4i: AArch64 native SIMD programs | Claimed by `codex-f4i-2026-11-25` | [Acceptance, dependencies and impact](aarch64-simd-plan.md). |\n"
    if row not in source:
        path.write_text(source.replace("| F4 remaining ARM execution coverage |", row + "| F4 remaining ARM execution coverage |", 1), encoding="utf-8")


if __name__ == "__main__":
    main()
