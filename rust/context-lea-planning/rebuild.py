"""Rebuild relocated native verification tools without editing frozen adapters."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ORACLE = ROOT / "rust/oracle-native"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
SOURCE = ORACLE / "triton-pinned"
BUILD = ORACLE / "triton-507-build"
LOGS = HERE / "native-build/logs"


def run(*args, log):
    """Run a checked build command and retain its output in the named UTF-8 log."""
    result = subprocess.run([str(arg) for arg in args], cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=900)
    LOGS.mkdir(parents=True, exist_ok=True)
    (LOGS / f"{log}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{log}: {result.returncode}\n{(result.stdout + result.stderr)[-4000:]}")
    return result.stdout


def cmake():
    """Return Visual Studio's bundled CMake executable on the supported Windows host."""
    vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    location = run(vswhere, "-latest", "-products", "*", "-property", "installationPath", log="vswhere").strip()
    return Path(location) / "Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe"


def capstone_import():
    """Build an import library from the installed, version-checked Capstone 5.0.7 DLL."""
    import capstone

    assert capstone.__version__ == "5.0.7", "Install the pinned oracle dependency: pip install capstone==5.0.7"
    package = Path(capstone.__file__).parent
    dll = package / "lib/capstone.dll"
    compiler = shutil.which("cl.exe")
    assert compiler, "Run from an x64 Visual Studio developer shell (cl.exe, lib.exe, dumpbin.exe)."
    tools = Path(compiler).parent
    exports = run(tools / "dumpbin.exe", "/exports", dll, log="capstone-exports")
    names = re.findall(r"^\s+\d+\s+[0-9A-F]+\s+[0-9A-F]+\s+(cs_\w+)\s*$", exports, re.MULTILINE)
    assert len(names) == 20 and "cs_disasm" in names
    definition = LOGS / "capstone.def"
    text = "LIBRARY capstone.dll\nEXPORTS\n" + "\n".join(names) + "\n"
    if not definition.exists() or definition.read_text(encoding="ascii") != text:
        definition.write_text(text, encoding="ascii", newline="\n")
    library = LOGS / "capstone.lib"
    if not library.exists() or definition.stat().st_mtime > library.stat().st_mtime:
        run(tools / "lib.exe", "/nologo", "/machine:x64", f"/def:{definition}", f"/out:{library}", log="capstone-import")
    return package / "include", library, dll


def retained_sources():
    """Mirror retained fixture sources with LF endings so their frozen hash checks still run."""
    mirror = HERE / "native-build/retained-sources"
    names = run("git", "ls-files", "-z", "rust", log="fixture-files").split("\0")
    for name in names:
        path = Path(name)
        if len(path.parts) < 3 or not path.parts[1].endswith("-planning"):
            continue
        if path.suffix not in (".py", ".cpp", ".hpp", ".inc", ".txt") and path.name not in ("baseline.json", "validation.json"):
            continue
        if "before" in path.parts:
            continue
        target = mirror / path
        target.parent.mkdir(parents=True, exist_ok=True)
        data = (ROOT / path).read_bytes().replace(b"\r\n", b"\n")
        if not target.exists() or target.read_bytes() != data:
            target.write_bytes(data)
    return mirror


def build(retained=False):
    """Build the pinned oracle and new observer; optionally rebuild all retained native seams."""
    assert sys.version_info[:2] == (3, 14), "Use Python 3.14, matching the frozen error-message contract."
    if not SOURCE.exists():
        run("git", "-C", ROOT.parent / "Triton", "worktree", "add", "--detach", SOURCE, PIN, log="worktree")
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD", log="source-commit").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno", log="source-status")
    command = cmake()
    headers, library, dll = capstone_import()
    run(command, "-S", SOURCE, "-B", BUILD, "-G", "Visual Studio 18 2026",
        "-DZ3_INTERFACE=OFF", "-DBITWUZLA_INTERFACE=OFF", "-DLLVM_INTERFACE=OFF",
        "-DBOOST_INTERFACE=OFF", "-DBUILD_EXAMPLES=OFF", "-DENABLE_TEST=OFF",
        "-DPYTHON_BINDINGS=ON", "-DPYTHON_BINDINGS_AUTOCOMPLETE=OFF",
        f"-DPYTHON_EXECUTABLE={sys.executable}", f"-DPython3_EXECUTABLE={sys.executable}",
        f"-DPYTHON_INCLUDE_DIR={Path(sys.base_prefix) / 'include'}",
        f"-DPYTHON_LIBRARY={Path(sys.base_prefix) / 'libs/python314.lib'}",
        f"-DCAPSTONE_INCLUDE_DIRS={headers}",
        f"-DCAPSTONE_LIBRARIES={library}", log="triton-configure")
    run(command, "--build", BUILD, "--config", "Release", "--target", "python-triton", "--parallel", "4", log="triton-build")
    release = BUILD / "src/libtriton/Release"
    shutil.copy2(dll, release / dll.name)
    shutil.copy2(dll, ORACLE / dll.name)
    shutil.copy2(release / "triton.pyd", ORACLE / "triton.pyd")
    projects = [(HERE / "native", HERE / "native-build", HERE / "native-build")]
    if retained:
        mirror = retained_sources()
        projects += [(mirror / path.parent.relative_to(ROOT),
                      HERE / "native-build/retained-builds" / path.parent.parent.name,
                      path.parent.parent / "native-build")
                     for path in sorted((ROOT / "rust").glob("*-planning/native/CMakeLists.txt"))
                     if path.parent != HERE / "native"]
        projects.append((ORACLE / "cpu_probe", ORACLE / "cpu-probe-build", ORACLE / "cpu-probe-build"))
    for source, destination, install in projects:
        label = source.parent.name if source.name == "native" else source.name
        run(command, "-S", source, "-B", destination, "-G", "Visual Studio 18 2026",
            f"-DTRITON_SOURCE={SOURCE}", f"-DTRITON_BUILD={BUILD}",
            f"-DTRITON_CAPSTONE_INCLUDE={headers}", f"-DPython3_EXECUTABLE={sys.executable}", log=f"{label}-configure")
        run(command, "--build", destination, "--config", "Release", "--parallel", "4", log=f"{label}-build")
        shutil.copy2(dll, destination / "Release" / dll.name)
        if destination != install:
            (install / "Release").mkdir(parents=True, exist_ok=True)
            for artifact in (destination / "Release").iterdir():
                if artifact.suffix in (".dll", ".pyd", ".exe"):
                    shutil.copy2(artifact, install / "Release" / artifact.name)
        print(f"Built {label}", flush=True)
    print(json.dumps({"commit": PIN, "projects": len(projects), "capstone": "5.0.7"}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--retained", action="store_true", help="Also rebuild every retained native observer.")
    build(parser.parse_args().retained)
