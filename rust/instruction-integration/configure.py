"""Configure the generated facade without editing any generated bindings."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
UNIT = ROOT / "rust/instruction-unit"
paths = ("src/lib.rs", "build.rs", "python/ferriton_instruction/__init__.py")
(HERE / "generated-bindings.json").write_text(json.dumps({p: hashlib.sha256((UNIT / p).read_bytes()).hexdigest() for p in paths}, indent=2) + "\n")
manifest = (ROOT / "rust/path-constraint-unit/Cargo.toml").read_text()
(UNIT / "Cargo.toml").write_text(manifest.replace("ferriton-path-constraint", "ferriton-instruction").replace("path_constraint.py", "instruction.py"))
config = json.loads((UNIT / "rust-anything.json").read_text())
config["size_sources"] = json.loads((ROOT / "rust/ast-foundation-unit/rust-anything.json").read_text())["size_sources"] + [
    "../../../Triton/src/libtriton/engines/symbolic/pathConstraint.cpp",
    "../../../Triton/src/libtriton/arch/instruction.cpp",
    "../../../Triton/src/libtriton/arch/operandWrapper.cpp",
]
(UNIT / "rust-anything.json").write_text(json.dumps(config, indent=2) + "\n")
workspace = ROOT / "Cargo.toml"
text = workspace.read_text()
assert '"rust/instruction-unit"' not in text
workspace.write_text(text.replace('"rust/path-constraint-unit",', '"rust/path-constraint-unit", "rust/instruction-unit",'))
(HERE / "tool.json").write_text(json.dumps({"path": "../rust-anything/target/debug/rust-anything.exe", "sha256": hashlib.sha256((ROOT.parent / "rust-anything/target/debug/rust-anything.exe").read_bytes()).hexdigest()}, indent=2) + "\n")
