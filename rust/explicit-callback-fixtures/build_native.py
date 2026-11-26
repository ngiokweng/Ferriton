"""Build a separate observer against the unchanged pinned native library."""

import importlib.util
from pathlib import Path


def main():
    """Reuse the retained compiler, Python and Triton configuration."""
    root = Path(__file__).resolve().parents[2]
    here = Path(__file__).resolve().parent
    text = (root / "rust/memory-image-fixtures/native/CMakeLists.txt").read_text()
    (here / "native/CMakeLists.txt").write_text(text.replace("memory_image", "explicit_callback"))
    spec = importlib.util.spec_from_file_location("dispatch_build", root / "rust/context-taint-fixtures/build_native.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = here
    helper.main()


if __name__ == "__main__":
    main()
