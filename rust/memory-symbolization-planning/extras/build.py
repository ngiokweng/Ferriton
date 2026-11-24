"""Build supplementary native witnesses without rebuilding the frozen observer."""

import importlib.util
from pathlib import Path
import subprocess


def main():
    """Build the independent ONLY_ON_SYMBOLIZED and LEA observer DLL."""
    here = Path(__file__).resolve().parent
    spec = importlib.util.spec_from_file_location(
        "memory_extras_cmake", here.parents[1] / "context-lea-planning/rebuild.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    build = here.parent / "native-build/extras"
    logs = build / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    for name, args in (
        ("configure", ["-S", here / "native", "-B", build, "-G", "Visual Studio 18 2026"]),
        ("build", ["--build", build, "--config", "Release", "--parallel", "4"]),
    ):
        result = subprocess.run([str(helper.cmake()), *map(str, args)], capture_output=True,
                                encoding="utf-8", errors="replace", timeout=900)
        (logs / f"{name}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[-6000:])
    print("Supplementary native memory observer built", flush=True)


if __name__ == "__main__":
    main()
