"""Seal generated files independently of the handwritten Rust implementation."""

import hashlib
import json
from pathlib import Path


def main():
    """Record exact generated binding bytes so later checks detect accidental edits."""
    root = Path(__file__).resolve().parents[2]
    unit = root / "rust/engine-lifecycle-unit"
    files = [unit / "src/lib.rs", unit / "build.rs"] + sorted((unit / "python").rglob("*.py"))
    seal = {p.relative_to(root).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
    target = root / "rust/engine-lifecycle-fixtures/generated-bindings-seal.json"
    assert not target.exists()
    target.write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__": main()
