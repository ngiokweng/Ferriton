"""Reuse verification transport and milestone mechanics after sealing native cases."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / "rust/aarch64-arithmetic-unit"


def main():
    """Install capability-level glue without changing any generated bindings."""
    assert not (UNIT / "CHECKPOINT.md").exists(), "Do not reset a delivered capability."
    assert (ROOT / "rust/aarch64-arithmetic-fixtures/recording-seal.json").exists()
    source = (ROOT / "rust/aarch64-bitops-unit/src/port.rs").read_text(encoding="utf-8")
    source = source.replace("AArch64 bit manipulation", "AArch64 arithmetic")
    source = source.replace("aarch64-bitops-fixtures", "aarch64-arithmetic-fixtures")
    source = source.replace("logical_program_preserves_symbolic_destination", "arithmetic_program_preserves_symbolic_destination")
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    cargo = (ROOT / "rust/aarch64-bitops-unit/Cargo.toml").read_text(encoding="utf-8")
    cargo = cargo.replace("aarch64-bitops", "aarch64-arithmetic").replace("aarch64_bitops.py", "aarch64_arithmetic.py")
    (UNIT / "Cargo.toml").write_text(cargo, encoding="utf-8")
    path = ROOT / "Cargo.toml"
    cargo = path.read_text(encoding="utf-8")
    if '"rust/aarch64-arithmetic-unit"' not in cargo:
        path.write_text(cargo.replace('members = [', 'members = ["rust/aarch64-arithmetic-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/aarch64_arithmetic.py",
        "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
        "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = (ROOT / "rust/aarch64-bitops-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-bitops", "aarch64-arithmetic").replace("aarch64_bitops", "aarch64_arithmetic")
    source = source.replace("AARCH64_BITOPS", "AARCH64_ARITHMETIC").replace("F4a", "F4b").replace("f4a_", "f4b_")
    source = source.replace("AArch64 bit manipulation", "AArch64 arithmetic")
    source = source.replace('("aarch64-controlflow", "aarch64-dataflow", "arm32-execution", "ir-nop")',
        '("aarch64-bitops", "aarch64-controlflow", "aarch64-dataflow", "arm32-execution", "ir-nop")')
    source = source.replace('("aarch64-dataflow", "aarch64-controlflow", "arm32-execution")',
        '("aarch64-dataflow", "aarch64-controlflow", "arm32-execution", "aarch64-bitops")')
    source = source.replace("execution_bitops.rs", "execution_arithmetic.rs")
    (UNIT / "verify.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
