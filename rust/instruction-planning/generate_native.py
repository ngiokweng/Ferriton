"""Extend the frozen AST/path transport with actual native instruction calls."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "path-constraint-planning/generate_native.py"


def generated_source():
    baseline = json.loads((HERE / "baseline.json").read_text())["sha256"]
    assert hashlib.sha256(SOURCE.read_bytes()).hexdigest() == baseline["rust/path-constraint-planning/generate_native.py"]
    spec = importlib.util.spec_from_file_location("_instruction_retained_generator", SOURCE)
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    source = retained.generated_source()
    additions = (HERE / "native/instruction.inc").read_text(encoding="utf-8")
    observers, actions = additions.split("// INSTRUCTION_ACTIONS\n")
    replacements = {
        "#include <triton/pathConstraint.hpp>": "#include <triton/pathConstraint.hpp>\n#include <triton/instruction.hpp>",
        "  std::map<std::string,PathConstraint> paths;": "  std::map<std::string,PathConstraint> paths;\n  std::map<std::string,std::shared_ptr<arch::Instruction>> instructions;\n  std::map<std::string,std::shared_ptr<arch::OperandWrapper>> operands;",
        "  PyObject* execute(PyObject* op) {": observers + "  PyObject* execute(PyObject* op) {",
        '    else if(action=="path_constraint")': actions + '    else if(action=="path_constraint")',
    }
    for anchor, replacement in replacements.items():
        assert source.count(anchor) == 1, anchor
        source = source.replace(anchor, replacement)
    return source.replace("_path_constraint_oracle", "_instruction_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
