"""Seal generated bindings without touching their bytes or the handwritten port."""

import hashlib
import json
from pathlib import Path


def main():
    """Persist fingerprints for independently generated Python and Rust wrappers."""
    root = Path(__file__).resolve().parents[2]
    unit = root / "rust/explicit-callback-unit"
    files = [unit / "src/lib.rs", unit / "build.rs"] + sorted((unit / "python").rglob("*.py"))
    seal = {p.relative_to(root).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
    target = root / "rust/explicit-callback-fixtures/generated-bindings-seal.json"
    assert not target.exists()
    target.write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
