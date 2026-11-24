"""Build the new native observer against the existing verified pinned Triton build."""

import importlib.util
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def main():
    """Locate CMake through the retained helper and build only this observer."""
    spec = importlib.util.spec_from_file_location("lea_rebuild", ROOT / "rust/context-lea-planning/rebuild.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    cmake = helper.cmake()
    logs = HERE / "native-build/logs"
    logs.mkdir(parents=True, exist_ok=True)
    for name, args in (("configure", ["-S", HERE / "native-supplement", "-B", HERE / "native-build/supplement", "-G", "Visual Studio 18 2026"]),
                       ("build", ["--build", HERE / "native-build/supplement", "--config", "Release", "--parallel", "4"])):
        result = subprocess.run([str(cmake), *map(str, args)], capture_output=True, encoding="utf-8", errors="replace")
        (logs / f"{name}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[-6000:])
    print("Pinned native instruction read supplement built")


if __name__ == "__main__":
    main()
