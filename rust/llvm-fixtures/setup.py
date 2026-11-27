"""Download and verify the approved LLVM SDK into an isolated local build cache."""

import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import time
import urllib.request


ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / "target/llvm-native"
NAME = "clang+llvm-20.1.8-x86_64-pc-windows-msvc.tar.xz"
DIGEST = "f229769f11d6a6edc8ada599c0cda964b7dee6ab1a08c6cf9dd7f513e85b107f"
URL = "https://github.com/llvm/llvm-project/releases/download/llvmorg-20.1.8/clang%2Bllvm-20.1.8-x86_64-pc-windows-msvc.tar.xz"


def main():
    """Fetch, verify and extract the SDK, then persist actual tool/version evidence."""
    BUILD.mkdir(parents=True, exist_ok=True)
    archive = BUILD / NAME
    if not archive.exists():
        temporary = archive.with_suffix(".partial")
        request = urllib.request.Request(URL, headers={"User-Agent": "Ferriton-LLVM-migration"})
        with urllib.request.urlopen(request, timeout=45) as response, temporary.open("wb") as output:
            total, last = 0, time.monotonic()
            while chunk := response.read(1024 * 1024):
                output.write(chunk)
                total += len(chunk)
                if time.monotonic() - last > 10:
                    print(f"Downloaded {total // (1024 * 1024)} MiB", flush=True)
                    last = time.monotonic()
        temporary.replace(archive)
    with archive.open("rb") as source:
        actual = hashlib.file_digest(source, "sha256").hexdigest()
    if actual != DIGEST:
        raise RuntimeError("LLVM SDK digest mismatch; preserve the archive for diagnosis")
    sdk = BUILD / NAME.removesuffix(".tar.xz")
    stamp = BUILD / "sdk-extracted.json"
    if not stamp.exists():
        print("Extracting verified SDK", flush=True)
        with tarfile.open(archive) as package:
            package.extractall(BUILD, filter="data")
        required = [sdk / "bin/llvm-config.exe", sdk / "include/llvm/IR/Module.h", sdk / "lib/LLVMCore.lib"]
        if not all(path.is_file() for path in required):
            raise RuntimeError("The LLVM release does not contain the required full SDK")
        stamp.write_text(json.dumps({"sdk": str(sdk), "archive_sha256": actual}, indent=2) + "\n", encoding="utf-8")
    config = sdk / "bin/llvm-config.exe"
    receipt = {"archive": NAME, "url": URL, "sha256": actual, "sdk": str(sdk),
               "llvm_config": subprocess.check_output([str(config), "--version", "--build-mode", "--shared-mode", "--cxxflags"], text=True)}
    (ROOT / "rust/llvm-fixtures/downloads.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt), flush=True)


if __name__ == "__main__":
    main()
