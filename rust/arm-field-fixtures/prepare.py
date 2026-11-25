"""Install the capability transport and milestone verifier after sealing native recordings."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm-field-unit"


def main():
    """Reuse existing tested transports without modifying their historical evidence."""
    assert not (UNIT / "CHECKPOINT.md").exists(), "Preserve the delivered transport and verifier."
    assert (HERE / "recording-seal.json").exists()
    modules = []
    for arch, old in (("arm32", "arm32-integer"), ("aarch64", "aarch64-bitops")):
        source = (ROOT / "rust" / (old + "-unit/src/port.rs")).read_text(encoding="utf-8")
        source = source[source.index("use ferriton_arm_context_core"):source.index("#[cfg(test)]")]
        source = source.replace(old + "-fixtures/programs.json", "arm-field-fixtures/" + arch + "-programs.json")
        modules.append("mod " + arch + " {\n" + source + "}\n")
    wrapper = '''//! Characterization transport for native field programs on both ARM architectures.
#![forbid(unsafe_code)]

/// Observe a tagged JSON request through the public Rust API, returning native-shaped JSON.
/// Invalid request shapes return a sentinel; internal observation failures return an error.
pub fn scenario(request: String) -> Result<String, String> {
    let invalid = || Ok("\\\"invalid request\\\"".to_string());
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&request) else { return invalid() };
    let Some(object) = value.as_object_mut() else { return invalid() };
    let arch = match object.remove("arch").and_then(|v| v.as_u64()) {
        Some(arch @ (0 | 1)) => arch,
        _ => return invalid(),
    };
    let request = serde_json::to_string(&value).map_err(|e| e.to_string())?;
    if arch == 0 { arm32::scenario(request) } else { aarch64::scenario(request) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn tagged_transport_rejects_invalid_architectures() {
        for request in ["null", "{}", "{\\\"arch\\\":true}", "{\\\"arch\\\":2}"] {
            assert_eq!(super::scenario(request.into()).unwrap(), "\\\"invalid request\\\"");
        }
    }
}
'''
    (UNIT / "src/port.rs").write_text(wrapper + "\n".join(modules), encoding="utf-8")
    cargo = (ROOT / "rust/arm32-integer-unit/Cargo.toml").read_text(encoding="utf-8")
    (UNIT / "Cargo.toml").write_text(cargo.replace("arm32-integer", "arm-fields").replace("arm32_integer", "arm_fields"), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    if '"rust/arm-field-unit"' not in source:
        path.write_text(source.replace("members = [", 'members = ["rust/arm-field-unit", ', 1), encoding="utf-8")
    manifest = json.loads((UNIT / "rust-anything.json").read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/arm_fields.py", "../reference/arm_field_arm32.py", "../reference/arm_field_aarch64.py",
        "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
        "../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp"]
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = (ROOT / "rust/arm32-integer-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("arm32-integer", "arm-field").replace("arm32_integer", "arm_fields").replace("ARM32_INTEGER", "ARM_FIELDS").replace("F4e", "F4f").replace("f4e_", "f4f_")
    source = source.replace("ferriton-arm-field", "ferriton-arm-fields")
    source = source.replace('("aarch64-comparison", "aarch64-select",', '("arm32-integer", "aarch64-comparison", "aarch64-select",')
    source = source.replace('"aarch64-select", "aarch64-comparison")', '"aarch64-select", "aarch64-comparison", "arm32-integer")')
    source = source.replace('"rust/arm-context-core/src/execution_arm32_logical.rs",', '"rust/arm-context-core/src/execution_fields.rs",\n               "rust/arm-context-core/src/execution_arm32_fields.rs",')
    source = source.replace('"rust/arm-context-core/src/execution_arm32_multiply.rs",', '')
    source = source.replace('"rust/arm-context-core/tests/arm_fields.rs",', '"rust/arm-context-core/tests/arm32_fields.rs", "rust/arm-context-core/tests/aarch64_fields.rs",')
    source = source.replace('"rust/research/arm-field-logical-contracts.md", "rust/research/arm-field-arithmetic-contracts.md"', '"rust/research/arm-field-arm32-contracts.md", "rust/research/arm-field-aarch64-contracts.md"')
    source = source.replace("ARM32/Thumb integer programs", "ARM field parsing and packing programs")
    source = source.replace('"rust/arm-field-fixtures/programs.json",', '"rust/arm-field-fixtures/arm32-programs.json", "rust/arm-field-fixtures/aarch64-programs.json",\n               "rust/reference/arm_field_arm32.py", "rust/reference/arm_field_aarch64.py",')
    (UNIT / "verify.py").write_text(source, encoding="utf-8")
    source = (ROOT / "rust/arm32-integer-fixtures/devcheck.py").read_text(encoding="utf-8")
    (HERE / "devcheck.py").write_text(source.replace("arm32-integer", "arm-field").replace("f4e_", "f4f_"), encoding="utf-8")


if __name__ == "__main__":
    main()
