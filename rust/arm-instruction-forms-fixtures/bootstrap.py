"""Preserve the approved ARM module's entry state before any production edits."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm-instruction-forms-integration"


def main():
    """Snapshot mutable shared sources and fingerprint all retained repository evidence."""
    AUDIT.mkdir(exist_ok=True)
    path = AUDIT / "baseline.json"
    if path.exists():
        return
    names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
    names = [name for name in names if not name.startswith("rust/arm-instruction-forms-")
             and (ROOT / name).is_file()
             and not any(part in name for part in ("/target/", "/gate-target/", "/tool-target/", "/cache-before/"))]
    approved = {"Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md"}
    approved.update(name for name in names if name.startswith("rust/arm-context-core/src/"))
    for family in ("aarch64", "arm32", "arm-operands", "architecture-values", "ast-foundation"):
        approved.update(name for name in names if name.startswith(f"rust/{family}-unit/src/") and name.endswith(".rs"))
    for name in sorted(approved):
        target = AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target)
    baseline = {"approved": sorted(approved), "files": {name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in names}}
    path.write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8")
    print(f"Preserved {len(names)} entry files and {len(approved)} shared before-images")


if __name__ == "__main__":
    main()
