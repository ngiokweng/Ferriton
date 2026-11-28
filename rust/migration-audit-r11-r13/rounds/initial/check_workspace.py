"""Run complete workspace acceptance with source hashes from this computer."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import re
import subprocess
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def source_pin() -> dict[str, str]:
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__)}
    for package in (ROOT / "rust").iterdir():
        if package.is_dir() and (package / "Cargo.toml").is_file():
            paths.add(package / "Cargo.toml")
            for directory in ("src", "tests", "examples", "data"):
                if (package / directory).is_dir():
                    paths.update(path for path in (package / directory).rglob("*") if path.is_file())
            if (package / "build.rs").is_file():
                paths.add(package / "build.rs")
            for asset in ("cases.jsonl", "native-cases.json"):
                if (package / asset).is_file():
                    paths.add(package / asset)
    for vendor in ("capstone", "capstone-sys"):
        paths.update(path for path in (ROOT / "rust/vendor" / vendor).rglob("*") if path.is_file())
    return {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sorted(paths)}


def main() -> None:
    destination = HERE / "workspace"
    destination.mkdir(parents=True, exist_ok=True)
    pin = source_pin()
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "tests": ["test", "--workspace", "--locked", "--offline"],
        "debug": ["build", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    receipt = {"passed": False, "source_sha256": pin, "checks": {},
               "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()}
    target = destination / "acceptance.json"
    for name, arguments in commands.items():
        started = time.time()
        process = subprocess.run(["cargo", *arguments], cwd=ROOT, text=True,
                                 encoding="utf-8", errors="replace", stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT)
        log = destination / f"{name}.log"
        log.write_text(process.stdout, encoding="utf-8")
        check = {"passed": process.returncode == 0, "command": ["cargo", *arguments],
                 "exit_code": process.returncode, "elapsed_seconds": time.time() - started,
                 "log_sha256": hashlib.sha256(log.read_bytes()).hexdigest()}
        if name == "tests":
            check["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", process.stdout)))
        receipt["checks"][name] = check
        target.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
        print(f"{name}: {'passed' if check['passed'] else 'FAILED'} ({check['elapsed_seconds']:.1f}s)", flush=True)
        if process.returncode:
            raise SystemExit(process.stdout[-8000:])
    if source_pin() != pin:
        raise RuntimeError("Build inputs changed during acceptance; rerun after source freeze")
    receipt["passed"] = True
    target.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
