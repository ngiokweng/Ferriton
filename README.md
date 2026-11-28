# Ferriton

[繁體中文](README.zh-MO.md)

Ferriton is a Rust library for ARM32, Thumb and AArch64 program analysis. It
combines concrete instruction execution, taint propagation, symbolic expressions,
symbolic memory, path constraints and optional solver and LLVM backends.

Ferriton has its own Rust API and does not provide Triton's Python namespace or
C++ ABI.

## Getting started

Use this checkout as a Cargo path dependency:

```toml
[dependencies]
ferriton = { path = "../Ferriton" }
```

```rust
use ferriton::{Architecture, ArmContext, ExecutionFault, Instruction};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    let x0 = context.register("x0")?;
    context.write_register(&x0, &41u32.into(), false)?;
    let instruction = Rc::new(RefCell::new(Instruction::at(
        0x1000, &0x91000401u32.to_le_bytes(), // ADD X1, X0, #1
    )?));
    assert_eq!(context.processing(&instruction)?, ExecutionFault::NoFault);
    let x1 = context.register("x1")?;
    assert_eq!(context.read_register(&x1, false)?, 42u32.into());
    Ok(())
}
```

Rust 1.97 or newer and a C/C++ compiler are required. Default builds include
Capstone and do not require Python, Triton, Z3, Bitwuzla or LLVM at runtime.

## Examples

```text
cargo run --example execute
cargo run --example taint_flow
cargo run --example concolic_replay
cargo run --example custom_ir
cargo run --example export_trace
```

The `ferriton` crate exposes `context`, `aarch64`, `arm32`, `cpu`, `values`,
`operands`, `ast`, `numeric`, `modes`, `variables`, `solver`, `synthesis`, `llvm`
and `stubs`. Common types are also re-exported from the crate root.

## Optional backends

The independent Cargo features `z3`, `bitwuzla` and `llvm` are disabled by default.
Each requires its native development libraries. See [backend setup](docs/backends.md)
before enabling them. Unavailable backends return explicit errors.

On Windows x64 and Ubuntu 24.04 x64, install and use the pinned SDKs with:

```text
python scripts/native.py install
python scripts/native.py doctor
python scripts/native.py run -- cargo test --workspace --all-features
```

SDKs, downloads and native build tools live in the ignored `.native/<host>/`
directory and survive `cargo clean`. `run` configures both build and library
loader paths for its subprocess; it also discovers Windows C++ Build Tools.

## Development

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
```

The workspace contains the public crate here and focused implementation crates
under [`crates/`](crates/README.md). Tests exercise Ferriton's functionality and
do not invoke Triton, replay migration corpora or require migration tooling.
See [testing](docs/testing.md) for backend checks and the test policy.

Create a standalone source distribution with `python scripts/package.py`.
Add `--verify` to build and run it from a temporary directory outside the checkout.
Python 3.12+ is only needed for source packaging and the optional SDK manager.

## Thanks

Ferriton builds on [Triton](https://github.com/JonathanSalwan/Triton), whose dynamic
binary analysis framework and design it ports to Rust. The migration used
[rust-anything](https://github.com/erkamyaman/rust-anything).

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE) for attribution. Vendored
Capstone sources retain their own licenses under `vendor/`.
