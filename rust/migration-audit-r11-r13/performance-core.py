"""Measure a direct, warmed Rust SDK consumer and retain build/source provenance."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
AUDIT = Path(__file__).resolve().parent
CONSUMER = AUDIT / "performance-core"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--label", required=True)
    args = parser.parse_args()
    if not args.label or any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_" for c in args.label):
        parser.error("Use a label containing only letters, numbers, underscores or hyphens")
    output = AUDIT / ("performance-core-" + args.label + ".json")
    if output.exists() and output.stat().st_size:
        parser.error("Existing measurements are retained; choose a new label")
    paths = [ROOT / "Cargo.lock", ROOT / "rust/solver-core/Cargo.toml",
             CONSUMER / "Cargo.toml", CONSUMER / "src/main.rs", Path(__file__)]
    paths += list((ROOT / "rust/solver-core/src").glob("*.rs"))
    digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
    sources = {path.relative_to(ROOT).as_posix(): digest(path) for path in paths}
    command = ["cargo", "run", "--manifest-path", str(CONSUMER / "Cargo.toml"),
               "--release", "--offline", "--target-dir", str(ROOT / "target/performance-core")]
    run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    (AUDIT / ("performance-core-" + args.label + ".log")).write_text(run.stderr, encoding="utf-8")
    if run.returncode:
        raise SystemExit(run.stderr)
    receipt = json.loads(run.stdout)
    if sources != {path.relative_to(ROOT).as_posix(): digest(path) for path in paths}:
        raise RuntimeError("Sources changed during this build/measurement; repeat with a fresh label")
    receipt.update(label=args.label, profile="release", sources_sha256=sources,
                   artifact_sha256=digest(ROOT / "target/performance-core/release/ferriton-performance-consumer.exe"),
                   platform=platform.platform(), python=sys.version,
                   cargo=subprocess.check_output(["cargo", "--version"], text=True).strip())
    output.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"file": str(output), "median_ns_per_call": receipt["median_ns_per_call"]}))


if __name__ == "__main__":
    main()
