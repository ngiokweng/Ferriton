"""Preserve the F4a entry boundary and reuse the native characterization seam."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-bitops-integration"


def main():
    """Save historical bytes before claiming the AArch64 bit manipulation capability."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
                "rust/arm-context-core/tests/aarch64_dataflow.rs", "rust/MAP.md",
                "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/delivery-plan.md",
                "rust/semantics-plan.md", "rust/GLOSSARY.md"]
    baseline = AUDIT / "baseline.json"
    if not baseline.exists():
        names = subprocess.check_output(
            ["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT
        ).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/aarch64-bitops-", "rust/research/aarch64-bitops-"))
                 and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        for name in approved:
            destination = AUDIT / "before" / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        baseline.write_text(json.dumps(dict(approved=approved, files=files), indent=2) + "\n", encoding="utf-8")
    target = ROOT / "rust/reference/aarch64_bitops.py"
    if not target.exists():
        source = (ROOT / "rust/reference/aarch64_controlflow.py").read_text(encoding="utf-8")
        source = source.replace("AArch64 conditional paths", "AArch64 bit manipulation programs")
        source = source.replace("aarch64-controlflow-fixtures", "aarch64-bitops-fixtures")
        source = source.replace('hook == 3 and register.getName() == "x30"',
                                'hook == 3 and register.getName() == "x2"')
        source = source.replace('("AST_OPTIMIZATIONS", mode == 6)',
                                '("AST_OPTIMIZATIONS", mode == 6), ("SYMBOLIZE_INDEX_ROTATION", mode == 7)')
        # Use the accepted equivalent-key observation rule before recording new native cases.
        source = source.replace('    return _data_instruction(inst) |',
            '    value = _data_instruction(inst)\n'
            '    for name in ("reads", "writes", "loads", "stores", "immediates"):\n'
            '        value[name].sort(key=lambda row: (int(row[0]), row[1], json.dumps(row[2], separators=(",", ":"))))\n'
            '    return value |')
        target.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
