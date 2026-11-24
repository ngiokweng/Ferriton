"""Build supplemental witnesses without changing the frozen first observer."""

import importlib.util
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def main():
    """Build the separate supplemental DLL using the retained CMake and pinned library."""
    spec = importlib.util.spec_from_file_location("expression_cmake", ROOT / "rust/context-lea-planning/rebuild.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    cmake = helper.cmake()
    folder = HERE / "native-build/supplement"
    logs = folder / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    for name, args in (("configure", ["-S", HERE / "native-supplement", "-B", folder, "-G", "Visual Studio 18 2026"]),
                       ("build", ["--build", folder, "--config", "Release", "--parallel", "4"])):
        result = subprocess.run([str(cmake), *map(str, args)], capture_output=True, encoding="utf-8", errors="replace")
        (logs / f"{name}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[-6000:])
    print("Pinned supplemental register/volatile observer built")


if __name__ == "__main__":
    main()
