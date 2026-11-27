"""Build an independent R07/R08 observer against the retained native library."""

import importlib.util
from pathlib import Path


def main():
    """Reuse the pinned compiler configuration without changing old observers."""
    root = Path(__file__).resolve().parents[2]
    spec = importlib.util.spec_from_file_location("lifetime_native_build", root / "rust/context-taint-fixtures/build_native.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = Path(__file__).resolve().parent
    helper.main()


if __name__ == "__main__":
    main()
