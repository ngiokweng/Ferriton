"""Install the Rust observation transport only after native ground truth is sealed."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm32-completion-unit"


def convert(source):
    """Rename retained mechanics in this capability's new files."""
    return source.replace("arm32-memory", "arm32-completion").replace("arm32_memory", "arm32_completion")


def main():
    """Mirror native register initialization and final observation hook boundaries."""
    assert (HERE / "recording-seal.json").exists()
    source = convert((ROOT / "rust/arm32-memory-unit/src/port.rs").read_text(encoding="utf-8"))
    source = source.replace('[&str; 11]', '[&str; 20]').replace('"pc", "n", "z", "c", "v",', '"pc", "n", "z", "c", "v", "sp", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r12",')
    source = source.replace('((request.seed >> 3) & 1) as u64,', '((request.seed >> 3) & 1) as u64, 0x1020, seed ^ 0x12345678, seed, 6, 7, 8, 9, 10, 12,')
    source = source.replace('    let mut registers = serde_json::Map::new();', '''    if request.hook != 0 {
        ctx.remove_callback(CallbackKind::MemoryRead, CallbackId(9))?;
    }
    let mut registers = serde_json::Map::new();''')
    source = source[:source.index('#[cfg(test)]')] + '''#[cfg(test)]
mod tests {
    #[test]
    fn completion_transport_observes_stack_and_rejects_invalid_inputs() {
        assert_eq!(super::scenario("null".into()).unwrap(), super::INVALID);
        let result = super::scenario(r#"{"program":0,"seed":2,"modes":2,"entry":1,"hook":0}"#.into()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(value["error"].is_null());
        assert_eq!(value["registers"]["sp"][0], "4128");
        assert_eq!(value["memory_taint"].as_array().unwrap().len(), 96);
    }
}
'''
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8")
    (UNIT / "Cargo.toml").write_text(convert((ROOT / "rust/arm32-memory-unit/Cargo.toml").read_text(encoding="utf-8")), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    if '"rust/arm32-completion-unit"' not in source:
        path.write_text(source.replace('members = [', 'members = ["rust/arm32-completion-unit", ', 1), encoding="utf-8")
    path = UNIT / "rust-anything.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/arm32_completion.py", "../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp", "../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp"]
    path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
