# Ferriton

Rust implementation of Triton's ARM32, Thumb and AArch64 execution and symbolic
engines. Use the [ferriton crate](rust/ferriton/README.md) for the public Rust API
and relocatable source SDK.

```powershell
python rust/distribution/build_sdk.py
cargo run -p ferriton --example execute
python rust/distribution/verify_sdk.py
```

The source SDK includes thirteen production cores and the aligned Capstone
sources. Optional Z3, Bitwuzla and LLVM backends remain disabled by default.
The build requires Rust 1.97+ and a C/C++ toolchain.

For production builds, tests and installation checks on a new host, run:

```text
python rust/migration-audit-r14-r15/platform/check.py
```

[CI](.github/workflows/rust-sdk.yml) covers Windows, Linux and macOS at Rust
1.97 and stable, with an additional Linux native-backend matrix. Its jobs must
actually pass before a new host is considered verified. Native dependencies
and loader configuration are described in [BACKENDS](rust/distribution/BACKENDS.md).

The [maintained contracts](rust/migration-audit-r14-r15/contracts.md) map the
original headers and caller tests to Rust capabilities, evidence and exclusions.
The [joint verifier](rust/migration-audit-r14-r15/verify.py) checks current local
acceptance receipts; add `--run` to reproduce the configured Windows milestone,
including all optional backends and an SDK installed outside the checkout.

See [migration audit](rust/MIGRATION_AUDIT.md) for the compatibility boundary,
[decisions](rust/DECISIONS.md) for scope, and [handoff](rust/HANDOFF.md) for the
latest verified state. The characterization adapters are development tools;
applications depend on `ferriton` and its binding-free cores.
