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

See [migration audit](rust/MIGRATION_AUDIT.md) for the compatibility boundary,
[decisions](rust/DECISIONS.md) for scope, and [handoff](rust/HANDOFF.md) for the
latest verified state. The characterization adapters are development tools;
applications depend on `ferriton` and its binding-free cores.
