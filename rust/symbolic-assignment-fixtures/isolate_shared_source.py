"""Detach the production source from historical map hardlinks and restore their entry bytes."""

import hashlib
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/symbolic-assignment-integration"


def main():
    """Keep the new implementation while restoring byte-exact historical map staging files."""
    source = ROOT / "rust/ast-foundation-unit/src/port.rs"
    before = (AUDIT / "before/rust/ast-foundation-unit/src/port.rs").read_bytes()
    current = source.read_bytes()
    temp = source.with_suffix(".assignment-new")
    temp.write_bytes(current)
    os.replace(temp, source)
    historical = ROOT / "rust/block-simplification-integration/native-build/map-crates/ast-foundation-unit/src/port.rs"
    assert os.stat(source).st_ino != os.stat(historical).st_ino
    historical.write_bytes(before)
    assert source.read_bytes() == current
    baseline = json.loads((AUDIT / "baseline.json").read_text())
    checked = []
    for name, wanted in baseline["files"].items():
        if "/map-crates/ast-foundation-unit/src/port.rs" in name:
            assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
            checked.append(name)
    (AUDIT / "source-isolation.json").write_text(json.dumps(dict(production_detached=True, historical_entry_bytes_restored=True, checked=checked), indent=2) + "\n")
    print(f"Detached production source; {len(checked)} baseline historical links restored")


if __name__ == "__main__":
    main()
