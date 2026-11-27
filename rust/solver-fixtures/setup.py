"""Fetch isolated, pinned Solver build inputs without replacing retained oracles."""

import argparse
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import tarfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / "target" / "solver-native"
INITIAL_INPUTS = (
    ("z3-4.13.3-x64-win.zip", "https://github.com/Z3Prover/z3/releases/download/z3-4.13.3/z3-4.13.3-x64-win.zip"),
    ("bitwuzla-0.11.0.tar.gz", "https://codeload.github.com/bitwuzla/bitwuzla/tar.gz/refs/tags/0.11.0"),
)


PINS = {
    "z3-4.13.3-x64-win.zip": "014e313f5aa414c48f36620a32eced705002fdc8c840ed8a1b51f186f0da0348",
    "bitwuzla-0.11.0.tar.gz": "97d916f5d5fbc79a39ad3d3f95b4871de0fb20d001045289a414826873821d41",
    "Bitwuzla-Win64-x86_64-static.zip": "3a51850b4e055107e9eead3912c9ed7094a11eb6fcf041b0b19701f99b5e49a0",
    "w64devkit-x64-2.11.0.7z.exe": "54c2bb9962e8a30c8270e34c5efc3d5fee579f53087fa7d435b95fbba2af7b2b",
    "mingw-w64-x86_64-gmp-6.3.0-2-any.pkg.tar.zst": "8924433974c4add46cb46ea4f6ef283b5c5139d3f552375115b5580f855015cc",
    "mingw-w64-x86_64-mpfr-4.2.1-2-any.pkg.tar.zst": "27bde37ad759ebc46f9c6fd6f0deabd4432a60063545289fe5ead7936f9c26c9",
}
INPUTS = INITIAL_INPUTS + (
    ("Bitwuzla-Win64-x86_64-static.zip", "https://github.com/bitwuzla/bitwuzla/releases/download/0.11.0/Bitwuzla-Win64-x86_64-static.zip"),
    ("w64devkit-x64-2.11.0.7z.exe", "https://github.com/skeeto/w64devkit/releases/download/v2.11.0/w64devkit-x64-2.11.0.7z.exe"),
) + tuple((name, "https://repo.msys2.org/mingw/mingw64/" + name) for name in PINS if name.endswith(".zst"))


def command(*args):
    """Run one checked build command with native output retained in the setup log."""
    subprocess.run([str(a) for a in args], cwd=ROOT, check=True)


def msvc_environment():
    """Import MSVC once, preserving the caller's unrelated process environment."""
    vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    install = subprocess.check_output([str(vswhere), "-latest", "-products", "*", "-property", "installationPath"], text=True).strip()
    batch = Path(install) / "VC/Auxiliary/Build/vcvars64.bat"
    # cmd needs its own outer quotes; list2cmdline would escape the batch-path quotes.
    raw = subprocess.check_output(f'cmd.exe /d /s /c ""{batch}" >nul && set"', text=True)
    for line in raw.splitlines():
        if "=" in line and not line.startswith("="):
            key,value=line.split("=",1)
            os.environ[key]=value
    return Path(install)


