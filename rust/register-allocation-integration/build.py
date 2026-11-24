"""Build supplemental native witnesses without changing the frozen planning observer."""

import importlib.util
from pathlib import Path


def main():
    """Reuse the retained CMake locator with this new observer's build directory."""
    here = Path(__file__).resolve().parent
    path = here.parent / "register-allocation-planning/build.py"
    spec = importlib.util.spec_from_file_location("register_supplement_build", path)
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.HERE = here
    helper.main()


if __name__ == "__main__":
    main()
