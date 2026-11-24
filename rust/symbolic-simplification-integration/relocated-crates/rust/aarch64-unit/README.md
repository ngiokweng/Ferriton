# ferriton-aarch64

Rust library for Triton's AArch64 concrete CPU state, register metadata/aliases, exclusive-memory tags, and disassembly. The original Triton checkout remains the oracle; this crate does not modify it.

The Rust API is re-exported at the crate root:

```rust
use ferriton_aarch64::{Aarch64Cpu, Register};

let mut cpu = Aarch64Cpu::new();
let x0: Register = cpu.register("x0")?;
let decoded = cpu.disassemble(&[0x20, 0x00, 0x40, 0xf9], Some(0x1000))?;
```

`Register` exposes Triton IDs, names, parent links, widths, mutability, and overlap checks. `Aarch64Cpu` exposes concrete register/memory access, metadata enumeration, reset/clear behavior, exclusive tags, and instruction decoding. `disassemble` returns a JSON value containing Triton-compatible instruction and operand metadata.

The `port::scenario` entry is also used by the temporary PyO3 bridge to run rust-anything's source-vs-Rust differential harness. Its fixtures and generated data are retained so the comparison can be repeated.

## Characterization and verification

The oracle is the local Triton build pinned in `../source-lock.json` (source commit and build identity documented in `../research/oracle-and-capstone.md`). `record_inputs.py` records:

- all 997 AArch64 register rows, queried and individually read/written;
- all 2,087 instruction encodings in Triton's AArch64 Unicorn test fixture;
- 5,000 deterministic random 32-bit words, including invalid and special encodings;
- register aliases, callbacks/reset, exclusive tags, valid and invalid memory widths, malformed hex, and decoding errors.

All 201 recorded scenarios match, and seven Rust unit tests pass. The latest `rust-anything bench` run measured 718 µs per scenario in Triton and 488 µs in Rust, a 1.47× speedup. The Rust and reference builds use Capstone 5.0.6 and 5.0.7 respectively, so decoder equivalence is verified for the recorded inputs.

`rust-anything gate` passes. `size_sources` in `rust-anything.json` points to `aarch64Cpu.cpp` and `aarch64Specifications.cpp` in the sibling Triton checkout. The gate reads those files and compares 1,121 lines of Rust with 2,897 lines of C++ (0.4×). The Python adapter provides the reference behavior for the recorded scenarios.

Run the gate from the Ferriton root using the sibling `rust-anything` checkout that supports `size_sources`.

```powershell
cargo run --locked --manifest-path ../rust-anything/Cargo.toml -- gate rust/aarch64-unit
```

## Shared-property integration checkpoint: 2026-11-21

The decoder now uses `ferriton_arm_operands_core::ArmOperandProperties` for register, immediate/FP, and memory-index properties. This target compiles the verified shared implementation without its generated Python module entry point. Duplicate VAS-name and extension-size calculations are removed. The public JSON shape is unchanged.

All **201/201** retained scenarios match, gate passes **12/12**, and **10 Rust tests** pass, including new complete-corpus replay and focused shift/extension/VAS integration tests. The new adapter benchmark measures original **1,250,598 ns/scenario**, Rust **898,029 ns/scenario**, **1.39x**. This is a fresh original-versus-Rust sample, not a controlled comparison with the older checkpoint's machine timings. All shadow modes and the per-unit kill switch pass the complete corpus with zero mismatches. See [integration validation](../decoder-properties/README.md) for reports and remaining limits.
