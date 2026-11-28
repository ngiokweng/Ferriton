"""Run current-source workspace and backend checks without replacing older receipts."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
from itertools import combinations
import json
from pathlib import Path
import platform
import re
import subprocess
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def source_pin() -> dict[str, str]:
    # Reuse the established inventory, not the historical runner/output location.
    path = ROOT / "rust/migration-audit-r11-r13/check_workspace.py"
    spec = importlib.util.spec_from_file_location("retained_workspace_inventory", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    paths = module.source_pin()
    paths[Path(__file__).relative_to(ROOT).as_posix()] = digest(Path(__file__))
    for source in (ROOT / "rust/distribution").glob("*"):
        if source.is_file():
            paths[source.relative_to(ROOT).as_posix()] = digest(source)
    return dict(sorted(paths.items()))


def write(path: Path, value: dict) -> None:
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=HERE / "checks")
    parser.add_argument("--backends", action="store_true", help="Run all eight configured native backend combinations")
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    pin = source_pin()
    receipt = {
        "schema": "ferriton-current-checks@1", "passed": False,
        "host": platform.platform(), "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "source_sha256": pin, "workspace": {}, "backends": {},
        "all_backend_combinations_requested": args.backends,
    }
    destination = output / "acceptance.json"
    write(destination, receipt)
    locked = ["--locked", *(["--offline"] if args.offline else [])]

    def run(name: str, arguments: list[str]) -> dict:
        started = time.perf_counter()
        process = subprocess.run(["cargo", *arguments], cwd=ROOT, stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
        log = output / (name + ".log")
        log.write_text(process.stdout, encoding="utf-8")
        value = {
            "passed": process.returncode == 0, "command": ["cargo", *arguments],
            "exit_code": process.returncode, "elapsed_seconds": time.perf_counter() - started,
            "log": log.name, "log_sha256": digest(log),
            "passed_tests": sum(map(int, re.findall(r"test result: ok\. (\d+) passed", process.stdout))),
        }
        print(f"{name}: {'passed' if value['passed'] else 'FAILED'} ({value['elapsed_seconds']:.1f}s)", flush=True)
        if process.returncode:
            receipt["failure"] = value
            write(destination, receipt)
            raise RuntimeError(process.stdout[-12000:])
        return value

    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", *locked],
        "clippy": ["clippy", "--workspace", "--all-targets", *locked, "--", "-D", "warnings"],
        "tests": ["test", "--workspace", *locked],
        "debug": ["build", "--workspace", *locked],
        "release": ["build", "--workspace", "--release", *locked],
    }
    for name, arguments in commands.items():
        receipt["workspace"][name] = run(name, arguments)
        write(destination, receipt)
    if args.backends:
        for count in range(4):
            for selected in combinations(("llvm", "z3", "bitwuzla"), count):
                name = "-".join(selected) or "disabled"
                flags = ["--features", ",".join("ferriton/" + feature for feature in selected)] if selected else []
                base = ["-p", "ferriton", "-p", "ferriton-arm-context-core", "--no-default-features", *flags, *locked]
                receipt["backends"][name] = {
                    "clippy": run(name + "-clippy", ["clippy", *base, "--all-targets", "--", "-D", "warnings"]),
                    "tests": run(name + "-tests", ["test", *base]),
                }
                write(destination, receipt)
        receipt["public_solver_converters"] = run(
            "solver-public-converters", ["test", "-p", "ferriton-solver-core", "--all-features", *locked])
    if source_pin() != pin:
        raise RuntimeError("Build inputs changed during checks; rerun after source freeze")
    if receipt["workspace"]["tests"]["passed_tests"] < 1448:
        raise RuntimeError("Workspace test count fell below the last accepted milestone")
    receipt["passed"] = True
    write(destination, receipt)


if __name__ == "__main__":
    main()
