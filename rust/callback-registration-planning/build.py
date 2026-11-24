"""Build the callback-registration observer against the retained pinned Triton DLL."""

import importlib.util
from pathlib import Path
import subprocess


def main():
    """Configure and compile this observer, retaining complete CMake diagnostics."""
    here = Path(__file__).resolve().parent
    spec = importlib.util.spec_from_file_location(
        "mode_cmake", here.parent / "context-lea-planning/rebuild.py"
    )
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    logs = here / "native-build/logs"
    logs.mkdir(parents=True, exist_ok=True)
    for name, args in (
        ("configure", ["-S", here / "native", "-B", here / "native-build", "-G", "Visual Studio 18 2026"]),
        ("build", ["--build", here / "native-build", "--config", "Release", "--parallel", "4"]),
    ):
        result = subprocess.run(
            [str(helper.cmake()), *map(str, args)], capture_output=True,
            encoding="utf-8", errors="replace", timeout=900,
        )
        (logs / f"{name}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[-6000:])
    print("Pinned native callback-registration observer built", flush=True)


if __name__ == "__main__":
    main()
