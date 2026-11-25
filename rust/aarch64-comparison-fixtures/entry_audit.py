"""Diagnose entry-boundary changes without rewriting the baseline evidence."""

import hashlib
import json
from pathlib import Path


def main():
    """List changed files outside the declared editable source/document boundary."""
    root = Path(__file__).resolve().parents[2]
    baseline = json.loads((root / "rust/aarch64-comparison-integration/baseline.json").read_text())
    changed = [name for name, wanted in baseline["files"].items()
               if name not in baseline["approved"] and (not (root / name).exists()
               or hashlib.sha256((root / name).read_bytes()).hexdigest() != wanted)]
    print(json.dumps(changed, indent=2))
    print("Changed outside approved source boundary:", len(changed))


if __name__ == "__main__":
    main()