def native_build():
    """Relink official GNU objects into a C ABI DLL and build the separate pinned oracle."""
    if sys.version_info[:2] != (3,12):
        raise RuntimeError("Use py -3.12 for this pinned Windows oracle build")
    installation = msvc_environment()
    venv = BUILD / "venv"
    python = venv / "Scripts/python.exe"
    if not python.exists(): command(sys.executable,"-m","venv",venv)
    # Existing UV environments may omit pip; ensurepip also supports a clean Python install.
    command(python,"-m","ensurepip")
    command(python,"-m","pip","install","libclang==18.1.1","zstandard==0.25.0")
    sevenzip = shutil.which("7z") or str(Path(os.environ["ProgramFiles"]) / "7-Zip/7z.exe")
    if not Path(sevenzip).is_file(): raise RuntimeError("Install 7-Zip to extract the pinned w64devkit archive")
    if not (BUILD / "w64devkit/bin/g++.exe").exists(): command(sevenzip,"x",BUILD / "w64devkit-x64-2.11.0.7z.exe",f"-o{BUILD}","-y")
    for name in PINS:
        if name.endswith(".zst"):
            script="import io,tarfile,zstandard,sys; p=zstandard.ZstdDecompressor().stream_reader(open(sys.argv[1],'rb')); tarfile.open(fileobj=p,mode='r|').extractall(sys.argv[2],filter='data')"
            command(python,"-c",script,BUILD / name,BUILD / "math")
    shared = BUILD / "bitwuzla-shared"
    shared.mkdir(exist_ok=True)
    command(BUILD / "w64devkit/bin/g++.exe", "-shared", "-o", shared / "bitwuzla.dll", "-Wl,--whole-archive", BUILD / "Bitwuzla-Win64-x86_64-static/lib/libbitwuzla.a", "-Wl,--no-whole-archive", "-L" + str(BUILD / "math/mingw64/lib"), "-static", "-lmpfr", "-lgmp", "-lpsapi", "-lws2_32", "-Wl,--export-all-symbols", "-Wl,--output-def=" + str(shared / "bitwuzla.def"), "-Wl,--out-implib=" + str(shared / "libbitwuzla.dll.a"))
    exports = re.findall(r"^\s*(bitwuzla_\w+)\s+@",(shared / "bitwuzla.def").read_text(), re.M)
    if len(exports) < 180: raise RuntimeError("Bitwuzla C export list is incomplete")
    definition = shared / "bitwuzla-c.def"
    definition.write_text("LIBRARY bitwuzla.dll\nEXPORTS\n" + "\n".join(exports) + "\n")
    command("lib.exe","/nologo","/machine:x64", "/def:" + str(definition), "/out:" + str(shared / "bitwuzla.lib"))
    pkg = shared / "pkgconfig"
    pkg.mkdir(exist_ok=True)
    (pkg / "bitwuzla.pc").write_text(f"prefix={shared.as_posix()}\nlibdir=${{prefix}}\nincludedir={(BUILD / 'Bitwuzla-Win64-x86_64-static/include').as_posix()}\nName: bitwuzla\nDescription: pinned Bitwuzla C ABI\nVersion: 0.11.0\nLibs: -L${{libdir}} -lbitwuzla\nCflags: -I${{includedir}}\n")
    cmake = installation / "Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe"
    source = ROOT / "rust/oracle-native/triton-pinned"
    revision = subprocess.check_output(["git","-C",str(source),"rev-parse","HEAD"],text=True).strip()
    if revision != "0ff0315021c416995e169334b25eb84f818caaeb": raise RuntimeError("Native source pin changed")
    include = ROOT / "rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include"
    capstone = ROOT / "rust/context-lea-planning/native-build/logs/capstone.lib"
    if not capstone.exists(): raise RuntimeError("Prepare the repository's pinned Capstone 5.0.7 oracle dependency first")
    z3 = BUILD / "z3-4.13.3-x64-win"
    configure = [cmake,"-S",source,"-B",BUILD / "triton-z3","-G","Visual Studio 18 2026", "-DZ3_INTERFACE=ON","-DBITWUZLA_INTERFACE=ON","-DLLVM_INTERFACE=OFF","-DBOOST_INTERFACE=OFF","-DBUILD_EXAMPLES=OFF","-DPYTHON_BINDINGS=ON",f"-DPYTHON_EXECUTABLE={sys.executable}",f"-DCAPSTONE_INCLUDE_DIRS={include}",f"-DCAPSTONE_LIBRARIES={capstone}",f"-DZ3_INCLUDE_DIRS={z3 / 'include'}",f"-DZ3_LIBRARIES={z3 / 'bin/libz3.lib'}",f"-DBITWUZLA_INCLUDE_DIRS={BUILD / 'Bitwuzla-Win64-x86_64-static/include'}",f"-DBITWUZLA_LIBRARIES={shared / 'bitwuzla.lib'}"]
    command(*configure)
    command(cmake,"--build",BUILD / "triton-z3","--config","Release","--target","python-triton")
    command(cmake,"-S",ROOT / "rust/solver-fixtures/native","-B",BUILD / "probe","-G","Visual Studio 18 2026",
            f"-DTRITON_SOURCE={source}",f"-DTRITON_BUILD={BUILD / 'triton-z3'}",f"-DCAPSTONE_INCLUDE={include}",
            f"-DZ3_INCLUDE={z3 / 'include'}",f"-DBITWUZLA_INCLUDE={BUILD / 'Bitwuzla-Win64-x86_64-static/include'}")
    command(cmake,"--build",BUILD / "probe","--config","Release")
    environment=dict(os.environ)
    environment["PATH"]=os.pathsep.join(map(str,(BUILD / "triton-z3/src/libtriton/Release",shared,z3 / "bin",ROOT / "rust/oracle-native")))+os.pathsep+environment["PATH"]
    observations=[]
    for _ in range(3):
        raw=subprocess.check_output([str(BUILD / "probe/Release/resource_probe.exe")],env=environment,text=True)
        # std::quoted escapes quotes but preserves an error's newline; write strict JSON below.
        value=json.loads(raw,strict=False)
        assert all(row[0]==0 and row[1]==2 and row[2]>0 for row in value[:2]),value
        assert value[0][3:5]==[0,3] and value[1][3:5]==[1,1],value
        assert value[2][0]=="123" and value[2][1].endswith("invalid term\n"),value
        observations.append(value)
    fixtures=ROOT / "rust/solver-fixtures"
    (fixtures / "resource-probe.json").write_text(json.dumps(dict(runs=observations,timing_is_measured=True),indent=2)+"\n",encoding="utf-8")
    observed=json.loads(subprocess.check_output([str(BUILD / "probe/Release/solver_probe.exe")],env=environment,text=True))
    retained=(fixtures / "native-probe.json").read_bytes()
    assert observed==json.loads(retained.decode("utf-16" if retained.startswith(b"\xff\xfe") else "utf-8-sig")),observed
    files=[BUILD / "triton-z3/src/libtriton/Release" / name for name in ("triton.pyd","triton.dll")]
    files += [z3 / "bin/libz3.dll",z3 / "include/z3.h",shared / "bitwuzla.dll",BUILD / "Bitwuzla-Win64-x86_64-static/include/bitwuzla/c/bitwuzla.h",BUILD / "probe/Release/solver_probe.exe",BUILD / "probe/Release/resource_probe.exe"]
    receipt=dict(passed=True,revision=revision,python=sys.version,features=dict(z3=True,bitwuzla=True,llvm=False),native_probe_reproduced=True,
                 files={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in files})
    (ROOT / "rust/solver-integration/native-build.json").write_text(json.dumps(receipt,indent=2)+"\n",encoding="utf-8")


