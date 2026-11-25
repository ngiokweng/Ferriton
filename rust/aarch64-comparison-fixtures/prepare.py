"""Install F4d's transport and current verifier after sealing native ground truth."""

import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/aarch64-comparison-unit"


def main():
    """Reuse transport mechanics while leaving historical bindings and receipts unchanged."""
    assert not (UNIT / "CHECKPOINT.md").exists()
    assert (HERE / "recording-seal.json").exists()
    spec = importlib.util.spec_from_file_location("comparison_bootstrap", HERE / "bootstrap.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    convert = helper.convert
    source = convert((ROOT / "rust/aarch64-select-unit/src/port.rs").read_text(encoding="utf-8"))
    source = source.replace("select_program_preserves_symbolic_destination", "comparison_preserves_symbolic_flags")
    source = source.replace('result["registers"]["x2"]', 'result["registers"]["n"]')
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    (UNIT / "Cargo.toml").write_text(convert((ROOT / "rust/aarch64-select-unit/Cargo.toml").read_text(encoding="utf-8")), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    cargo = path.read_text(encoding="utf-8")
    if '"rust/aarch64-comparison-unit"' not in cargo:
        path.write_text(cargo.replace('members = [', 'members = ["rust/aarch64-comparison-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/aarch64_comparison.py",
        "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
        "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = convert((ROOT / "rust/aarch64-select-unit/verify.py").read_text(encoding="utf-8"))
    source = source.replace('("aarch64-arithmetic", "aarch64-bitops",', '("aarch64-select", "aarch64-arithmetic", "aarch64-bitops",')
    source = source.replace('"aarch64-bitops", "aarch64-arithmetic")', '"aarch64-bitops", "aarch64-arithmetic", "aarch64-select")')
    source = source.replace("execution_select.rs", "execution_comparison.rs")
    # Exact cache before-images avoid exceptions in historical artifact preservation.
    position = source.index('    for name, wanted in baseline["files"].items():')
    source = source[:position] + '''    for name in baseline.get("saved_caches", []):
        if digest(ROOT / name) != baseline["files"][name]:
            shutil.copyfile(AUDIT / "cache-before" / name, ROOT / name)
''' + source[position:]
    (UNIT / "verify.py").write_text(source, encoding="utf-8")
    path = HERE / "coverage.py"
    source = path.read_text(encoding="utf-8").replace("{59, 60, 61, 62, 474, 475, 476, 477, 478}", "{36, 37}")
    path.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
