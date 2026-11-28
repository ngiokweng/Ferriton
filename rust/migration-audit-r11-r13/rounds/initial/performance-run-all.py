"""Run final caller measurements sequentially after builds and gates finish."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from performance import MODULES


ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--label", default="final")
    parser.add_argument("--repeats", default=3, type=int)
    parser.add_argument("--resume", action="store_true", help="Reuse only passing receipts whose sources and artifacts still match")
    args = parser.parse_args()
    for module in MODULES:
        receipt_path = HERE / f"performance-{args.label}-{module}-release.json"
        if args.resume and receipt_path.is_file():
            receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
            if not receipt["passed"]:
                raise RuntimeError("A failed measurement requires a new label: " + str(receipt_path))
            for key in ("sources_sha256", "binaries_sha256"):
                for filename, expected in receipt[key].items():
                    path = Path(filename)
                    if not path.is_absolute():
                        path = ROOT / path
                    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
                        raise RuntimeError("Cannot resume changed evidence: " + filename)
            print("Reusing pinned " + module, flush=True)
            continue
        command = [sys.executable, str(HERE / "performance.py"), "--module", module,
                   "--profile", "release", "--label", args.label, "--repeats", str(args.repeats),
                   "--dll-dir", str(ROOT / "target/solver-native/z3-4.13.3-x64-win/bin"),
                   "--dll-dir", str(ROOT / "target/solver-native/bitwuzla-shared")]
        if module.startswith("ast-"):
            command.append("--fresh-ast-oracle")
        elif module in ("libc", "libc-execution"):
            directory = ROOT / "target/migration-audit-r11-r13/native/triton-baseline/src/libtriton/Release"
            command += ["--native-dir", str(directory), "--dll-dir", str(directory)]
        print("Measuring " + module, flush=True)
        subprocess.run(command, cwd=ROOT, check=True)
    subprocess.run([sys.executable, str(HERE / "performance-core.py"), "--label", args.label],
                   cwd=ROOT, check=True)
    if args.label == "final":
        subprocess.run([sys.executable, str(HERE / "performance-summary.py")], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
