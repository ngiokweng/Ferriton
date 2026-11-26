"""Seal the complete native observer and merged corpus before final validation."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Bind both observers, their native helper and merged expected bytes to this milestone."""
    path = HERE / "observer-seal.json"
    assert not path.exists()
    names = ["rust/reference/symbolic_assignment.py", "rust/reference/symbolic_assignment_complete.py", "rust/reference/symbolic_assignment_callbacks.py", "rust/symbolic-assignment-unit/cases.jsonl", "rust/symbolic-assignment-unit/recorded-from.json", "rust/symbolic-assignment-unit/rust-anything.json", "rust/symbolic-assignment-fixtures/native/observe.cpp", "rust/symbolic-assignment-fixtures/native/CMakeLists.txt", "rust/symbolic-assignment-fixtures/native-build/Release/_symbolic_assignment_oracle.pyd"]
    path.write_text(json.dumps(dict(preserved_initial_prefix=True, sha256={name:hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in names}), indent=2) + "\n")


if __name__ == "__main__":
    main()
