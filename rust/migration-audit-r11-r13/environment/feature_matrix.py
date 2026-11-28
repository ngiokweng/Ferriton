"""Check all forwarded backend configurations against one frozen source snapshot."""

import argparse
import hashlib
from itertools import combinations
import json
from pathlib import Path
import re
import subprocess
import time

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).parent


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def source_pin():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version=1", "--locked", "--offline"], cwd=ROOT, text=True))
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__)}
    for package in metadata["packages"]:
        if package["name"] != "ferriton" and not package["name"].endswith("-core"):
            continue
        paths.add(Path(package["manifest_path"]))
        for target in package["targets"]:
            source = Path(target["src_path"])
            paths.add(source)
            paths.update(source.parent.rglob("*.rs"))
        build_script = Path(package["manifest_path"]).parent / "build.rs"
        if build_script.exists():
            paths.add(build_script)
    return {path.relative_to(ROOT).as_posix(): digest(path) for path in sorted(paths)}


def run(command, name, output):
    started = time.perf_counter()
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    elapsed = time.perf_counter() - started
    (output / (name + ".txt")).write_text(result.stdout, encoding="utf-8")
    receipt = {"command": command, "exit_code": result.returncode, "elapsed_seconds": elapsed,
               "passed_tests": sum(map(int, re.findall(r"test result: ok\. (\d+) passed", result.stdout))),
               "log_sha256": hashlib.sha256(result.stdout.encode()).hexdigest()}
    if result.returncode:
        print(result.stdout[-12000:], flush=True)
        raise RuntimeError(f"Backend acceptance failed: {name}")
    return receipt


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--warmup", action="store_true")
    args = parser.parse_args()
    if args.warmup:
        subprocess.run(["cargo", "check", "-p", "ferriton", "-p", "ferriton-arm-context-core", "--all-features", "--locked", "--offline"], cwd=ROOT, check=True)
        return
    before = source_pin()
    identity = hashlib.sha256(json.dumps(before, sort_keys=True).encode()).hexdigest()
    output = HERE / "matrix"
    output.mkdir(exist_ok=True)
    results = {"passed": False, "run_id": identity, "source_sha256": before, "configurations": {}}
    receipt_path = HERE / "feature-matrix.json"
    for count in range(4):
        for selected in combinations(("llvm", "z3", "bitwuzla"), count):
            name = "-".join(selected) or "disabled"
            # Select only facade features. Applying unqualified names to both
            # packages would bypass the forwarding this matrix must verify.
            flags = ["--features", ",".join("ferriton/" + feature for feature in selected)] if selected else []
            base = ["-p", "ferriton", "-p", "ferriton-arm-context-core", "--no-default-features", *flags, "--locked", "--offline"]
            clippy = run(["cargo", "clippy", *base, "--all-targets", "--", "-D", "warnings"], name + "-clippy", output)
            tests = run(["cargo", "test", *base], name + "-tests", output)
            results["configurations"][name] = {"passed": True, "clippy": clippy, "tests": tests}
            receipt_path.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
            print(f"Backend {name}: {tests['passed_tests']} tests passed", flush=True)
    results["public_solver_converters"] = run(
        ["cargo", "test", "-p", "ferriton-solver-core", "--all-features", "--locked", "--offline"],
        "solver-public-converters", output)
    after = source_pin()
    if after != before:
        raise RuntimeError("Production sources changed during backend acceptance; rerun after the final edit")
    results["passed"] = True
    receipt_path.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    print(f"Accepted all 8 backend configurations: {identity}", flush=True)


if __name__ == "__main__":
    main()
