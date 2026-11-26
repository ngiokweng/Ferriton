"""Restore and detach historical generated map-cache hardlinks from edited sources."""

import hashlib
import json
from pathlib import Path
import os

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/block-simplification-integration"


def main():
    """Restore only disposable map caches to the exact entry snapshot with atomic replacement."""
    baseline = json.loads((AUDIT / "baseline.json").read_text())
    before = {hashlib.sha256(p.read_bytes()).hexdigest(): p for p in (AUDIT / "before").rglob("*") if p.is_file()}
    restored = []
    for name, wanted in baseline["files"].items():
        if name in baseline["approved"]: continue
        path = ROOT / name
        if hashlib.sha256(path.read_bytes()).hexdigest() == wanted: continue
        assert "/native-build/map-crates/" in name and wanted in before, name
        temporary = path.with_name(path.name + ".detach")
        temporary.write_bytes(before[wanted].read_bytes())
        os.replace(temporary, path)
        restored.append(name)
    print(f"Detached {len(restored)} generated cache hardlinks; historical bytes restored")


if __name__ == "__main__":
    main()
