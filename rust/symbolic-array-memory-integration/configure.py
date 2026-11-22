"""Configure the new facade without editing generated bindings or recordings."""
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
UNIT = REPO / "rust/symbolic-array-memory-unit"

def digest(path):
    return sha256(path.read_bytes()).hexdigest()

def main():
    assert not (HERE / "generated-bindings.json").exists(), "Configuration already captured"
    generated = ("src/lib.rs", "build.rs", "python/ferriton_symbolic_array_memory/__init__.py", "rust-anything.json")
    (HERE / "generated-bindings.json").write_text(json.dumps({name: digest(UNIT / name) for name in generated}, indent=2) + "\n")
    (HERE / "initial-recording.json").write_text(json.dumps({name: digest(UNIT / name) for name in ("cases.jsonl", "recorded-from.json")}, indent=2) + "\n")
    source = (REPO / "rust/symbolic-memory-unit/src/port.rs").read_text(encoding="utf-8")
    source = source.replace("//! Differential adapter for the binding-free symbolic memory APIs.",
                            "//! Differential adapter for fixed-address native array memory.")
    source = source.replace('"kind": node.node_type() as u32, "width": node.bitvector_size(),',
                            '"kind": node.node_type() as u32, "width": node.bitvector_size(),\n'
                            '        "array": node.is_array(), "logical": node.is_logical(),')
    source = source.replace('"AST_OPTIMIZATIONS" => Mode::AstOptimizations,',
                            '"AST_OPTIMIZATIONS" => Mode::AstOptimizations,\n'
                            '                    "MEMORY_ARRAY" => Mode::MemoryArray,\n'
                            '                    "SYMBOLIZE_LOAD" => Mode::SymbolizeLoad,\n'
                            '                    "SYMBOLIZE_STORE" => Mode::SymbolizeStore,')
    source = source.replace('            "write" | "write_byte" => {',
                            '            "representation" => {\n'
                            '                let value = match label(op, "name")?.as_str() {\n'
                            '                    "SMT" => 0, "PYTHON" => 1, "PCODE" => 2,\n'
                            '                    _ => return Err(invalid()),\n'
                            '                };\n'
                            '                self.context.borrow_mut().set_representation(value).map_err(native)?;\n'
                            '            }\n'
                            '            "write" | "write_byte" => {')
    (UNIT / "src/port.rs").write_text(source, encoding="utf-8", newline="\n")
    manifest = (REPO / "rust/symbolic-memory-unit/Cargo.toml").read_text(encoding="utf-8")
    manifest = manifest.replace("ferriton-symbolic-memory", "ferriton-symbolic-array-memory").replace("symbolic_memory.py", "symbolic_array_memory.py")
    (UNIT / "Cargo.toml").write_text(manifest, encoding="utf-8", newline="\n")
    workspace = (REPO / "Cargo.toml").read_text(encoding="utf-8")
    assert '"rust/symbolic-array-memory-unit"' not in workspace
    workspace = workspace.replace('"rust/symbolic-memory-unit",', '"rust/symbolic-memory-unit", "rust/symbolic-array-memory-unit",')
    (REPO / "Cargo.toml").write_text(workspace, encoding="utf-8", newline="\n")
    print("Configured facade; preserved generated bindings and initial recording")

if __name__ == "__main__":
    main()
