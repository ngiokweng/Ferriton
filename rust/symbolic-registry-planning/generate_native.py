"""Compose the SymbolicEngine observer with the existing native graph seam."""
import importlib.util
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
BASE_GENERATOR = HERE.parent / "path-manager-planning/generate_native.py"


def generated_source():
    spec = importlib.util.spec_from_file_location("_registry_base", BASE_GENERATOR)
    base = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(base)
    source = base.generated_source()
    additions = (HERE / "native/registry.inc").read_text(encoding="utf-8")
    replacements = {
        "#include <triton/pathManager.hpp>":
            "#include <triton/pathManager.hpp>\n#include <triton/symbolicEngine.hpp>",
        "  PyObject* execute(PyObject* op) {": additions + "  PyObject* execute(PyObject* op) {",
        '    if(action=="context") {':
            '    if(action=="engine" || action.rfind("engine_", 0)==0) return execute_registry(op, action);\n'
            '    if(action=="context") {',
    }
    for anchor, replacement in replacements.items():
        assert source.count(anchor) == 1, anchor
        source = source.replace(anchor, replacement)
    return source.replace("_path_manager_oracle", "_symbolic_registry_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
