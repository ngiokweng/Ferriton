"""Install the new transport/verifier after native recording has been sealed."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm32-integer-unit"


def convert(source):
    """Give reused mechanics new capability names without touching retained files."""
    return source.replace("arm32-execution", "arm32-integer").replace("arm32_execution", "arm32_integer").replace("ARM32_EXECUTION", "ARM32_INTEGER")


def main():
    """Prepare bridge transport, current milestone checks and exact source bounds."""
    assert not (UNIT / "CHECKPOINT.md").exists()
    assert (HERE / "recording-seal.json").exists()
    port = convert((ROOT / "rust/arm32-execution-unit/src/port.rs").read_text(encoding="utf-8"))
    port = port.replace("        seed,\n        0,\n        3,", "        seed,\n        seed ^ 0x80000000,\n        [0, 1, 31, 32, 33, 255, 0xffffffff, 3][request.seed % 8],")
    port = port[:port.index("#[cfg(test)]")] + '''#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_program_retains_symbolic_result() {
        let result = scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let value: Value = serde_json::from_str(&result).unwrap();
        assert!(value["error"].is_null());
        assert_eq!(value["registers"]["r2"][0], "31");
        assert_eq!(value["registers"]["r2"][2][1][3], true);
    }
}
'''
    (UNIT / "src/port.rs").write_text(port, encoding="utf-8")
    (UNIT / "Cargo.toml").write_text(convert((ROOT / "rust/arm32-execution-unit/Cargo.toml").read_text(encoding="utf-8")), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    if '"rust/arm32-integer-unit"' not in source:
        path.write_text(source.replace("members = [", 'members = ["rust/arm32-integer-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/arm32_integer.py",
        "../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp",
        "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = (ROOT / "rust/aarch64-comparison-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-comparison", "arm32-integer").replace("aarch64_comparison", "arm32_integer").replace("AARCH64_COMPARISON", "ARM32_INTEGER").replace("F4d", "F4e").replace("f4d_", "f4e_")
    source = source.replace('("aarch64-select", "aarch64-arithmetic",', '("aarch64-comparison", "aarch64-select", "aarch64-arithmetic",')
    source = source.replace('"aarch64-arithmetic", "aarch64-select")', '"aarch64-arithmetic", "aarch64-select", "aarch64-comparison")')
    source = source.replace("execution_comparison.rs", "execution_arm32_logical.rs")
    source = source.replace('"rust/arm-context-core/src/execution_arm32_logical.rs",', '"rust/arm-context-core/src/execution_arm32_logical.rs",\n               "rust/arm-context-core/src/execution_arm32_multiply.rs",\n               "rust/arm-context-core/src/execution_arm32.rs",\n               "rust/arm-context-core/src/execution_arm32_dataflow.rs",')
    source = source.replace('"rust/research/arm32-integer-contracts.md"', '"rust/research/arm32-integer-logical-contracts.md", "rust/research/arm32-integer-arithmetic-contracts.md"')
    source = source.replace("AArch64 conditional comparison programs", "ARM32/Thumb integer programs")
    source = source.replace('    diff = json.loads(run("rust-anything", "diff", UNIT, "--json", log="diff"))',
        '    run("rust-anything", "build", UNIT, log="build")\n    diff = json.loads(run("rust-anything", "diff", UNIT, "--json", log="diff"))', 1)
    source = source.replace('    previous.preserve = preserve', '''    def phase_boundary():
        """Reuse the full phase-entry audit; report() rechecks every entry byte afterwards."""
        receipt = read(AUDIT / "preservation.json")
        assert receipt["passed"]
        return receipt
    previous.preserve = phase_boundary''', 1)
    (UNIT / "verify.py").write_text(source, encoding="utf-8")
    path = HERE / "coverage.py"
    source = path.read_text(encoding="utf-8").replace("{36, 37}", "{1, 8, 11, 21, 34, 80, 81, 91, 92, 93, 117, 118, 122, 124, 148, 173, 225, 227, 233, 241, 242, 408, 415, 416, 417}")
    path.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
