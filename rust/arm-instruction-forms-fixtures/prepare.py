"""Install the Rust module transport only after the native recording is sealed."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm-instruction-forms-unit"


def main():
    """Reuse established effect observers and wire the one module verification crate."""
    assert (HERE / "recording-seal.json").is_file()
    old = (ROOT / "rust/aarch64-arithmetic-unit/src/port.rs").read_text(encoding="utf-8")
    observers = old[old.index("fn node("):old.index("fn instructions(")]
    source = (HERE / "transport.rs").read_text(encoding="utf-8").replace("// OBSERVERS", observers)
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    cargo = (ROOT / "rust/aarch64-arithmetic-unit/Cargo.toml").read_text(encoding="utf-8").replace("aarch64-arithmetic", "arm-instruction-forms").replace("aarch64_arithmetic.py", "arm_instruction_forms.py")
    (UNIT / "Cargo.toml").write_text(cargo, encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    if '"rust/arm-instruction-forms-unit"' not in source:
        path.write_text(source.replace("members = [", 'members = ["rust/arm-instruction-forms-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/arm_instruction_forms.py", "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp", "../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