def fetch(item):
    """Cache one versioned archive, unpack it and return its source/hash receipt."""
    name, url = item
    archive = BUILD / name
    if not archive.exists():
        request = urllib.request.Request(url, headers={"User-Agent": "Ferriton-Solver-migration"})
        with urllib.request.urlopen(request, timeout=120) as response:
            archive.write_bytes(response.read())
    actual = hashlib.sha256(archive.read_bytes()).hexdigest()
    if actual != PINS[name]: raise RuntimeError("Archive hash mismatch: " + name)
    extracted = BUILD / name.removesuffix(".tar.gz").removesuffix(".zip")
    if not extracted.exists():
        if name.endswith(".zip"):
            with zipfile.ZipFile(archive) as package:
                package.extractall(BUILD)
        elif name.endswith(".tar.gz"):
            with tarfile.open(archive) as package:
                package.extractall(BUILD, filter="data")
    return {"name": name, "url": url, "sha256": hashlib.sha256(archive.read_bytes()).hexdigest()}


def main():
    """Prepare the local cache and persist an input provenance receipt."""
    parser=argparse.ArgumentParser()
    parser.add_argument("--build",action="store_true")
    args=parser.parse_args()
    BUILD.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=2) as pool:
        receipts = list(pool.map(fetch, INPUTS))
    output = ROOT / "rust" / "solver-fixtures" / "downloads.json"
    output.write_text(json.dumps(receipts, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipts, indent=2))
    if args.build: native_build()


if __name__ == "__main__":
    main()
