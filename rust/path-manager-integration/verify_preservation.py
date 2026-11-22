"""Audit the 3,909 artifacts preserved by the PathManager planning checkpoint."""
import hashlib
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BASELINE = ROOT / "rust/path-manager-planning/baseline.json"
OUT = HERE / "preservation.json"

REASONS = {
    "Cargo.toml": "Add the PathManager verification facade to the workspace.",
    "Cargo.lock": "Record the new local PathManager verification package.",
    "rust/DECISIONS.md": "Record ADR-031 approval and implementation evidence.",
    "rust/GLOSSARY.md": "Mark PathManager implemented.",
    "rust/HANDOFF.md": "Hand off the completed PathManager checkpoint.",
    "rust/MAP.md": "Mark the implementation claim complete.",
    "rust/PORT_MAP.md": "Refresh the measured adapter map to 17/17 exact ports.",
    "rust/ast-foundation-unit/src/port.rs": "Add PathManager to the shared AST model.",
    "rust/ast-foundation-unit/.rust-anything/diff-history.jsonl":
        "Record exact replay against the extended shared source.",
}
for unit in (
    "aarch64", "architecture-values", "arm-operands", "arm32",
    "ast-array", "ast-bitvector", "ast-foundation", "ast-predicate",
    "ast-statement", "ast-transform", "concrete-cpu", "instruction",
    "modes", "numeric", "path-constraint", "symbolic-variable",
):
    REASONS[f"rust/{unit}-unit/python/ferriton_{unit.replace('-', '_')}/_native.pyd"] = (
        "Rebuild the retained facade against the updated shared Rust source."
    )


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


baseline = json.loads(BASELINE.read_text(encoding="utf-8"))["sha256"]
changed = []
missing = []
unexpected = []
protected = []
for relative, expected in baseline.items():
    path = ROOT / relative
    if not path.is_file():
        missing.append(relative)
        continue
    actual = digest(path)
    if actual != expected:
        reason = REASONS.get(relative)
        row = {"path": relative, "before": expected, "after": actual,
               "reason": reason or "UNEXPECTED"}
        changed.append(row)
        if reason is None:
            unexpected.append(relative)
    if relative.endswith(("cases.jsonl", "recorded-from.json", "src/lib.rs")):
        if actual != expected:
            protected.append(relative)

result = {
    "passed": not (missing or unexpected or protected),
    "baseline_artifacts": len(baseline),
    "unchanged_artifacts": len(baseline) - len(changed),
    "changed_artifacts": len(changed),
    "changed_paths": changed,
    "missing_paths": missing,
    "unexpected_changes": unexpected,
    "prior_recordings_bindings_and_unit_sources_unchanged": not protected,
    "protected_changes": protected,
    "new_checkpoint_paths": [
        "rust/path-manager-unit/",
        "rust/path-manager-integration/",
    ],
}
OUT.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print(f"preservation {'passed' if result['passed'] else 'failed'}: "
      f"{result['unchanged_artifacts']}/{result['baseline_artifacts']} prior artifacts unchanged; "
      f"{result['changed_artifacts']} expected changes")
if not result["passed"]:
    raise SystemExit(1)
