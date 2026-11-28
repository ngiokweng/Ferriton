# Ferriton

Ferriton is a Rust library for ARM32, Thumb and AArch64 concrete and symbolic
execution. `ferriton` exposes all thirteen production cores through one dependency.

Build a relocatable source SDK from the repository:

```powershell
python rust/distribution/build_sdk.py
```

Extract `target/distribution/ferriton-0.1.0-sdk.zip` wherever you keep dependencies,
then add the extracted facade to your application's `Cargo.toml`:

```toml
[dependencies]
ferriton = { path = "../ferriton-0.1.0-sdk/rust/ferriton" }
```

The extracted SDK contains the cores' implementation sources, guest libc image,
generated register tables, licenses and the verified Capstone 5.0.7 source. It
needs neither the migration adapters nor the Triton checkout nor Python at run
time. Cargo downloads normal registry dependencies on first use. A C/C++ build
toolchain is required to build Capstone. Rust 1.97 or newer is required.

```rust
use ferriton::{Architecture, ArmContext, Instruction};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    let x0 = context.register("x0")?;
    context.write_register(&x0, &41u32.into(), false)?;
    // ADD X1, X0, #1
    let instruction = Rc::new(RefCell::new(Instruction::at(0x1000, &[1, 4, 0, 145])?));
    context.processing(&instruction)?;
    let x1 = context.register("x1")?;
    assert_eq!(context.read_register(&x1, false)?, 42u32.into());
    Ok(())
}
```

Run `cargo run --manifest-path rust/ferriton/Cargo.toml --example execute` inside
the SDK to exercise AArch64, ARM32 and Thumb. Verify an extracted installation
with `python rust/distribution/verify_sdk.py` in the source repository, after
Cargo dependencies have been fetched. It extracts outside the checkout, runs a
real SDK consumer and the shipped example, and checks Clippy. Add
`--all-features` when the native backend SDKs are configured to also build,
link and execute Z3, Bitwuzla and LLVM through the installed facade.
The receipt defaults to `target/distribution/sdk-installation.json`;
`--receipt <path>` selects a separate acceptance record without overwriting
historical migration receipts. `--target-dir <path>` selects the build cache.
The builder uses Cargo's online index by default; `build_sdk.py --offline` uses
an already populated Cargo index/cache while preserving the same dependency pins.
The verifier also accepts `--offline`; its default permits Cargo downloads on
a fresh machine. Both scripts require Python 3.11 or newer for build tooling.

Modules: `context`, `aarch64`, `arm32`, `cpu`, `values`, `operands`, `ast`,
`numeric`, `modes`, `variables`, `solver`, `synthesis`, `llvm` and `stubs`.
`ArmContext`, `Architecture`, `Instruction`, `AstContext`, `BasicBlock` and
`MemoryAccess` are also available at the crate root. Re-exports preserve the
cores' types, allowing callers to mix existing core imports with the facade.

Features `z3`, `bitwuzla` and `llvm` are independent and disabled by default.
They forward to the existing core implementations and require their native SDKs:
Z3 4.13.3, Bitwuzla 0.11.0 and LLVM 20.1.8 respectively. See the accompanying
`BACKENDS.md` for build variables and existing validation boundaries. Disabled
backends retain the cores' explicit unavailable-backend errors.

The SDK is a versioned source distribution for path dependencies; crates.io
publication is a separate release action. It does not provide the original
Python namespace or C++ ABI. The compatibility target remains ARM32/AArch64
Triton behavior within the documented safe ownership and ISA boundaries;
the SDK includes `COMPATIBILITY.md` with those limits. Current validation is
Windows x64 MSVC; other hosts require separate validation. See the repository's
platform workflow receipts for the hosts and feature combinations actually run.
