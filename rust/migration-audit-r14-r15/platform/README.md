# Platform build and installation contract

The default SDK requires Rust 1.97+, a C/C++ compiler for the included Capstone,
and Python 3.11+ for packaging and verification. Python and Triton are not runtime
dependencies of the Rust application. Install MSVC x64 Build Tools on Windows,
`build-essential` on Ubuntu, or Xcode Command Line Tools on macOS. Run Windows
commands in an x64 developer shell. No checkout-specific SDK paths are required.

From the repository root:

```text
python rust/migration-audit-r14-r15/platform/check.py
```

This runs fmt, check, Clippy with warnings denied, tests, Release builds, the ARM
execution example, and a source SDK installed outside the checkout. It selects
all thirteen production cores and the facade, leaving Python characterization
adapters out of the portable package contract. Cargo resolves dependencies
online; `--offline` uses an existing cache. Every Cargo build/test uses `--locked`.
The SDK builder keeps the same registry pins while pruning adapter dependencies.
Logs and a host/toolchain installation receipt go into `target/platform/`.
`--out DIRECTORY` preserves a separate receipt set; `--list` prints the exact plan.

Configure the native SDKs described in [BACKENDS](../../distribution/BACKENDS.md),
then add `--matrix` to execute all eight feature combinations. `--features z3`
checks one enabled configuration. Backend tests execute linked code, and the
all-feature installation check executes solver queries and LLVM conversion.
Linux loader paths use `LD_LIBRARY_PATH`; macOS uses `DYLD_LIBRARY_PATH`; Windows
uses `PATH`. Keep each SDK's required shared-library dependencies on those paths.

LLVM uses `LLVM-C.lib`/`LLVM-C.dll` on Windows. On Unix, the build script asks
`$LLVM_SYS_201_PREFIX/bin/llvm-config` (or `$FERRITON_LLVM_CONFIG`, or `llvm-config`
on `PATH`) for the actual shared library names and rejects incompatible LLVM
versions. It does not assume a Windows library name on Linux or macOS. A shared
LLVM 20.1 SDK is required; validation pins 20.1.8. Static-only SDKs are rejected.
Cross-compilation requires an llvm-config describing the target SDK and its
target libraries, rather than the host's default installation.

`test_llvm_build.py` compiles the actual build script and a small Rust
llvm-config fixture, then executes twelve branches: disabled/Windows selection,
Linux/macOS shared-library names, incompatible versions, static-only/empty
libraries, failed queries and missing config. The checked-in
[receipt](llvm-build-validation.json) binds those host-executed results to both
source hashes. This proves build-script dispatch and diagnostics; it does not
prove Unix library linking or loading. The platform runner reruns this check and
puts its fresh receipt under the selected output directory.

[The workflow](../../../.github/workflows/rust-sdk.yml) runs default SDK checks
on Windows x64 MSVC, Linux x64 and macOS ARM64, on both Rust 1.97 and stable.
An additional Linux job links and tests all eight backend combinations. Its
bootstrap uses the signed LLVM apt repository with an exact 20.1.8 package pin,
SHA256-checked Z3 4.13.3 and Bitwuzla 0.11.0 downloads, and Bitwuzla's own checked
dependency wraps. Jobs preserve logs, validation receipts and installed SDK
evidence as workflow artifacts. Push, pull request, manual and weekly runs keep
the matrix current; the workflow performs no package publication.

The SDK job uses each runner's default shell, including PowerShell on Windows.
Forcing Git Bash can put Git's `/usr/bin/link.exe` ahead of the MSVC linker and
break the standalone Rust build-script fixtures even after MSVC setup succeeds.
See the [CI follow-up](CI-FOLLOWUP.md) for the observed failures, fixes and
verification boundaries.

This Windows editing session has no installed Linux WSL distribution or macOS
runner. The workflow definition is a reproducible validation entry point; its
existence is not a successful Linux/macOS test result. Those hosts remain
unverified until matching workflow artifacts pass. Optional backend deployment
on macOS and clean Windows runners also remains unverified; local Windows backend
results do not establish that deployment contract.

Upstream references used to construct the setup:
[llvm-config](https://llvm.org/docs/CommandGuide/llvm-config.html),
[signed LLVM packages](https://apt.llvm.org/),
[Bitwuzla 0.11.0 configure flags](https://github.com/bitwuzla/bitwuzla/blob/0.11.0/configure.py),
[Z3 4.13.3 release](https://github.com/Z3Prover/z3/releases/tag/z3-4.13.3).
