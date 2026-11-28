"""Retain the unchanged full-corpus runner's continued AST evidence together."""

import argparse
from pathlib import Path
import subprocess
import sys


CONTINUED = Path(__file__).resolve().parent
AUDIT = CONTINUED.parent
ROOT = AUDIT.parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--label", required=True)
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    filename = f"performance-{args.label}-ast-lowlevel-release.json"
    destination = CONTINUED / filename
    if destination.exists():
        parser.error(f"Existing evidence is retained: {destination}")
    subprocess.run(
        [sys.executable, str(AUDIT / "performance.py"), "--module", "ast-lowlevel",
         "--profile", "release", "--label", args.label,
         "--repeats", str(args.repeats), "--fresh-ast-oracle"],
        cwd=ROOT, check=True,
    )
    (AUDIT / filename).rename(destination)
    print(destination, flush=True)


if __name__ == "__main__":
    main()
