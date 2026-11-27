"""Build the prepared-form observer against the unchanged pinned native DLL."""

import importlib.util
from pathlib import Path
import sys


def main():
    """Reuse the existing compiler/runtime configuration for this module's new observer."""
    if sys.version_info[:2] != (3, 14):
        raise RuntimeError("Use the retained native Python 3.14 runtime to build this observer")
    root = Path(__file__).resolve().parents[2]
    here = Path(__file__).resolve().parent
    source = (root / "rust/ir-builder-fixtures/native/CMakeLists.txt").read_text(encoding="utf-8")
    (here / "native/CMakeLists.txt").write_text(source.replace("ir_builder", "arm_instruction_forms"), encoding="utf-8")
    spec = importlib.util.spec_from_file_location("forms_native_build", root / "rust/context-taint-fixtures/build_native.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = here
    helper.main()


if __name__ == "__main__":
    main()
