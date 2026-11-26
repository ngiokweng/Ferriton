"""Build the pinned raw-range observer using the retained native build mechanics."""

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Compile the new observer without changing the pinned original or earlier helpers."""
    spec = importlib.util.spec_from_file_location("assignment_native_build", ROOT / "rust/context-taint-fixtures/build_native.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = Path(__file__).resolve().parent
    helper.main()


if __name__ == "__main__":
    main()
