"""Reuse capability transport and milestone mechanics under a new evidence boundary."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / "rust/aarch64-bitops-unit"


def main():
    """Install verification glue only after the native recordings have been sealed."""
    assert (ROOT / "rust/aarch64-bitops-fixtures/recording-seal.json").exists()
    source = (ROOT / "rust/aarch64-controlflow-unit/src/port.rs").read_text(encoding="utf-8")
    source = source.replace("AArch64 conditional-path", "AArch64 bit manipulation")
    source = source.replace("aarch64-controlflow-fixtures", "aarch64-bitops-fixtures")
    source = source.replace('hook == 3 && register.get_name() == "x30"',
                            'hook == 3 && register.get_name() == "x2"')
    source = source.replace('(Mode::AstOptimizations, request.modes == 6),',
        '(Mode::AstOptimizations, request.modes == 6),\n        (Mode::SymbolizeIndexRotation, request.modes == 7),')
    source = source.replace('    Ok(Value::Array(rows))',
        '    // Preserve every equivalent-key member without native allocator pointer order.\n'
        '    rows.sort_by_key(|r| (r[0].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0), r[1].as_u64().unwrap_or(0), r[2].to_string()));\n'
        '    Ok(Value::Array(rows))')
    source = source[:source.index('#[cfg(test)]')] + '''#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_program_preserves_symbolic_destination_and_invalid_input_boundary() {
        let result = scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let result: Value = serde_json::from_str(&result).unwrap();
        assert!(result["error"].is_null());
        assert!(result["registers"]["x2"][1].as_bool().unwrap());
        assert!(!result["registers"]["x2"][2].is_null());
        assert_eq!(scenario("null".into()).unwrap(), INVALID);
    }
}
'''
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    cargo = (ROOT / "rust/aarch64-controlflow-unit/Cargo.toml").read_text(encoding="utf-8")
    cargo = cargo.replace("aarch64-controlflow", "aarch64-bitops").replace("aarch64_controlflow.py", "aarch64_bitops.py")
    (UNIT / "Cargo.toml").write_text(cargo, encoding="utf-8")
    path = ROOT / "Cargo.toml"
    cargo = path.read_text(encoding="utf-8")
    if '"rust/aarch64-bitops-unit"' not in cargo:
        path.write_text(cargo.replace('members = [', 'members = ["rust/aarch64-bitops-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/aarch64_bitops.py",
        "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
        "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = (ROOT / "rust/arm32-execution-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("arm32-execution", "aarch64-bitops").replace("arm32_execution", "aarch64_bitops")
    source = source.replace("ARM32_EXECUTION", "AARCH64_BITOPS").replace("F3", "F4a").replace("f3_", "f4a_")
    source = source.replace("ARM32/Thumb program execution", "AArch64 bit manipulation programs")
    source = source.replace('"aarch64-controlflow", "aarch64-dataflow", "ir-nop", "arm32"',
        '"aarch64-controlflow", "aarch64-dataflow", "arm32-execution", "ir-nop"')
    source = source.replace('("aarch64-dataflow", "aarch64-controlflow")',
        '("aarch64-dataflow", "aarch64-controlflow", "arm32-execution")')
    source = source.replace('"rust/arm-context-core/src/execution_arm32.rs", "rust/arm-context-core/src/execution_arm32_dataflow.rs",',
        '"rust/arm-context-core/src/execution_bitops.rs",')
    (UNIT / "verify.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
