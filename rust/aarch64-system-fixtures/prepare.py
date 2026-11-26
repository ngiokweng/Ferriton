"""Install the Rust observation transport and milestone verifier after recording."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/aarch64-system-unit"


def main():
    """Reuse established verification routes without changing earlier evidence."""
    assert (HERE / "recording-seal.json").exists()
    assert not (UNIT / "CHECKPOINT.md").exists()
    source = (ROOT / "rust/aarch64-bitops-unit/src/port.rs").read_text(encoding="utf-8")
    source = source.replace("bit manipulation", "system and authenticated control").replace("aarch64-bitops-fixtures", "aarch64-system-fixtures")
    source = source.replace('const REGISTERS: [&str; 11]', 'const REGISTERS: [&str; 15]')
    source = source.replace('"x30", "pc", "n", "z", "c", "v",', '"x30", "pc", "n", "z", "c", "v", "tpidr_el0", "tpidrro_el0", "tpidr_el1", "nzcv",')
    source = source.replace('((request.seed >> 3) & 1) as u64,', '((request.seed >> 3) & 1) as u64, seed, seed, seed, seed,')
    source = source.replace('["x1", "x30", "n", "z", "c", "v"]', '["x1", "x30", "n", "z", "c", "v", "pc", "tpidr_el0", "tpidrro_el0", "tpidr_el1", "nzcv"]')
    source = source.replace('arg.hook < 9', 'arg.hook < 11')
    source = source.replace('        if hook == 7 && !done.replace(true) {', '''        if hook == 9 && !done.replace(true) {
            let mut nested = Instruction::default();
            nested.set_opcode(&0xd4200000u32.to_le_bytes())?;
            nested.set_address(0x8000);
            let nested = Rc::new(RefCell::new(nested));
            let fault = owner.processing(&nested)?;
            results.borrow_mut().push(fault as u32);
            rows.borrow_mut().push(json!(["nested", instruction(&nested.borrow())?]));
        }
        if hook == 10 && !done.replace(true) {
            for name in ["pc", "x1"] {
                let reg = owner.register(name)?;
                owner.set_register_taint(&reg, false)?;
            }
        }
        if hook == 7 && !done.replace(true) {''')
    source = source[:source.index('#[cfg(test)]')] + '''#[cfg(test)]
mod tests {
    #[test]
    fn system_transport_observes_address_and_independent_nzcv() {
        assert_eq!(super::scenario("null".into()).unwrap(), super::INVALID);
        let result = super::scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(result["error"].is_null());
        assert!(result["registers"]["x2"][1].as_bool().unwrap());
        assert!(result["registers"].get("nzcv").is_some());
    }
}
'''
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    source = (ROOT / "rust/aarch64-bitops-unit/Cargo.toml").read_text(encoding="utf-8")
    source = source.replace("aarch64-bitops", "aarch64-system").replace("aarch64_bitops.py", "aarch64_system.py")
    (UNIT / "Cargo.toml").write_text(source, encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    if '"rust/aarch64-system-unit"' not in source:
        path.write_text(source.replace('members = [', 'members = ["rust/aarch64-system-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/aarch64_system.py", "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = (ROOT / "rust/aarch64-memory-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-memory", "aarch64-system").replace("aarch64_memory", "aarch64_system").replace("AARCH64_MEMORY", "AARCH64_SYSTEM")
    source = source.replace("F4g", "F4h").replace("f4g_", "f4h_").replace("target/f4g-gates", "target/f4h-gates")
    source = source.replace('("arm-field", "arm32-integer",', '("aarch64-memory", "arm-field", "arm32-integer",')
    source = source.replace('if name in ("aarch64-dataflow",', 'if name in ("aarch64-memory", "aarch64-dataflow",')
    start = source.index('    sources = [', source.index('def report():'))
    end = source.index('    write(AUDIT / "validation.json"', start)
    sources = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/execution.rs",
               "rust/arm-context-core/src/execution_controlflow.rs", "rust/arm-context-core/src/execution_system.rs",
               "rust/arm-context-core/tests/aarch64_system.rs", "rust/reference/aarch64_system.py",
               "rust/aarch64-system-unit/src/port.rs", "rust/aarch64-system-unit/src/lib.rs",
               "rust/aarch64-system-unit/Cargo.toml", "rust/aarch64-system-unit/verify.py", "rust/aarch64-system-unit/rust-anything.json",
               "rust/research/aarch64-system-contracts.md"]
    sources += ["rust/aarch64-system-fixtures/" + name for name in ("bootstrap.py", "generate.py", "prepare_reference.py", "setup.py", "prepare.py", "programs.json", "inputs.jsonl", "recording-seal.json", "coverage.py", "native_contracts.py", "finalize.py")]
    source = source[:start] + '    sources = ' + repr(sources) + '\n' + source[end:]
    source = source.replace("AArch64 memory programs", "AArch64 system and authenticated control programs")
    (UNIT / "verify.py").write_text(source, encoding="utf-8")
    source = (ROOT / "rust/aarch64-memory-fixtures/devcheck.py").read_text(encoding="utf-8")
    (HERE / "devcheck.py").write_text(source.replace("aarch64-memory", "aarch64-system").replace("f4g_", "f4h_"), encoding="utf-8")


if __name__ == "__main__":
    main()
