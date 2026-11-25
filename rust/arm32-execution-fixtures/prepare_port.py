"""Adapt the existing verification transport without copying its execution engine."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Create F3 Rust JSON glue over the public, binding-free Context APIs."""
    source = (ROOT / "rust/aarch64-controlflow-unit/src/port.rs").read_text(encoding="utf-8")
    source = source.replace("AArch64 conditional-path", "ARM32/Thumb program").replace("aarch64-controlflow-fixtures", "arm32-execution-fixtures")
    for a, b in [("x30", "r14"), ("x20", "r12"), ("x11", "r11"), ("x0", "r0"), ("x1", "r1"), ("x2", "r2"), ("x3", "r3")]:
        source = source.replace('"' + a + '"', '"' + b + '"')
    source = source.replace("Architecture::Aarch64", "Architecture::Arm32")
    source = source.replace("struct Program {", "struct Program {\n    thumb: bool,")
    source = source.replace("let seed = SEEDS[request.seed % 8];", "let seed = SEEDS[request.seed % 8] & 0xffffffff;")
    source = source.replace("let trace = Rc::new(RefCell::new(Vec::new()));", "ctx.set_thumb(programs()?[request.program].thumb);\n    let trace = Rc::new(RefCell::new(Vec::new()));")
    source = source.replace('"predicate":predicate,', '"predicate":predicate,"thumb":ctx.is_thumb(),')
    source = source.replace("nested.set_opcode(&0x14000008u32.to_le_bytes())?;", "nested.set_opcode(if owner.is_thumb() { &[0x00, 0xbf] } else { &[0x00, 0xf0, 0x20, 0xe3] })?;")
    source = source.replace("    definition\n        .code", "    let mut offset = 0;\n    definition\n        .code")
    source = source.replace(".enumerate()\n        .map(|(index, hex)|", ".map(|hex|")
    source = source.replace("inst.set_address(definition.address + index as u64 * 4);", "inst.set_address(definition.address + offset);\n            offset += code.len() as u64;")
    source = source.replace("    Ok(Value::Array(rows))", """    // ADR-029 retains all tied members while excluding allocator pointer order.
    rows.sort_by_key(|r| (r[0].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0), r[1].as_u64().unwrap_or(0), r[2].to_string()));
    Ok(Value::Array(rows))""")
    source = source.replace('"program":0,', '"program":4,')
    (ROOT / "rust/arm32-execution-unit/src/port.rs").write_text(source, encoding="utf-8")
    cargo = (ROOT / "rust/aarch64-controlflow-unit/Cargo.toml").read_text(encoding="utf-8").replace("aarch64-controlflow", "arm32-execution").replace("aarch64_controlflow.py", "arm32_execution.py")
    (ROOT / "rust/arm32-execution-unit/Cargo.toml").write_text(cargo, encoding="utf-8")
    path = ROOT / "Cargo.toml"
    content = path.read_text(encoding="utf-8")
    content = content.replace('members = [', 'members = ["rust/arm32-execution-unit", ', 1)
    path.write_text(content, encoding="utf-8")
    path = ROOT / "rust/arm32-execution-unit/rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/arm32_execution.py", "../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp", "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
