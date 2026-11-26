"""Expand the recorded impact boundary before editing shared UDF dispatch."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/block-simplification-integration"


def main():
    """Keep the exact entry source and authorize only its already-characterized UDF fix."""
    baseline = json.loads((AUDIT / "baseline.json").read_text())
    name = "rust/arm-context-core/src/execution.rs"
    source = ROOT / name
    assert hashlib.sha256(source.read_bytes()).hexdigest() == baseline["files"][name]
    destination = AUDIT / "before" / name
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    target = AUDIT / "additional-approved.json"
    assert not target.exists()
    target.write_text(json.dumps([name], indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
