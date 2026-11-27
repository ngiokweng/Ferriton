"""Build a separately enabled LLVM oracle without mutating the pinned source."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / "target/llvm-native"
SDK = BUILD / "clang+llvm-20.1.8-x86_64-pc-windows-msvc"


def main():
    """Configure and build pinned Triton against matching LLVM and retained SMT libraries."""
    installation = Path(subprocess.check_output([
        r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe",
        "-latest", "-products", "*", "-property", "installationPath"
    ], text=True).strip())
    cmake = installation / "Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe"
    source = ROOT / "rust/oracle-native/triton-pinned"
    if subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip() != "0ff0315021c416995e169334b25eb84f818caaeb":
        raise RuntimeError("Native source pin changed")
    config = SDK / "bin/llvm-config.exe"
    libs = subprocess.check_output([str(config), "--link-static", "--libfiles", "core", "passes", "irreader"], text=True).split()
    systems = subprocess.check_output([str(config), "--link-static", "--system-libs"], text=True).split()
    # The official SDK advertises its unshipped XML manifest library even when
    # these LLVM components do not use it; the actual linker verifies the closure.
    systems = [name for name in systems if name != "libxml2s.lib"]
    solver = ROOT / "target/solver-native"
    include = ROOT / "rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include"
    capstone = ROOT / "rust/context-lea-planning/native-build/logs/capstone.lib"
    options = [str(cmake), "-S", str(source), "-B", str(BUILD / "triton"), "-G", "Visual Studio 18 2026",
               "-DCMAKE_POLICY_DEFAULT_CMP0091=NEW", "-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded",
               "-DZ3_INTERFACE=ON", "-DBITWUZLA_INTERFACE=ON", "-DLLVM_INTERFACE=ON", "-DBOOST_INTERFACE=OFF",
               "-DBUILD_EXAMPLES=OFF", "-DPYTHON_BINDINGS=ON", f"-DPYTHON_EXECUTABLE={sys.executable}",
               f"-DCAPSTONE_INCLUDE_DIRS={include}", f"-DCAPSTONE_LIBRARIES={capstone}",
               f"-DZ3_INCLUDE_DIRS={solver / 'z3-4.13.3-x64-win/include'}",
               f"-DZ3_LIBRARIES={solver / 'z3-4.13.3-x64-win/bin/libz3.lib'}",
               f"-DBITWUZLA_INCLUDE_DIRS={solver / 'Bitwuzla-Win64-x86_64-static/include'}",
               f"-DBITWUZLA_LIBRARIES={solver / 'bitwuzla-shared/bitwuzla.lib'}",
               f"-DLLVM_INCLUDE_DIRS={SDK / 'include'}", "-DLLVM_LIBRARIES=" + ";".join(libs + systems)]
    subprocess.run(options, check=True)
    subprocess.run([str(cmake), "--build", str(BUILD / "triton"), "--config", "Release", "--target", "python-triton", "--parallel", "4"], check=True)
    files = [BUILD / "triton/src/libtriton/Release" / name for name in ("triton.pyd", "triton.dll")]
    receipt = {"source": "0ff0315021c416995e169334b25eb84f818caaeb", "python": sys.version,
               "llvm": subprocess.check_output([str(config), "--version"], text=True).strip(),
               "libraries": libs + systems,
               "sha256": {p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}}
    (ROOT / "rust/llvm-integration/native-build.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
