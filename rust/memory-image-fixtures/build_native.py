"""Build a separate range observer using the retained compiler configuration."""

import importlib.util
from pathlib import Path


def main():
    """Compile against the unchanged pinned native library and Python runtime."""
    root = Path(__file__).resolve().parents[2]
    here = Path(__file__).resolve().parent
    source = (root / "rust/engine-lifecycle-fixtures/native/CMakeLists.txt").read_text()
    (here / "native/CMakeLists.txt").write_text(source.replace("engine_lifecycle", "memory_image"))
    spec = importlib.util.spec_from_file_location("range_build", root / "rust/context-taint-fixtures/build_native.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = here
    helper.main()


if __name__ == "__main__":
    main()
