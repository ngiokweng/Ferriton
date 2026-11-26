"""Build the architecture observer with the retained native toolchain."""

import importlib.util
from pathlib import Path


def main():
    """Compile a separate observer against the unchanged pinned Triton library."""
    root = Path(__file__).resolve().parents[2]
    spec = importlib.util.spec_from_file_location("info_build", root / "rust/context-taint-fixtures/build_native.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = Path(__file__).resolve().parent
    helper.main()


if __name__ == "__main__":
    main()
