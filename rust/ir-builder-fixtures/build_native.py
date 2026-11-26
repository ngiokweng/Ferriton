"""Build a separate observer against the pinned IR-builder implementation."""

import importlib.util
from pathlib import Path


def main():
    """Reuse the existing compiler/runtime configuration without editing native source."""
    root = Path(__file__).resolve().parents[2]
    here = Path(__file__).resolve().parent
    text = (root / "rust/explicit-callback-fixtures/native/CMakeLists.txt").read_text()
    (here / "native/CMakeLists.txt").write_text(text.replace("explicit_callback", "ir_builder"))
    spec = importlib.util.spec_from_file_location("builder_build", root / "rust/context-taint-fixtures/build_native.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = here
    helper.main()


if __name__ == "__main__":
    main()
