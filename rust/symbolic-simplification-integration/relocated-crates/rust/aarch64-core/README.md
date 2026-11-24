# ferriton-aarch64-core

Plain Rust library target for the existing verified `Aarch64Cpu` and its distinct
`Register` type. Its library path points directly to
[the implementation](../aarch64-unit/src/port.rs); it omits the generated PyO3
bindings and has no Python or original Triton runtime dependency. The existing
JSON disassembly/scenario interfaces and Capstone C dependency are retained.

```rust
use ferriton_aarch64_core::Aarch64Cpu;

fn main() -> Result<(), String> {
    let cpu = Aarch64Cpu::new();
    assert_eq!(cpu.register("x0")?.bit_size(), 64);
    Ok(())
}
```

The [both_cpus example](examples/both_cpus.rs) links this target with
`ferriton-arm32-core`, writes registers and decodes AArch64, ARM and Thumb:

```powershell
cargo run -p ferriton-aarch64-core --example both_cpus --release --locked
cargo test -p ferriton-aarch64-core --test both_cpus --locked
```

The five external consumer tests replay both retained CPU corpora and eight
native ARM32 recordings, and exercise architecture-specific register storage,
errors, wrapping memory, exclusive tags and interleaved decoder state. Existing
implementation unit tests continue to run in `aarch64-unit`.
See the [ADR-009 checkpoint](../cpu-integration/README.md).
