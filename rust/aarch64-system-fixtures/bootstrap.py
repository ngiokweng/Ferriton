"""Claim and preserve the system capability before changing shared execution."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Reuse the established before-image boundary without changing old artifacts."""
    source = (ROOT / "rust/aarch64-memory-fixtures/bootstrap.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-memory", "aarch64-system").replace("AArch64 memory", "AArch64 system and authenticated control")
    source = source.replace("F4g", "F4h").replace("codex-f4g", "codex-f4h")
    source = source.replace('"rust/arm-context-core/src/cpu.rs",', '"rust/arm-context-core/src/execution_controlflow.rs",')
    # Architecture priority already exists; this capability changes only its claim.
    source = source[:source.index('    path = ROOT / "rust/delivery-plan.md"')] + '\n\nif __name__ == "__main__":\n    main()\n'
    exec(compile(source, str(__file__), "exec"), {"__file__": str(__file__), "__name__": "__main__"})


if __name__ == "__main__":
    main()
