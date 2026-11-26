"""Install the Rust characterization transport after native ground truth is sealed."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm32-memory-unit"


def convert(text):
    """Rename copied bridge code without changing historical files."""
    return text.replace("arm32-integer", "arm32-memory").replace("arm32_integer", "arm32_memory")


def main():
    """Add memory initialization, hooks and observations to the six-route ARM transport."""
    assert (HERE / "recording-seal.json").exists()
    source = convert((ROOT / "rust/arm32-integer-unit/src/port.rs").read_text(encoding="utf-8"))
    source = source.replace("BasicBlock, EffectSet, EffectValue, Instruction, NodeHandle,", "BasicBlock, EffectSet, EffectValue, Instruction, MemoryAccess, NodeHandle,")
    source = source.replace("arg.hook < 9", "arg.hook < 13")
    source = source.replace('register.get_name() == "r14"', 'register.get_name() == "r2"')
    source = source.replace('(trace.clone(), fired, faults.clone())', '(trace.clone(), fired.clone(), faults.clone())')
    start = source.index("fn execute(")
    source = source[:start].rstrip()[:-1] + '''
    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_read(CallbackId(9), move |owner, memory| {
        rows.borrow_mut().push(json!(["read-memory", memory.address().to_string(), memory.size()]));
        if hook == 9 && !done.replace(true) { return Err("memory-read-stop".into()); }
        if hook == 10 && !done.replace(true) {
            owner.write_memory(&MemoryAccess::new(memory.address(), 1)?, &0xabu32.into(), false)?;
            owner.set_memory_taint(&MemoryAccess::new(memory.address(), 1)?, true)?;
        }
        Ok(())
    });
    let (rows, done) = (trace.clone(), fired);
    ctx.on_memory_write(CallbackId(11), move |owner, memory, value| {
        rows.borrow_mut().push(json!(["write-memory", memory.address().to_string(), memory.size(), value.to_string()]));
        if hook == 11 && !done.replace(true) { return Err("memory-write-stop".into()); }
        if hook == 12 && !done.replace(true) {
            owner.write_register(&owner.register("r11")?, &0x1010u32.into(), false)?;
        }
        Ok(())
    });
}

''' + source[start:]
    source = source.replace('    ctx.set_thumb(programs()', '''    let bytes = (0..96).map(|i| ((i * 37 + request.seed * 17 + 128) & 255) as u8).collect::<Vec<_>>();
    ctx.write_memory_area(0x0ff0, &bytes, false)?;
    if !matches!(request.modes, 0 | 5) {
        for offset in (0..32).step_by(4) {
            ctx.symbolize_memory(&mut MemoryAccess::new(0x1000 + offset, 4)?, format!("memory-{offset}"))?;
        }
    }
    if matches!(request.modes, 2 | 4 | 7) {
        for offset in [0, 3, 7, 15, 24, 31] {
            ctx.set_memory_taint(&MemoryAccess::new(0x1000 + offset, 1)?, true)?;
        }
    }
    ctx.set_thumb(programs()''')
    source = source.replace('.read_memory_area(0x1000, 8, false)?', '.read_memory_area(0x0ff0, 96, false)?')
    source = source.replace('    Ok(\n        json!({"faults":', '''    let memory_taint = (0..96).map(|i| ctx.taint_engine().map(|t| t.is_memory_range_tainted(0x0ff0 + i, 1))).collect::<Result<Vec<_>, _>>()?;
    let mut memory_ast = Vec::new();
    for offset in (0..32).step_by(4) {
        memory_ast.push(node(&ctx.memory_ast(&mut MemoryAccess::new(0x1000 + offset, 4)?)?)?);
    }
    Ok(
        json!({"faults":''')
    source = source.replace('"memory":memory}', '"memory":memory,"memory_taint":memory_taint,"memory_ast":memory_ast}')
    source = source[:source.index("#[cfg(test)]")] + '''#[cfg(test)]
mod tests {
    #[test]
    fn memory_transport_observes_symbolic_memory_and_rejects_invalid_inputs() {
        assert_eq!(super::scenario("null".into()).unwrap(), super::INVALID);
        let result = super::scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(value["error"].is_null());
        assert_eq!(value["memory_taint"].as_array().unwrap().len(), 96);
        assert_eq!(value["registers"]["r2"][2][1][3], true);
    }
}
'''
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    (UNIT / "Cargo.toml").write_text(convert((ROOT / "rust/arm32-integer-unit/Cargo.toml").read_text(encoding="utf-8")), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    if '"rust/arm32-memory-unit"' not in source:
        path.write_text(source.replace("members = [", 'members = ["rust/arm32-memory-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/arm32_memory.py", "../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp", "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
