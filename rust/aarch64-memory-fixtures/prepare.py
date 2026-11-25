"""Install capability verification glue after the native observations have been sealed."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/aarch64-memory-unit"


def main():
    """Reuse established transports and milestone mechanics under a new evidence boundary."""
    assert (HERE / "recording-seal.json").exists()
    assert not (UNIT / "CHECKPOINT.md").exists()
    source = (ROOT / "rust/aarch64-bitops-unit/src/port.rs").read_text(encoding="utf-8")
    source = source.replace("bit manipulation", "memory").replace("aarch64-bitops-fixtures", "aarch64-memory-fixtures")
    source = source.replace("BasicBlock, EffectSet,", "BasicBlock, MemoryAccess, EffectSet,")
    source = source.replace("hook < 9", "hook < 12")
    source = source.replace('const REGISTERS: [&str; 11]', 'const REGISTERS: [&str; 15]')
    source = source.replace('"x30", "pc", "n", "z", "c", "v",', '"x30", "pc", "n", "z", "c", "v", "q0", "q1", "q2", "sp",')
    source = source.replace('((request.seed >> 3) & 1) as u64,', '((request.seed >> 3) & 1) as u64, seed, seed, 0, 0x1040,')
    source = source.replace('["x1", "x30", "n", "z", "c", "v"]', '["x1", "x30", "n", "z", "c", "v", "q1"]')
    needle = '    let trace = Rc::new(RefCell::new(Vec::new()));'
    setup = '''    let bytes = (0..96).map(|index| ((index * 37 + request.seed * 17 + 128) & 255) as u8).collect::<Vec<_>>();
    ctx.write_memory_area(0x0ff0, &bytes, false)?;
    if !matches!(request.modes, 0 | 5) {
        for offset in (0..32).step_by(8) {
            let mut memory = MemoryAccess::new(0x1000 + offset, 8)?;
            ctx.symbolize_memory(&mut memory, format!("memory-{offset}"))?;
        }
    }
    if matches!(request.modes, 2 | 4 | 7) {
        for offset in [0, 7, 15, 24, 31] {
            ctx.set_memory_taint(&MemoryAccess::new(0x1000 + offset, 1)?, true)?;
        }
    }
'''
    source = source.replace(needle, setup + needle)
    needle = '    let (rows, done, results) = (trace.clone(), fired, faults.clone());'
    callbacks = '''    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_read(CallbackId(3), move |owner, memory| {
        rows.borrow_mut().push(json!(["read-memory", memory.address().to_string(), memory.size()]));
        if hook == 9 && !done.replace(true) { return Err("memory-read-stop".into()); }
        if hook == 11 && !done.replace(true) {
            owner.set_memory_taint(&MemoryAccess::new(memory.address(), 1)?, true)?;
            let base = owner.register("x11")?;
            owner.write_register(&base, &0x1020u32.into(), false)?;
        }
        Ok(())
    });
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_write(CallbackId(4), move |_, memory, value| {
        rows.borrow_mut().push(json!(["write-memory", memory.address().to_string(), memory.size(), value.to_string()]));
        if hook == 10 && !done.replace(true) { return Err("memory-write-stop".into()); }
        Ok(())
    });
'''
    source = source.replace(needle, callbacks + needle)
    source = source.replace('.read_memory_area(0x1000, 8, false)?', '.read_memory_area(0x0ff0, 96, false)?')
    needle = '    Ok(\n        json!({"faults":'
    observations = '''    let memory_taint = (0..96).map(|i| ctx.taint_engine().map(|t| t.is_memory_range_tainted(0x0ff0 + i, 1))).collect::<Result<Vec<_>, _>>()?;
    let symbolic_memory = ctx.symbolic_registry()?.symbolic_memory().into_iter().map(|(a,e)| {
        Ok::<_, String>(json!([a.to_string(), e.id(), node(&e.root()?)?, e.is_tainted()]))
    }).collect::<Result<Vec<_>,_>>()?;
'''
    source = source.replace(needle, observations + needle)
    source = source.replace('"memory":memory}', '"memory":memory,"memory_taint":memory_taint,"symbolic_memory":symbolic_memory}')
    source = source[:source.index('#[cfg(test)]')] + '''#[cfg(test)]
mod tests {
    #[test]
    fn memory_transport_rejects_invalid_inputs_and_exposes_public_state() {
        assert_eq!(super::scenario("null".into()).unwrap(), super::INVALID);
        let result = super::scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(result["error"].is_null());
        assert!(result["registers"]["x2"][1].as_bool().unwrap());
        assert_eq!(result["memory_taint"].as_array().unwrap().len(), 96);
    }
}
'''
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    cargo = (ROOT / "rust/aarch64-bitops-unit/Cargo.toml").read_text(encoding="utf-8")
    cargo = cargo.replace("aarch64-bitops", "aarch64-memory").replace("aarch64_bitops.py", "aarch64_memory.py")
    (UNIT / "Cargo.toml").write_text(cargo, encoding="utf-8")
    path = ROOT / "Cargo.toml"
    cargo = path.read_text(encoding="utf-8")
    if '"rust/aarch64-memory-unit"' not in cargo:
        path.write_text(cargo.replace('members = [', 'members = ["rust/aarch64-memory-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/aarch64_memory.py", "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    source = (ROOT / "rust/arm-field-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("arm-field", "aarch64-memory").replace("arm_fields", "aarch64_memory").replace("ARM_FIELDS", "AARCH64_MEMORY").replace("F4f", "F4g").replace("f4f_", "f4g_")
    source = source.replace("ferriton-aarch64-memorys", "ferriton-aarch64-memory").replace("target/f4f-gates", "target/f4g-gates")
    source = source.replace('("arm32-integer", "aarch64-comparison",', '("arm-field", "arm32-integer", "aarch64-comparison",')
    source = source.replace('assert len(added) == 1 and added[0]["name"] == "ferriton-aarch64-memorys"', 'assert len(added) == 1 and added[0]["name"] == "ferriton-aarch64-memory"')
    source = source.replace('        previous.preserve = phase_boundary', '        previous.preserve = phase_boundary')
    source = source.replace('    return previous.legacy()', '''    helper = previous.legacy()
    original = helper.native_replay
    def native_replay(name):
        """Resolve the retained field capability's plural module without changing its files."""
        if name != "arm_field":
            return original(name)
        sys.path.insert(0, str(ROOT / "rust/reference"))
        facade = load("f4g_retained_arm_fields", ROOT / "rust/reference/arm_fields.py")
        cases = rows(ROOT / "rust/arm-field-unit/cases.jsonl")
        assert all(facade.scenario(*case["args"]) == case["ok"] for case in cases)
        return {"native": len(cases), "binary_pin_rebindings": 0}
    helper.native_replay = native_replay
    return helper''')
    # The retained seam has two compile-time architecture fixture files.
    needle = '        previous_target = os.environ.get("CARGO_TARGET_DIR")'
    special = '''        if name == "arm-field":
            fixture = AUDIT / "gated/arm-field-fixtures"
            fixture.mkdir(exist_ok=True)
            for arch in ("arm32", "aarch64"):
                shutil.copyfile(ROOT / ("rust/arm-field-fixtures/" + arch + "-programs.json"), fixture / (arch + "-programs.json"))
