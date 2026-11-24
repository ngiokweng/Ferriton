"""Build this plan's observer against the retained source-pinned Triton library."""

import importlib.util
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def main():
    """Locate retained CMake and build only the new observation DLL."""
    spec = importlib.util.spec_from_file_location("register_cmake", ROOT / "rust/context-lea-planning/rebuild.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    logs = HERE / "native-build/logs"
    logs.mkdir(parents=True, exist_ok=True)
    for name, args in (
        ("configure", ["-S", HERE / "native", "-B", HERE / "native-build", "-G", "Visual Studio 18 2026"]),
        ("build", ["--build", HERE / "native-build", "--config", "Release", "--parallel", "4"]),
    ):
        result = subprocess.run([str(helper.cmake()), *map(str, args)], capture_output=True,
                                encoding="utf-8", errors="replace")
        (logs / f"{name}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[-6000:])
    print("Pinned native register allocation observer built", flush=True)


if __name__ == "__main__":
    main()
