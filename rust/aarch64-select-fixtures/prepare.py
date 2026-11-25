"""Install the sealed F4c transport and a fresh milestone verifier."""

import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/aarch64-select-unit"


def main():
    """Reuse retained mechanics while leaving historical bindings and evidence intact."""
    assert not (UNIT / "CHECKPOINT.md").exists()
    assert (HERE / "recording-seal.json").exists()
    spec = importlib.util.spec_from_file_location("select_bootstrap", HERE / "bootstrap.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    convert = helper.convert
    source = convert((ROOT / "rust/aarch64-arithmetic-unit/src/port.rs").read_text(encoding="utf-8"))
    source = source.replace("arithmetic_program_preserves", "select_program_preserves")
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    (UNIT / "Cargo.toml").write_text(convert((ROOT / "rust/aarch64-arithmetic-unit/Cargo.toml").read_text(encoding="utf-8")), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    cargo = path.read_text(encoding="utf-8")
    if '"rust/aarch64-select-unit"' not in cargo:
        path.write_text(cargo.replace('members = [', 'members = ["rust/aarch64-select-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/aarch64_select.py",
        "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
        "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = convert((ROOT / "rust/aarch64-arithmetic-unit/verify.py").read_text(encoding="utf-8"))
    start = source.index("    # Entry inventory includes old Cargo caches.")
    end = source.index("    for name, wanted in baseline[\"files\"].items():", start)
    source = source[:start] + source[end:]
    source = source.replace('        if name == cache:\n            continue\n', '')
    source = source.replace('          "generated_cache_updates": cache_updates,\n', '')
    source = source.replace('("aarch64-bitops", "aarch64-controlflow",', '("aarch64-arithmetic", "aarch64-bitops", "aarch64-controlflow",')
    source = source.replace('"arm32-execution", "aarch64-bitops")', '"arm32-execution", "aarch64-bitops", "aarch64-arithmetic")')
    source = source.replace("execution_arithmetic.rs", "execution_select.rs")
    (UNIT / "verify.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
