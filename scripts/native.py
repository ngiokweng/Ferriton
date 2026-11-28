"""Install, diagnose and use Ferriton's optional native SDKs (Python 3.12+)."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PINS = tomllib.loads(Path(__file__).with_name("native_deps.toml").read_text("utf-8"))
BACKENDS = ("z3", "bitwuzla", "llvm")


def host_name() -> str:
    machine = platform.machine().lower()
    if machine not in {"amd64", "x86_64"} or platform.system() not in {"Windows", "Linux"}:
        raise RuntimeError("Managed SDKs support Windows x64 and Ubuntu 24.04 x64. "
                           "Other hosts can configure the libraries manually (docs/backends.md).")
    return f"{platform.system().lower()}-x86_64"


def sha256(path: Path) -> str:
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def fetch(name: str, cache: Path, offline: bool = False) -> Path:
    pin = PINS["assets"][name]
    cache.mkdir(parents=True, exist_ok=True)
    archive = cache / pin["file"]
    if not archive.is_file():
        if offline:
            raise RuntimeError(f"Offline cache is missing {archive}")
        print(f"Downloading {pin['file']}", file=sys.stderr, flush=True)
        temporary = archive.with_name(archive.name + ".part")
        try:
            request = urllib.request.Request(pin["url"], headers={"User-Agent": "Ferriton-native"})
            with urllib.request.urlopen(request, timeout=120) as response, temporary.open("wb") as out:
                shutil.copyfileobj(response, out)
            if sha256(temporary) != pin["sha256"]:
                raise RuntimeError(f"SHA-256 mismatch: {pin['file']}")
            temporary.replace(archive)
        finally:
            temporary.unlink(missing_ok=True)
    if sha256(archive) != pin["sha256"]:
        raise RuntimeError(f"SHA-256 mismatch: {archive}; remove the corrupt cache file and retry")
    return archive


def unpack(archive: Path, destination: Path) -> None:
    destination.mkdir(parents=True, exist_ok=True)
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as bundle:
            for entry in bundle.infolist():
                if not (destination / entry.filename).resolve().is_relative_to(destination.resolve()):
                    raise RuntimeError(f"Unsafe archive member: {entry.filename}")
            bundle.extractall(destination)
    else:
        with tarfile.open(archive) as bundle:
            bundle.extractall(destination, filter="data")


def executable_command(arguments: list[str | Path], env: dict[str, str]) -> list[str]:
    # On Windows CreateProcess does not search the supplied environment's PATH.
    # Resolve tools after vcvars/SDK activation, before starting the subprocess.
    arguments = [str(arg) for arg in arguments]
    executable = shutil.which(arguments[0], path=env.get("PATH"))
    if not executable:
        raise RuntimeError(f"Executable not found in configured PATH: {arguments[0]}")
    return [executable, *arguments[1:]]


def command(arguments: list[str | Path], env: dict[str, str] | None = None) -> None:
    environment = dict(os.environ) if env is None else env
    subprocess.run(executable_command(arguments, environment), check=True, env=environment)


def msvc_environment(environment: dict[str, str], required: bool = True) -> dict[str, str]:
    """Discover Build Tools for this subprocess; never modify global settings."""
    if os.name != "nt" or (shutil.which("cl.exe", path=environment.get("PATH"))
                            and shutil.which("lib.exe", path=environment.get("PATH"))):
        return environment.copy()
    vswhere = Path(environment.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / (
        "Microsoft Visual Studio/Installer/vswhere.exe")
    if not vswhere.is_file():
        if not required:
            return environment.copy()
        raise RuntimeError("Install Visual Studio C++ Build Tools or run in an x64 developer shell")
    installation = subprocess.check_output([
        str(vswhere), "-latest", "-products", "*", "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath",
    ], text=True, env=environment).strip()
    vcvars = Path(installation) / "VC/Auxiliary/Build/vcvars64.bat"
    if not installation or not vcvars.is_file():
        if not required:
            return environment.copy()
        raise RuntimeError("Visual Studio C++ x64 Build Tools were not found")
    output = subprocess.check_output(f'cmd.exe /d /s /c ""{vcvars}" >nul && set"',
                                     text=True, env=environment)
    result = environment.copy()
    for line in output.splitlines():
        key, separator, value = line.partition("=")
        if separator and key:
            # Windows environment keys are case insensitive, Python dicts are not.
            for old in list(result):
                if old.upper() == key.upper():
                    del result[old]
            result[key.upper()] = value
    return result


def seven_zip() -> str:
    executable = shutil.which("7z") or shutil.which("7za")
    if executable:
        return executable
    candidate = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "7-Zip/7z.exe"
    if candidate.is_file():
        return str(candidate)
    raise RuntimeError("Install 7-Zip to unpack the Windows Bitwuzla build dependencies")


def install_bitwuzla(root: Path, offline: bool, rebuild: bool) -> None:
    sdk = root / "bitwuzla"
    if not rebuild and all((sdk / p).is_file() for p in (
            "bin/bitwuzla.dll", "lib/bitwuzla.lib", "include/bitwuzla/c/bitwuzla.h")):
        return
    build = root / "build"
    cache = root / "downloads"
    # Retain complete upstream inputs, including their notices, in build/.
    static = build / "Bitwuzla-Win64-x86_64-static"
    archive = fetch("bitwuzla_windows", cache, offline)
    if not (static / "lib/libbitwuzla.a").is_file():
        unpack(archive, build)
    gxx = build / "w64devkit/bin/g++.exe"
    archive = fetch("w64devkit", cache, offline)
    if not gxx.is_file():
        command([seven_zip(), "x", "-y", f"-o{build}", archive])
    # Refresh these small inputs on every build so a changed archive pin cannot
    # silently reuse an older extracted static library from a previous install.
    for asset in ("gmp", "mpfr"):
        archive = fetch(asset, cache, offline)
        with tempfile.TemporaryDirectory(prefix=".extract-", dir=root) as temporary:
            command([seven_zip(), "x", "-y", f"-o{temporary}", archive])
            unpack(Path(temporary) / archive.stem, build / "math")
    environment = msvc_environment(dict(os.environ))
    with tempfile.TemporaryDirectory(prefix=".bitwuzla-", dir=root) as temporary:
        stage = Path(temporary)
        command([gxx, "-shared", "-o", stage / "bitwuzla.dll", "-Wl,--whole-archive",
                 static / "lib/libbitwuzla.a", "-Wl,--no-whole-archive",
                 f"-L{build / 'math/mingw64/lib'}", "-static", "-lmpfr", "-lgmp",
                 "-lpsapi", "-lws2_32", "-Wl,--export-all-symbols",
                 f"-Wl,--output-def={stage / 'bitwuzla.def'}"], env=environment)
        exports = re.findall(r"^\s*(bitwuzla_\w+)\s+@", (stage / "bitwuzla.def").read_text(), re.M)
        if len(exports) < 180:
            raise RuntimeError("Bitwuzla DLL is missing the expected C API exports")
        definition = stage / "bitwuzla-c.def"
        definition.write_text("LIBRARY bitwuzla.dll\nEXPORTS\n" + "\n".join(exports) + "\n")
        command(["lib.exe", "/nologo", "/machine:x64", f"/def:{definition}",
                 f"/out:{stage / 'bitwuzla.lib'}"], env=environment)
        for folder in ("bin", "lib"):
            (sdk / folder).mkdir(parents=True, exist_ok=True)
        shutil.copytree(static / "include", sdk / "include", dirs_exist_ok=True)
        for filename in ("COPYING", "AUTHORS"):
            shutil.copy2(static / filename, sdk / filename)
        shutil.copy2(stage / "bitwuzla.dll", sdk / "bin/bitwuzla.dll")
        shutil.copy2(stage / "bitwuzla.lib", sdk / "lib/bitwuzla.lib")


def install_windows(root: Path, backends: list[str], offline: bool, rebuild: bool) -> None:
    # z3-sys uses bindgen: the managed LLVM SDK also supplies libclang for Z3.
    dependencies = set(backends) | ({"llvm"} if "z3" in backends else set())
    for name, asset, extracted in (
        ("z3", "z3_windows", "z3-4.13.3-x64-win"),
        ("llvm", "llvm_windows", "clang+llvm-20.1.8-x86_64-pc-windows-msvc"),
    ):
        if name in dependencies and not (root / name).exists():
            archive = fetch(asset, root / "downloads", offline)
            with tempfile.TemporaryDirectory(prefix=".install-", dir=root) as temporary:
                unpack(archive, Path(temporary))
                shutil.move(str(Path(temporary) / extracted), root / name)
    if "bitwuzla" in backends:
        install_bitwuzla(root, offline, rebuild)
    if "llvm" in dependencies:
        shutil.copy2(Path(__file__).with_name("licenses") / "LLVM.txt", root / "llvm/LICENSE.TXT")


def sdk_environment(root: Path, backends: list[str], base: dict[str, str],
                    windows: bool | None = None) -> dict[str, str]:
    """Use only managed SDK locations for the requested backends."""
    windows = os.name == "nt" if windows is None else windows
    environment = base.copy()
    variables = {"FERRITON_NATIVE_ROOT": str(root)}
    library_directories: list[Path] = []
    required: list[Path] = []
    if "z3" in backends:
        z3 = root / "z3"
        variables.update(Z3_LIBRARY_PATH_OVERRIDE=str(z3 / "bin"),
                         Z3_SYS_Z3_HEADER=str(z3 / "include/z3.h"),
                         Z3_SYS_Z3_VERSION=PINS["versions"]["z3"], Z3_NO_PKG_CONFIG="1")
        required += [z3 / "include/z3.h", z3 / ("bin/libz3.dll" if windows else "bin/libz3.so")]
        if windows:
            required.append(z3 / "bin/libz3.lib")
        library_directories.append(z3 / "bin")
    if "bitwuzla" in backends:
        bitwuzla = root / "bitwuzla"
        variables.update(BITWUZLA_LIB_DIR=str(bitwuzla / "lib"),
                         BITWUZLA_INCLUDE_DIR=str(bitwuzla / "include"))
        required += [bitwuzla / "include/bitwuzla/c/bitwuzla.h",
                     bitwuzla / ("bin/bitwuzla.dll" if windows else "lib/libbitwuzla.so")]
        if windows:
            required.append(bitwuzla / "lib/bitwuzla.lib")
        library_directories.append(bitwuzla / ("bin" if windows else "lib"))
    if "llvm" in backends or "z3" in backends:
        llvm = root / "llvm"
        clang_directory = llvm / ("bin" if windows else "lib")
        variables["LIBCLANG_PATH"] = str(clang_directory)
        required.append(clang_directory / ("libclang.dll" if windows else "libclang.so"))
        library_directories.append(clang_directory)
        if "llvm" in backends:
            variables["LLVM_SYS_201_PREFIX"] = str(llvm)
            if windows:
                required += [llvm / "lib/LLVM-C.lib", llvm / "bin/LLVM-C.dll"]
            else:
                variables["FERRITON_LLVM_CONFIG"] = str(llvm / "bin/llvm-config")
                required.append(llvm / "bin/llvm-config")
    missing = [str(path) for path in required if not path.is_file()]
    if missing:
        raise RuntimeError("Incomplete SDK installation; run scripts/native.py install. "
                           "Remove an incomplete SDK directory before reinstalling it. Missing:\n  "
                           + "\n  ".join(missing))
    separator = ";" if windows else ":"
    loader = "PATH" if windows else "LD_LIBRARY_PATH"
    entries = [*(str(p) for p in library_directories), *base.get(loader, "").split(separator)]
    seen = set()
    paths = []
    for entry in entries:
        key = entry.casefold() if windows else entry
        if entry and key not in seen:
            paths.append(entry)
            seen.add(key)
    variables[loader] = separator.join(paths)
    if not windows and "llvm" in backends:
        variables["PATH"] = str(root / "llvm/bin") + ":" + base.get("PATH", "")
    environment.update(variables)
    return environment


PROBE = r'''
import ctypes as c, json, os, pathlib, subprocess, sys
root = pathlib.Path(os.environ["FERRITON_NATIVE_ROOT"])
backends = json.loads(sys.argv[1])
handles = []
if os.name == "nt":
    for directory in (root / name / "bin" for name in ("z3", "bitwuzla", "llvm")):
        if directory.is_dir():
            handles.append(os.add_dll_directory(str(directory)))
versions = {}
if "z3" in backends:
    lib = c.CDLL(str(root / "z3/bin" / ("libz3.dll" if os.name == "nt" else "libz3.so")))
    values = [c.c_uint() for _ in range(4)]
    lib.Z3_get_version.argtypes = [c.POINTER(c.c_uint)] * 4
    lib.Z3_get_version.restype = None
    lib.Z3_get_version(*(c.byref(value) for value in values))
    versions["z3"] = ".".join(str(value.value) for value in values[:3])
if "bitwuzla" in backends:
    lib = c.CDLL(str(root / "bitwuzla" / ("bin/bitwuzla.dll" if os.name == "nt" else "lib/libbitwuzla.so")))
    lib.bitwuzla_version.restype = c.c_char_p
    versions["bitwuzla"] = lib.bitwuzla_version().decode()
if "llvm" in backends:
    if os.name == "nt":
        library = root / "llvm/bin/LLVM-C.dll"
    else:
        files = subprocess.check_output([str(root / "llvm/bin/llvm-config"), "--link-shared", "--libfiles"], text=True)
        library = files.split()[0]
    lib = c.CDLL(str(library))
    values = [c.c_uint() for _ in range(3)]
    lib.LLVMGetVersion.argtypes = [c.POINTER(c.c_uint)] * 3
    lib.LLVMGetVersion.restype = None
    lib.LLVMGetVersion(*(c.byref(value) for value in values))
    versions["llvm"] = ".".join(str(value.value) for value in values)
if "llvm" in backends or "z3" in backends:
    c.CDLL(str(pathlib.Path(os.environ["LIBCLANG_PATH"]) / ("libclang.dll" if os.name == "nt" else "libclang.so")))
print(json.dumps(versions))
'''


def doctor(root: Path, backends: list[str]) -> None:
    environment = sdk_environment(root, backends, dict(os.environ))
    result = subprocess.run([sys.executable, "-c", PROBE, json.dumps(backends)],
                            env=environment, text=True, capture_output=True)
    if result.returncode:
        raise RuntimeError(f"SDK loader check failed ({result.returncode}):\n{result.stderr}")
    versions = json.loads(result.stdout)
    for backend in backends:
        expected = PINS["versions"][backend]
        if versions.get(backend) != expected:
            raise RuntimeError(f"{backend}: expected {expected}, loaded {versions.get(backend)}")
        print(f"{backend}: {expected} loaded from {root / backend}")
    if "z3" in backends or "llvm" in backends:
        print(f"libclang: loaded from {environment['LIBCLANG_PATH']}")


def shell_assignments(variables: dict[str, str], shell: str) -> str:
    lines = []
    for name, value in variables.items():
        if shell == "powershell":
            lines.append(f"$env:{name} = '" + value.replace("'", "''") + "'")
        elif shell == "sh":
            lines.append(f"export {name}={shlex.quote(value)}")
        else:
            if "\n" in value or "\r" in value:
                raise RuntimeError("GitHub environment output cannot contain newlines")
            lines.append(f"{name}={value}")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    if sys.version_info < (3, 12):
        parser.error("Python 3.12+ is required by the SDK installer")
    commands = parser.add_subparsers(dest="operation", required=True)
    for name in ("install", "doctor", "env", "run"):
        sub = commands.add_parser(name)
        sub.add_argument("--root", type=Path, help="SDK directory (or FERRITON_NATIVE_ROOT)")
        sub.add_argument("--backends", nargs="+", choices=BACKENDS, default=list(BACKENDS))
        if name == "install":
            sub.add_argument("--offline", action="store_true", help="Windows: use cached archives only")
            sub.add_argument("--rebuild-bitwuzla", action="store_true")
        elif name == "env":
            sub.add_argument("--shell", choices=("powershell", "sh", "github"), required=True)
        elif name == "run":
            sub.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    try:
        host = host_name()
        root = (args.root or Path(os.environ.get("FERRITON_NATIVE_ROOT", ROOT / ".native" / host))).resolve()
        if args.operation == "install":
            root.mkdir(parents=True, exist_ok=True)
            if os.name == "nt":
                install_windows(root, args.backends, args.offline, args.rebuild_bitwuzla)
            else:
                if args.offline or args.rebuild_bitwuzla or set(args.backends) != set(BACKENDS):
                    raise RuntimeError("Ubuntu installation prepares all backends; omit Windows-only flags")
                command(["bash", ROOT / "scripts/bootstrap-linux.sh", root])
            doctor(root, args.backends)
        elif args.operation == "doctor":
            doctor(root, args.backends)
        else:
            environment = sdk_environment(root, args.backends, dict(os.environ))
            if args.operation == "env":
                variables = {key: value for key, value in environment.items() if os.environ.get(key) != value}
                print(shell_assignments(variables, args.shell))
            else:
                arguments = args.command[1:] if args.command[:1] == ["--"] else args.command
                if not arguments:
                    parser.error("run requires a command after --")
                # Executing a deployed binary needs its DLLs, not a compiler.
                environment = msvc_environment(environment, required=False)
                # vcvars can change PATH; prepend the SDK loader directories again.
                environment = sdk_environment(root, args.backends, environment)
                return subprocess.run(executable_command(arguments, environment), env=environment).returncode
    except (OSError, RuntimeError, subprocess.CalledProcessError, ValueError) as error:
        print(f"native: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
