"""Restore the existing LLVM 20.1.8 SDK pin, preserving historical receipts."""

import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tarfile
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[3]


def main():
    spec = importlib.util.spec_from_file_location("retained_llvm_setup", ROOT / "rust/llvm-fixtures/setup.py")
    setup = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(setup)
    setup.BUILD.mkdir(parents=True, exist_ok=True)
    archive = setup.BUILD / setup.NAME
    if not archive.exists():
        temporary = archive.with_suffix(".partial")
        request = urllib.request.Request(setup.URL, headers={"User-Agent": "Ferriton-migration-audit-R11-R13"})
        with urllib.request.urlopen(request, timeout=45) as response, temporary.open("wb") as output:
            total, last = 0, time.monotonic()
            while chunk := response.read(1024 * 1024):
                output.write(chunk)
                total += len(chunk)
                if time.monotonic() - last > 10:
                    print(f"Downloaded {total // (1024 * 1024)} MiB", flush=True)
                    last = time.monotonic()
        temporary.replace(archive)
    with archive.open("rb") as stream:
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
    if actual != setup.DIGEST:
        raise RuntimeError("LLVM SDK hash does not match the retained pin")
    sdk = setup.BUILD / setup.NAME.removesuffix(".tar.xz")
    stamp = setup.BUILD / "sdk-extracted.json"
    if not stamp.exists():
        print("Extracting the verified LLVM SDK", flush=True)
        with tarfile.open(archive) as package:
            package.extractall(setup.BUILD, filter="data")
        required = [sdk / "bin/llvm-config.exe", sdk / "include/llvm/IR/Module.h", sdk / "lib/LLVMCore.lib", sdk / "lib/LLVM-C.lib", sdk / "bin/LLVM-C.dll"]
        if not all(path.is_file() for path in required):
            raise RuntimeError("LLVM SDK extraction is incomplete")
        stamp.write_text(json.dumps({"sdk": str(sdk), "archive_sha256": actual}, indent=2) + "\n", encoding="utf-8")
    config = sdk / "bin/llvm-config.exe"
    receipt = {"passed": True, "archive": setup.NAME, "url": setup.URL, "sha256": actual, "sdk": str(sdk),
               "llvm_config": subprocess.check_output([str(config), "--version", "--build-mode", "--shared-mode", "--cxxflags"], text=True)}
    (Path(__file__).parent / "llvm-sdk.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt, indent=2), flush=True)


if __name__ == "__main__":
    main()