'''
    source = source.replace(needle, special + needle)
    # Current capability sources replace only the report's implementation list.
    start, end = source.index('    sources = [', source.index('def report():')), source.index('    write(AUDIT / "validation.json"', source.index('def report():'))
    sources = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/cpu.rs", "rust/arm-context-core/src/execution.rs",
               "rust/arm-context-core/src/execution_memory.rs", "rust/arm-context-core/src/execution_memory_load.rs", "rust/arm-context-core/src/execution_memory_store.rs",
               "rust/arm-context-core/tests/aarch64_memory.rs", "rust/arm-context-core/tests/aarch64_memory_exclusive.rs", "rust/reference/aarch64_memory.py", "rust/aarch64-memory-unit/src/port.rs",
               "rust/aarch64-memory-unit/src/lib.rs", "rust/aarch64-memory-unit/Cargo.toml", "rust/aarch64-memory-unit/verify.py",
               "rust/aarch64-memory-unit/rust-anything.json"]
    sources += ["rust/aarch64-memory-fixtures/" + name for name in ("bootstrap.py", "generate.py", "prepare_reference.py", "setup.py", "prepare.py", "programs.json", "inputs.jsonl", "recording-seal.json", "coverage.py", "native_contracts.py", "finalize.py")]
    sources += ["rust/research/aarch64-memory-load-contracts.md", "rust/research/aarch64-memory-store-contracts.md"]
    source = source[:start] + '    sources = ' + repr(sources) + '\n' + source[end:]
    source = source.replace("ARM field parsing and packing programs", "AArch64 memory programs")
    (UNIT / "verify.py").write_text(source, encoding="utf-8")
    source = (ROOT / "rust/arm-field-fixtures/devcheck.py").read_text(encoding="utf-8")
    (HERE / "devcheck.py").write_text(source.replace("arm-field", "aarch64-memory").replace("f4f_", "f4g_"), encoding="utf-8")


if __name__ == "__main__":
    main()
