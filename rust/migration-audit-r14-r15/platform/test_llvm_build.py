"""Execute the real LLVM build script with a portable llvm-config fixture."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
BUILD_SCRIPT = ROOT / "rust/llvm-core/build.rs"
FIXTURE = r'''
use std::{env, io::{self, Write}, process};

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if env::var_os("FIXTURE_QUERY_FAIL").is_some() {
        eprintln!("fixture cannot supply a shared LLVM library");
        process::exit(9);
    }
    match arguments.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--version"] => println!("{}", env::var("FIXTURE_VERSION").unwrap()),
        ["--libdir"] => println!("{}", env::var("FIXTURE_LIBDIR").unwrap()),
        ["--link-shared", "--libnames"] => println!("{}", env::var("FIXTURE_LIBRARIES").unwrap()),
        _ => {
            let _ = io::stderr().write_all(b"Unexpected llvm-config arguments");
            process::exit(8);
        }
    }
}
'''


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "target/migration-audit-r14-r15/platform")
    parser.add_argument("--receipt", type=Path,
                        default=Path(__file__).with_name("llvm-build-validation.json"))
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    args.receipt = args.receipt.resolve()
    started = time.time()
    receipt = {
        "schema": "ferriton-llvm-build-script-validation@1", "passed": False,
        "host": {"system": platform.system(), "machine": platform.machine()},
        "build_script": "rust/llvm-core/build.rs",
        "build_script_sha256": sha256(BUILD_SCRIPT.read_bytes()),
        "harness": Path(__file__).resolve().relative_to(ROOT).as_posix(),
        "harness_sha256": sha256(Path(__file__).read_bytes()),
        "fixture_sha256": sha256(FIXTURE.encode()),
        "proof_scope": "Host-executed build-script dispatch and error handling with a fake llvm-config",
        "actual_unix_link_or_loader_tested": False,
        "compilations": [], "cases": [],
    }
    environment = dict(os.environ)
    for name in ("CARGO_FEATURE_LLVM", "CARGO_CFG_TARGET_OS", "LLVM_SYS_201_PREFIX",
                 "FERRITON_LLVM_CONFIG", "FIXTURE_QUERY_FAIL", "FIXTURE_VERSION",
                 "FIXTURE_LIBDIR", "FIXTURE_LIBRARIES"):
        environment.pop(name, None)

    def run(command: list[str], env: dict[str, str]) -> dict:
        process = subprocess.run(command, env=env, cwd=ROOT, capture_output=True,
                                 text=True, encoding="utf-8", errors="replace")
        return {"command": command, "exit_code": process.returncode,
                "stdout": process.stdout, "stderr": process.stderr,
                "stdout_lines": len(process.stdout.splitlines()),
                "stderr_lines": len(process.stderr.splitlines())}

    try:
        receipt["rustc"] = run(["rustc", "-Vv"], environment)
        with tempfile.TemporaryDirectory(prefix="llvm-build-proof-", dir=args.out) as temporary:
            work = Path(temporary)
            suffix = ".exe" if os.name == "nt" else ""
            fixture_source = work / "llvm_config.rs"
            fixture_source.write_text(FIXTURE, encoding="utf-8", newline="\n")
            fixture = work / ("llvm-config" + suffix)
            executable = work / ("llvm-build" + suffix)
            for source, destination in [(BUILD_SCRIPT, executable), (fixture_source, fixture)]:
                result = run(["rustc", "--edition", "2024", str(source), "-o", str(destination)],
                             environment)
                receipt["compilations"].append(result)
                if result["exit_code"]:
                    raise RuntimeError(f"Fixture compilation failed: {result['stderr']}")
            library = work / "SDK with spaces" / "lib"
            prefix = work / "SDK with spaces"
            base = {**environment, "CARGO_FEATURE_LLVM": "1", "CARGO_CFG_TARGET_OS": "linux",
                    "FERRITON_LLVM_CONFIG": str(fixture), "FIXTURE_VERSION": "20.1.8",
                    "FIXTURE_LIBDIR": str(library), "FIXTURE_LIBRARIES": "libLLVM-20.so"}

            def case(name: str, changes: dict[str, str | None], expected: list[str],
                     error: str | None = None) -> None:
                selected = dict(base)
                for key, value in changes.items():
                    if value is None:
                        selected.pop(key, None)
                    else:
                        selected[key] = value
                result = run([str(executable)], selected)
                links = [line for line in result["stdout"].splitlines()
                         if line.startswith(("cargo:rustc-link-lib=", "cargo:rustc-link-search="))]
                matched = links == expected and ((result["exit_code"] == 0) if error is None
                                                 else result["exit_code"] != 0 and error in result["stderr"])
                receipt["cases"].append({"name": name, "environment_changes": changes,
                                          "expected_links": expected, "expected_error": error,
                                          "actual_links": links, "passed": matched, **result})

            search = f"cargo:rustc-link-search=native={library}"
            case("disabled-does-not-query-config",
                 {"CARGO_FEATURE_LLVM": None, "FIXTURE_QUERY_FAIL": "1"}, [])
            case("windows-sdk-keeps-c-import-library",
                 {"CARGO_CFG_TARGET_OS": "windows", "LLVM_SYS_201_PREFIX": str(prefix),
                  "FIXTURE_QUERY_FAIL": "1"}, [search, "cargo:rustc-link-lib=dylib=LLVM-C"])
            case("windows-system-sdk",
                 {"CARGO_CFG_TARGET_OS": "windows", "FIXTURE_QUERY_FAIL": "1"},
                 ["cargo:rustc-link-lib=dylib=LLVM-C"])
            case("linux-versioned-shared-library", {}, [search, "cargo:rustc-link-lib=dylib=LLVM-20"])
            case("linux-soname-library", {"FIXTURE_LIBRARIES": "libLLVM.so.20.1"},
                 [search, "cargo:rustc-link-lib=dylib=LLVM"])
            case("macos-shared-library", {"CARGO_CFG_TARGET_OS": "macos",
                                           "FIXTURE_LIBRARIES": "libLLVM.dylib"},
                 [search, "cargo:rustc-link-lib=dylib=LLVM"])
            case("macos-versioned-shared-library", {"CARGO_CFG_TARGET_OS": "macos",
                                                     "FIXTURE_LIBRARIES": "libLLVM.20.1.dylib"},
                 [search, "cargo:rustc-link-lib=dylib=LLVM.20.1"])
            case("rejects-incompatible-version", {"FIXTURE_VERSION": "21.1.8"}, [],
                 "LLVM 20.1 is required by the pinned bindings")
            case("rejects-static-only-config", {"FIXTURE_LIBRARIES": "libLLVM.a"}, [search],
                 "llvm-config returned an unsupported shared library: libLLVM.a")
            case("rejects-empty-shared-library-list", {"FIXTURE_LIBRARIES": ""}, [search],
                 "llvm-config returned no shared libraries")
            case("reports-query-failure", {"FIXTURE_QUERY_FAIL": "1"}, [],
                 "fixture cannot supply a shared LLVM library")
            case("reports-missing-config", {"FERRITON_LLVM_CONFIG": str(work / "absent-config")}, [],
                 "Set LLVM_SYS_201_PREFIX or FERRITON_LLVM_CONFIG to an LLVM 20.1 SDK")
            receipt["passed"] = all(item["passed"] for item in receipt["cases"])
    except Exception as error:
        receipt["error"] = str(error)
    finally:
        receipt["case_count"] = len(receipt["cases"])
        receipt["matched_cases"] = sum(item["passed"] for item in receipt["cases"])
        receipt["elapsed_seconds"] = time.time() - started
        args.receipt.parent.mkdir(parents=True, exist_ok=True)
        args.receipt.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: receipt[key] for key in ("passed", "matched_cases", "case_count")}))
    return 0 if receipt["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
