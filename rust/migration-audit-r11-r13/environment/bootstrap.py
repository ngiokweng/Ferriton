"""Rebuild this audit's local Windows oracle without changing historical evidence."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import urllib.error
import urllib.request


ROOT = Path(__file__).resolve().parents[3]
NATIVE = ROOT / "target/migration-audit-r11-r13/native"
CAPSTONE_COMMIT = "52c66920fc7bfa15fd9626dfd9f646c698aaa99b"


def command(*args):
    subprocess.run(list(map(str, args)), cwd=ROOT, check=True)


def setup_module():
    spec = importlib.util.spec_from_file_location("retained_solver_setup", ROOT / "rust/solver-fixtures/setup.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def fetch_input(setup, item):
    try:
        return setup.fetch(item)
    except urllib.error.HTTPError as error:
        name, original_url = item
        if error.code != 404 or name != "mingw-w64-x86_64-mpfr-4.2.1-2-any.pkg.tar.zst":
            raise
        # The old MSYS2 package was pruned upstream. Keep the exact recorded SHA.
        url = "https://mirrors.qlu.edu.cn/msys2/mingw/mingw64/" + name
        archive = setup.BUILD / name
        with urllib.request.urlopen(url, timeout=45) as response:
            payload = response.read()
        if hashlib.sha256(payload).hexdigest() != setup.PINS[name]:
            raise RuntimeError("Pinned MPFR mirror hash mismatch")
        archive.write_bytes(payload)
        result = setup.fetch((name, url))
        result["original_url"] = original_url
        return result


def solver_sdk(setup):
    python = setup.BUILD / "venv/Scripts/python.exe"
    sevenzip = Path(os.environ["ProgramFiles"]) / "7-Zip/7z.exe"
    if not (setup.BUILD / "w64devkit/bin/g++.exe").exists():
        command(sevenzip, "x", setup.BUILD / "w64devkit-x64-2.11.0.7z.exe", f"-o{setup.BUILD}", "-y")
    for name in setup.PINS:
        if name.endswith(".zst"):
            script = "import tarfile,zstandard,sys; p=zstandard.ZstdDecompressor().stream_reader(open(sys.argv[1],'rb')); tarfile.open(fileobj=p,mode='r|').extractall(sys.argv[2],filter='data')"
            command(python, "-c", script, setup.BUILD / name, setup.BUILD / "math")
    shared = setup.BUILD / "bitwuzla-shared"
    shared.mkdir(exist_ok=True)
    command(setup.BUILD / "w64devkit/bin/g++.exe", "-shared", "-o", shared / "bitwuzla.dll",
            "-Wl,--whole-archive", setup.BUILD / "Bitwuzla-Win64-x86_64-static/lib/libbitwuzla.a",
            "-Wl,--no-whole-archive", "-L" + str(setup.BUILD / "math/mingw64/lib"), "-static", "-lmpfr", "-lgmp",
            "-lpsapi", "-lws2_32", "-Wl,--export-all-symbols", "-Wl,--output-def=" + str(shared / "bitwuzla.def"),
            "-Wl,--out-implib=" + str(shared / "libbitwuzla.dll.a"))
    exports = re.findall(r"^\s*(bitwuzla_\w+)\s+@", (shared / "bitwuzla.def").read_text(), re.M)
    if len(exports) < 180:
        raise RuntimeError("Bitwuzla C export list is incomplete")
    definition = shared / "bitwuzla-c.def"
    definition.write_text("LIBRARY bitwuzla.dll\nEXPORTS\n" + "\n".join(exports) + "\n")
    command("lib.exe", "/nologo", "/machine:x64", "/def:" + str(definition), "/out:" + str(shared / "bitwuzla.lib"))
    return shared


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--triton", type=Path, default=ROOT.parent / "Triton")
    parser.add_argument("--solvers", action="store_true")
    parser.add_argument("--inputs-only", action="store_true")
    args = parser.parse_args()
    NATIVE.mkdir(parents=True, exist_ok=True)
    setup = setup_module()
    installation = setup.msvc_environment()
    cmake = installation / "Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe"
    source = args.triton.resolve()
    revision = subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip()
    dirty = subprocess.check_output(["git", "-C", str(source), "status", "--porcelain"], text=True)
    if dirty:
        raise RuntimeError("The native source has local changes; explicitly seal it before building")
    capstone = NATIVE / "capstone-5.0.7"
    if not capstone.exists():
        command("git", "clone", "--depth", "1", "--branch", "5.0.7", "https://github.com/capstone-engine/capstone.git", capstone)
    observed = subprocess.check_output(["git", "-C", str(capstone), "rev-parse", "HEAD"], text=True).strip()
    if observed != CAPSTONE_COMMIT:
        raise RuntimeError(f"Capstone pin mismatch: {observed}")
    downloads = []
    if args.solvers:
        setup.BUILD.mkdir(parents=True, exist_ok=True)
        with ThreadPoolExecutor(max_workers=4) as pool:
            downloads = list(pool.map(lambda item: fetch_input(setup, item), setup.INPUTS))
        venv_python = setup.BUILD / "venv/Scripts/python.exe"
        if not venv_python.exists():
            command(sys.executable, "-m", "venv", setup.BUILD / "venv")
        command(venv_python, "-m", "pip", "install", "libclang==18.1.1", "zstandard==0.25.0")
    if args.inputs_only:
        print(json.dumps({"source": str(source), "revision": revision, "downloads": downloads}, indent=2))
        return
    capstone_build = NATIVE / "capstone-build"
    capstone_prefix = NATIVE / "capstone-prefix"
    command(cmake, "-S", capstone, "-B", capstone_build, "-G", "Visual Studio 18 2026",
            "-DCAPSTONE_BUILD_TESTS=OFF", "-DCAPSTONE_BUILD_CSTOOL=OFF", "-DCAPSTONE_INSTALL=ON",
            "-DCAPSTONE_ARCHITECTURE_DEFAULT=OFF", "-DCAPSTONE_ARM_SUPPORT=ON", "-DCAPSTONE_ARM64_SUPPORT=ON")
    command(cmake, "--build", capstone_build, "--config", "Release", "--target", "capstone_static", "--parallel", "4")
    command(cmake, "--install", capstone_build, "--config", "Release", "--prefix", capstone_prefix)
    shared = solver_sdk(setup) if args.solvers else None
    build = setup.BUILD / "triton-z3" if args.solvers else NATIVE / "triton-baseline"
    solver_args = []
    if args.solvers:
        z3 = setup.BUILD / "z3-4.13.3-x64-win"
        solver_args = [f"-DZ3_INCLUDE_DIRS={z3 / 'include'}", f"-DZ3_LIBRARIES={z3 / 'bin/libz3.lib'}",
                       f"-DBITWUZLA_INCLUDE_DIRS={setup.BUILD / 'Bitwuzla-Win64-x86_64-static/include'}",
                       f"-DBITWUZLA_LIBRARIES={shared / 'bitwuzla.lib'}"]
    command(cmake, "-S", source, "-B", build, "-G", "Visual Studio 18 2026",
            "-DZ3_INTERFACE=" + ("ON" if args.solvers else "OFF"),
            "-DBITWUZLA_INTERFACE=" + ("ON" if args.solvers else "OFF"), "-DLLVM_INTERFACE=OFF", "-DBOOST_INTERFACE=OFF",
            "-DBUILD_EXAMPLES=OFF", "-DENABLE_TEST=OFF", "-DPYTHON_BINDINGS=ON", "-DPYTHON_BINDINGS_AUTOCOMPLETE=OFF",
            f"-DPYTHON_EXECUTABLE={sys.executable}", f"-DCAPSTONE_INCLUDE_DIRS={capstone_prefix / 'include'}",
            f"-DCAPSTONE_LIBRARIES={capstone_prefix / 'lib/capstone.lib'}", *solver_args)
    command(cmake, "--build", build, "--config", "Release", "--target", "python-triton", "--parallel", "4")
    runtime = build / "src/libtriton/Release"
    check = "import os,sys; handles=[os.add_dll_directory(p) for p in sys.argv[1:]]; sys.path.insert(0,sys.argv[1]); import triton; print(triton.__file__); print(len(triton.STUBS.AARCH64.LIBC.symbols))"
    command(sys.executable, "-c", check, runtime, *([shared, setup.BUILD / "z3-4.13.3-x64-win/bin"] if args.solvers else []))
    receipt = {
        "passed": True, "source": str(source), "revision": revision, "source_clean": True,
        "capstone_revision": observed, "python": sys.version, "python_executable": sys.executable,
        "visual_studio": str(installation), "cmake": str(cmake), "runtime": str(runtime),
        "features": {"z3": args.solvers, "bitwuzla": args.solvers, "llvm": False}, "downloads": downloads,
        "files": {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
                  for p in (runtime / "triton.pyd", runtime / "triton.dll", capstone_prefix / "lib/capstone.lib")},
    }
    receipt_name = "native-solvers-build.json" if args.solvers else "native-build.json"
    (Path(__file__).parent / receipt_name).write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
