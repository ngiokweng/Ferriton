"""Preserve the entry state and prepare one cross-architecture characterization seam."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/arm-field-integration"


def main():
    """Save historical bytes before claiming the capability or changing dispatch."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
                "rust/arm-context-core/src/execution_arm32.rs", "rust/MAP.md", "rust/HANDOFF.md",
                "rust/DECISIONS.md", "rust/delivery-plan.md", "rust/semantics-plan.md", "rust/GLOSSARY.md"]
    if not (AUDIT / "baseline.json").exists():
        names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/arm-field-", "rust/research/arm-field-")) and (ROOT / n).is_file()]
        caches = [n for n in names if n.endswith(".rlib") and "/cache-before/" not in n]
        for name in approved + caches:
            target = AUDIT / ("before" if name in approved else "cache-before") / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        (AUDIT / "baseline.json").write_text(json.dumps(dict(approved=approved,
            files={n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}, saved_caches=caches), indent=2) + "\n", encoding="utf-8")
    for arch, old in (("arm32", "arm32_integer"), ("aarch64", "aarch64_bitops")):
        source = (ROOT / "rust/reference" / (old + ".py")).read_text(encoding="utf-8")
        source = source.replace(old.replace("_", "-") + "-fixtures/programs.json", "arm-field-fixtures/" + arch + "-programs.json")
        (ROOT / "rust/reference" / ("arm_field_" + arch + ".py")).write_text(source, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    row = "| F4f: ARM field parsing and packing programs | Claimed by `codex-f4f-2026-11-25` | [Acceptance, dependencies and impact](arm-field-plan.md). |\n"
    if row not in source:
        path.write_text(source.replace("| F4 remaining ARM execution coverage |", row + "| F4 remaining ARM execution coverage |", 1), encoding="utf-8")


if __name__ == "__main__":
    main()
