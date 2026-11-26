"""Run the repository's configured rust-anything CLI with the pinned Python runtime."""

import os
from pathlib import Path
import subprocess
import sys


def main():
    """Save stdout/stderr receipts and propagate the requested tool command's status."""
    root = Path(__file__).resolve().parents[2]
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PYTHONUTF8"] = "1"
    os.environ["PATH"] = str(root / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    action = sys.argv[1]
    result = subprocess.run([str(root / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"), action, str(root / "rust/libc-stubs-unit"), *sys.argv[2:]], cwd=root, text=True, encoding="utf-8", capture_output=True)
    folder = root / "rust/libc-stubs-integration"
    (folder / (action + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    print(result.stdout + result.stderr, end="")
    raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
