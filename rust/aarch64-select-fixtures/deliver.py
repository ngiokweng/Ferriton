"""Rebuild final sources, replay retained Rust corpora and publish the verified checkpoint."""

from pathlib import Path
import subprocess
import sys


def main():
    """Keep DLL-loaded replay and compilation phases in separate checked processes."""
    here = Path(__file__).resolve().parent
    root = here.parents[1]
    for command in ([here / "final_review.py"],
                    [root / "rust/aarch64-select-unit/verify.py", "--phase", "report"],
                    [here / "finalize.py"]):
        subprocess.run([sys.executable, *map(str, command)], cwd=root, check=True)


if __name__ == "__main__":
    main()
