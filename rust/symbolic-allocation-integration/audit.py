"""Check the approved symbolic-allocation changes against the frozen baseline."""

from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "rust/symbolic-allocation-planning"
ALLOWED_BASELINE_CHANGES = {
    "Cargo.lock",
    "Cargo.toml",
    "rust/arm-context-core/src/lib.rs",
    "rust/ast-foundation-unit/src/port.rs",
}


def digest(path: Path) -> str:
    """Return the SHA-256 digest of a file's exact bytes."""
    return sha256(path.read_bytes()).hexdigest()


def main() -> None:
    """Verify every frozen pre-implementation artifact outside the approved delta."""
    baseline = json.loads((PLAN / "baseline.json").read_text(encoding="utf-8"))
    documentation = set(baseline["docs"])
    checked = 0
    for name, expected in baseline["files"].items():
        if name in ALLOWED_BASELINE_CHANGES:
            continue
        path = PLAN / "before" / name if name in documentation else ROOT / name
        actual = digest(path)
        if actual != expected:
            raise SystemExit(f"Frozen artifact changed outside the approved delta: {name}")
        checked += 1
    print(json.dumps({
        "checked_frozen_artifacts": checked,
        "documentation_before_images": len(documentation),
        "approved_baseline_changes": sorted(ALLOWED_BASELINE_CHANGES),
        "passed": True,
    }, sort_keys=True))


if __name__ == "__main__":
    main()
