"""Build the pinned native Context taint observer."""

import importlib.util
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Compile against the retained Python runtime and pinned Triton DLL."""
    spec = importlib.util.spec_from_file_location("export_cmake", ROOT / "rust/context-lea-planning/rebuild.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    cmake = helper.cmake()
    args = ["-S", HERE / "native", "-B", HERE / "native-build", "-G", "Visual Studio 18 2026",
            "-DPython3_EXECUTABLE=" + sys.executable, "-DPython3_ROOT_DIR=" + str(Path(sys.executable).parent),
            "-DTRITON_SOURCE=" + str(ROOT / "rust/oracle-native/triton-pinned"),
            "-DTRITON_BUILD=" + str(ROOT / "rust/oracle-native/triton-507-build"),
            "-DTRITON_CAPSTONE_INCLUDE=" + str(ROOT / "rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include")]
    for name, command in (("configure", args), ("build", ["--build", HERE / "native-build", "--config", "Release", "--parallel", "4"])):
        result = subprocess.run([str(cmake), *map(str, command)], capture_output=True, encoding="utf-8", errors="replace")
        (HERE / ("native-" + name + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    print("Pinned C++ Context taint observer built")


if __name__ == "__main__":
    main()

