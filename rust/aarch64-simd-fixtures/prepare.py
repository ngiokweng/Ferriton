"""Install the SIMD Rust observation transport after native recording is sealed."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / "rust/aarch64-simd-unit"


def main():
    """Reuse public routes with 128-bit state and matching native memory callback hooks."""
    assert (ROOT / "rust/aarch64-simd-fixtures/recording-seal.json").exists()
    source = (ROOT / "rust/aarch64-system-unit/src/port.rs").read_text(encoding="utf-8")
    source = source.replace("system and authenticated control", "native SIMD").replace("aarch64-system", "aarch64-simd")
    for old, new in (("tpidr_el0", "v0"), ("tpidrro_el0", "v1"), ("tpidr_el1", "v2"), ("nzcv", "v3")):
        source = source.replace('"' + old + '"', '"' + new + '"')
    source = source.replace('arg.hook < 11', 'arg.hook < 15')
    start = source.index('    for (name, value) in REGISTERS.into_iter().zip([')
    end = source.index('    if !matches!(request.modes, 0 | 5)', start)
    source = source[:start] + '''    for (index, name) in REGISTERS.into_iter().enumerate() {
        let value: BigUint = match index {
            0 | 1 => seed.into(), 2 => 0u32.into(), 3 => 3u32.into(),
            4 => 0x1000u32.into(), 5 => 0x5000u32.into(), 6 => 0x4000u32.into(),
            7..=10 => ((request.seed >> (index - 7)) & 1).into(),
            11 | 13 => BigUint::from(u128::MAX),
            12 => BigUint::from(u128::from(seed) | (u128::from(seed ^ u64::MAX) << 64)),
            _ => BigUint::from(0x0102030405060708090a0b0c0d0e0fffu128),
        };
        let reg = ctx.register(name)?;
        ctx.write_register(&reg, &value, false)?;
    }
    let memory: Vec<u8> = (0..128).map(|i| ((i * 17 + request.seed) & 255) as u8).collect();
    ctx.write_memory_area(0x1000, &memory, false)?;
    if !matches!(request.modes, 0 | 5) {
        for address in [0x1000, 0x1007, 0x101f, 0x102f] {
            ctx.symbolize_memory(&mut MemoryAccess::new(address, 1)?, format!("byte_{address:x}"))?;
        }
    }
    if matches!(request.modes, 2 | 4 | 7) {
        for address in [0x1000, 0x1005, 0x101f, 0x102f] {
            ctx.set_memory_taint(&MemoryAccess::new(address, 1)?, true)?;
        }
    }
''' + source[end:]
    source = source.replace('register.get_name() == "x2"', 'matches!(register.get_name().as_str(), "x2" | "v2")')
    source = source.replace('move |_, register, value|', 'move |owner, register, value|')
    source = source.replace('        if ((hook == 3', '''        if hook == 13 && matches!(register.get_name().as_str(), "q1" | "q2") && !done.replace(true) {
            return Err("simd-vector-write-stop".into());
        }
        if hook == 14 && register.get_name() == "q0" && !done.replace(true) {
            owner.write_register(&owner.register("x11")?, &0x2000u32.into(), false)?;
        }
        if ((hook == 3''')
    source = source.replace('for name in ["pc", "x1"]', 'for name in ["pc", "v1"]')
    position = source.index('    let (rows, done, results) = ')
    source = source[:position] + '''    let (rows, done) = (trace.clone(), fired.clone());
    ctx.on_memory_read(CallbackId(3), move |owner, memory| {
        rows.borrow_mut().push(json!(["read-memory", memory.address().to_string(), memory.size()]));
        if hook == 11 && !done.replace(true) {
            return Err("simd-memory-stop".into());
        }
        if hook == 12 && !done.replace(true) {
            owner.write_memory(&MemoryAccess::new(memory.address(), 1)?, &0xabu32.into(), false)?;
            owner.set_memory_taint(&MemoryAccess::new(memory.address(), 1)?, true)?;
        }
        Ok(())
    });
''' + source[position:]
    source = source.replace('.read_memory_area(0x1000, 8, false)', '.read_memory_area(0x1000, 128, false)')
    source = source[:source.index('#[cfg(test)]')] + '''#[cfg(test)]
mod tests {
    #[test]
    fn simd_transport_checks_invalid_requests_and_vector_state() {
        assert_eq!(super::scenario("null".into()).unwrap(), super::INVALID);
        let result = super::scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(result["error"].is_null());
        assert!(result["registers"].get("v2").is_some());
    }
}
'''
    source = source.replace('Instruction, NodeHandle', 'Instruction, MemoryAccess, NodeHandle')
    source = source.replace('use ferriton_modes_core::Mode;', 'use ferriton_modes_core::Mode;\nuse num_bigint::BigUint;')
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    source = (ROOT / "rust/aarch64-system-unit/Cargo.toml").read_text(encoding="utf-8")
    (UNIT / "Cargo.toml").write_text(source.replace("aarch64-system", "aarch64-simd").replace("aarch64_system", "aarch64_simd"), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    if '"rust/aarch64-simd-unit"' not in source:
        path.write_text(source.replace('members = [', 'members = ["rust/aarch64-simd-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/aarch64_simd.py", "../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
