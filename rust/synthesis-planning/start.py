"""Preserve the pre-implementation workspace for the approved complete Synthesis module."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess


def main():
    """Capture current files and exact before-images of authorized integration edits."""
    root = Path(__file__).resolve().parents[2]
    audit = root / "rust/synthesis-integration"
    audit.mkdir(exist_ok=True)
    if (audit / "baseline.json").exists():
        raise RuntimeError("Synthesis baseline already exists; preserve the original")
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/Cargo.toml",
                "rust/arm-context-core/src/lib.rs", "rust/MAP.md", "rust/HANDOFF.md",
                "rust/delivery-plan.md", "rust/DECISIONS.md", "rust/PORT_MAP.md", "rust/synthesis-plan.md"]
    paths = subprocess.check_output(["git", "ls-files", "-co", "--exclude-standard", "-z"]).decode().split("\0")
    files = {}
    for name in sorted(set(filter(None, paths))):
        path = root / name
        if not path.is_file():
            continue
        files[name] = hashlib.sha256(path.read_bytes()).hexdigest()
        if name in approved:
            before = audit / "before" / name
            before.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, before)
    (audit / "baseline.json").write_text(json.dumps({"files": files, "approved": approved}, indent=2) + "\n")
    print(f"Preserved {len(files)} files for codex-synthesis-2026-11-27")


if __name__ == "__main__":
    main()
