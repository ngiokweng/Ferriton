"""Validate live Synthesis result time independently of deterministic differential records."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[2]
AUDIT = Path(__file__).parent
CONSUMER = AUDIT / "timing"


def run(*args, name, env=None):
    """Run a checked observer command and retain its complete output."""
    environment = dict(os.environ, CARGO_INCREMENTAL="0")
    if env: environment.update(env)
    result = subprocess.run(list(map(str, args)), cwd=ROOT, env=environment,
                            capture_output=True, encoding="utf-8", errors="replace")
    (AUDIT / "logs" / ("timing-" + name + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def main():
    """Build both public callers, check live clocks and fingerprint their evidence."""
    native_build = ROOT / "target/synthesis-timing-native"
    native_source = ROOT / "rust/oracle-native/triton-pinned"
    triton_build = ROOT / "target/solver-native/triton-z3"
    run("cmake", "-S", CONSUMER, "-B", native_build, "-A", "x64",
        "-DTRITON_SOURCE=" + str(native_source), "-DTRITON_BUILD=" + str(triton_build),
        "-DCAPSTONE_INCLUDE=" + str(ROOT / "rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include"),
        "-DZ3_INCLUDE=" + str(ROOT / "target/solver-native/z3-4.13.3-x64-win/include"),
        "-DBITWUZLA_INCLUDE=" + str(ROOT / "target/solver-native/Bitwuzla-Win64-x86_64-static/include"), name="configure")
    run("cmake", "--build", native_build, "--config", "Release", name="native-build")
    native_exe = native_build / "Release/synthesis_timing.exe"
    native_path = str(triton_build / "src/libtriton/Release") + os.pathsep + str(ROOT / "rust/oracle-native") + os.pathsep + os.environ["PATH"]
    native = json.loads(run(native_exe, name="native", env={"PATH": native_path}))
    lock = CONSUMER / "Cargo.lock"
    if not lock.exists(): shutil.copyfile(ROOT / "Cargo.lock", lock)
    run("cargo", "metadata", "--manifest-path", CONSUMER / "Cargo.toml", "--offline", "--format-version", "1", name="resolve")
    root_packages = {(p["name"], p["version"]): p for p in tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]}
    for package in tomllib.loads(lock.read_text())["package"]:
        if package["name"] == "ferriton-synthesis-timing-consumer": continue
        original = root_packages[(package["name"], package["version"])]
        assert all(package.get(key) == original.get(key) for key in ("source", "checksum"))
    run("cargo", "fmt", "--manifest-path", CONSUMER / "Cargo.toml", "--", "--check", name="fmt")
    args = ["--manifest-path", CONSUMER / "Cargo.toml", "--target-dir", ROOT / "target/synthesis-timing-rust", "--locked", "--offline"]
    run("cargo", "clippy", *args, "--", "-D", "warnings", name="clippy")
    rust = json.loads(run("cargo", "run", *args, name="rust"))
    for side in (native, rust):
        assert len(side["samples"]) == 9 and any(v["reported_ms"] > 0 for v in side["samples"])
        assert all(v["reported_ms"] * 1000 <= v["enclosing_us"] + (1000 if side is native else 0) for v in side["samples"])
    assert rust["process_global_tables_shared"]
    files = [Path(__file__), native_exe, ROOT / "target/synthesis-timing-rust/debug/ferriton-synthesis-timing-consumer.exe"]
    files += [p for p in CONSUMER.rglob("*") if p.is_file()]
    digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
    receipt = dict(passed=True, native=native, rust=rust,
                   source_sha256={p.relative_to(ROOT).as_posix(): digest(p) for p in files})
    (AUDIT / "timing.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print("Native/Rust live milliseconds: 9 samples each; process-wide oracle sharing passed")


if __name__ == "__main__":
    main()
