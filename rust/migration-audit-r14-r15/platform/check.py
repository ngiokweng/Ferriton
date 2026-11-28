"""Run the production Rust platform contract and preserve host-specific receipts."""
from __future__ import annotations

import argparse
import hashlib
import itertools
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time
import tomllib

ROOT = Path(__file__).resolve().parents[3]
BACKENDS = ("z3", "bitwuzla", "llvm")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "target/platform")
    parser.add_argument("--matrix", action="store_true", help="Run all eight backend combinations")
    parser.add_argument("--features", default="", help="Comma-separated facade backends")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--list", action="store_true", help="Print commands without running them")
    args = parser.parse_args()
    args.out = args.out.resolve()
    features = sorted(set(filter(None, args.features.split(","))))
    if set(features) - set(BACKENDS) or (features and args.matrix):
        parser.error("Choose --matrix or a subset of z3,bitwuzla,llvm")
    manifests = [ROOT / "rust/ferriton/Cargo.toml", *sorted((ROOT / "rust").glob("*-core/Cargo.toml"))]
    packages = [tomllib.loads(path.read_text(encoding="utf-8"))["package"]["name"] for path in manifests]
    package_flags = [argument for package in packages for argument in ("-p", package)]
    common = ["--locked", *( ["--offline"] if args.offline else [])]
    combinations = [features]
    if args.matrix:
        combinations = [[name for name, enabled in zip(BACKENDS, bits) if enabled]
                        for bits in itertools.product((False, True), repeat=3)]
    commands: list[tuple[str, list[str]]] = [
        ("rustc", ["rustc", "-Vv"]), ("cargo", ["cargo", "-V"]),
        ("format", ["cargo", "fmt", "--all", "--check"]),
        ("llvm-build-script", [sys.executable,
                               "rust/migration-audit-r14-r15/platform/test_llvm_build.py",
                               "--out", str(args.out / "build-script"), "--receipt",
                               str(args.out / "llvm-build-validation.json")]),
    ]
    for selected in combinations:
        label = "-".join(selected) or "default"
        flags = ["--features", ",".join(f"ferriton/{name}" for name in selected)] if selected else []
        for operation, extra in [("check", []), ("clippy", ["--", "-D", "warnings"]),
                                 ("test", []), ("build", ["--release"])]:
            commands.append((f"{label}-{operation}",
                             ["cargo", operation, *package_flags, *common, *flags, *extra]))
        commands.append((f"{label}-example", ["cargo", "run", "-p", "ferriton", *common,
                                             *flags, "--release", "--example", "execute"]))
    commands.append(("sdk-build", [sys.executable, "rust/distribution/build_sdk.py",
                                   *( ["--offline"] if args.offline else [])]))
    commands.append(("sdk-install", [sys.executable, "rust/distribution/verify_sdk.py", "--receipt",
                                     str(args.out / "sdk-installation.json"),
                                     *( ["--offline"] if args.offline else []),
                                     *( ["--all-features"] if args.matrix or len(features) == 3 else [])]))
    if args.list:
        print(json.dumps({"packages": packages, "combinations": combinations, "commands": commands}, indent=2))
        return 0
    args.out.mkdir(parents=True, exist_ok=True)
    started = time.time()
    receipt = {"schema": "ferriton-platform-check@1", "passed": False,
               "host": {"system": platform.system(), "machine": platform.machine(),
                        "release": platform.release(), "python": platform.python_version()},
               "backend_combinations": combinations, "packages": packages, "commands": [],
               "runner_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
    environment = dict(os.environ)
    # SDK runtime checks must not accidentally use a characterization loader.
    environment.pop("PYTHONPATH", None)
    try:
        for label, command in commands:
            print(f"Running {label}", flush=True)
            log = args.out / f"{label}.log"
            with log.open("w", encoding="utf-8", newline="\n") as stream:
                process = subprocess.run(command, cwd=ROOT, env=environment,
                                         stdout=stream, stderr=subprocess.STDOUT, text=True)
            receipt["commands"].append({"name": label, "command": command,
                                         "exit_code": process.returncode, "log": log.name,
                                         "log_sha256": hashlib.sha256(log.read_bytes()).hexdigest()})
            if process.returncode:
                print(log.read_text(encoding="utf-8", errors="replace")[-12000:], file=sys.stderr)
                return process.returncode
        receipt["passed"] = True
        return 0
    finally:
        receipt["elapsed_seconds"] = time.time() - started
        (args.out / "validation.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    raise SystemExit(main())
