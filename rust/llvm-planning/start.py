"""Preserve the workspace before implementing the approved complete LLVM module."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess


def main():
    """Seal existing files and retain before-images of integration edit locations."""
    root = Path(__file__).resolve().parents[2]
    audit = root / "rust/llvm-integration"
    audit.mkdir(exist_ok=True)
    if (audit / "baseline.json").exists():
        raise RuntimeError("LLVM baseline already exists; preserve the original")
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/Cargo.toml",
                "rust/arm-context-core/src/lib.rs", "rust/MAP.md", "rust/HANDOFF.md",
                "rust/delivery-plan.md", "rust/DECISIONS.md", "rust/PORT_MAP.md", "rust/llvm-plan.md"]
    names = subprocess.check_output(["git", "ls-files", "-co", "--exclude-standard", "-z"], cwd=root).decode().split("\0")
    files = {}
    for name in sorted(set(filter(None, names))):
        path = root / name
        if not path.is_file():
            continue
        files[name] = hashlib.sha256(path.read_bytes()).hexdigest()
        if name in approved:
            before = audit / "before" / name
            before.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, before)
    (audit / "baseline.json").write_text(json.dumps({"files": files, "approved": approved}, indent=2) + "\n", encoding="utf-8")
    print(f"Preserved {len(files)} files for codex-llvm-2026-11-27")


if __name__ == "__main__":
    main()
