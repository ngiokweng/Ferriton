# Decoder shared-property integration

Checkpoint: 2026-11-21, [ADR-004](../DECISIONS.md).

Both CPU decoders use the already verified `ArmOperandProperties` implementation. AArch64 reuses its shift, extension, VAS-name and vector-index handling; ARM32 reuses immediate/register shift storage and subtraction. Public CPU APIs and scenario JSON shapes are preserved. Five new Rust tests cover the integration, including complete AArch64 corpus replay.

The new [core target](../arm-operands-core/README.md) compiles `arm-operands-unit/src/port.rs` directly as a Rust library. This avoids duplicate `PyInit__native` linker symbols from depending on the characterization bridge. It copies no implementation and changes no generated bindings. The original property crate runs the shared implementation's tests; the core target disables duplicate test/doctest targets. No additional registry dependency is introduced.

## Validation

| Unit | Recorded scenarios | Gate | Rust tests |
| --- | ---: | ---: | ---: |
| AArch64 CPU | 201/201 | 12/12 | 10 |
| ARM32 CPU | 802/802 | 12/12 | 11 |
| Shared ARM properties | 1,815/1,815 | 12/12 | 8 |

All **29** workspace tests, workspace clippy with `-D warnings`, formatting, and the release workspace build pass. ARM32's eight native recordings still match fields not exposed by the Python wrapper. All 14 tracked original-source fingerprints match the pinned, unchanged Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`. The original recordings were retained, with no known-difference exceptions or tolerance changes.

Full-corpus `old`, `shadow`, and `new` checks pass for all three units. Shadow mode compared **2,818** scenarios with **zero mismatches**. Full-corpus original-mode kill-switch checks also pass for all three units. [check_shadows.py](check_shadows.py) runs each unit/mode in a fresh process and verifies counters as well as results. The ARM32 shadow generated for this checkpoint is retained here; the existing ARM32 shadow remains intact.

Reports: [validation.json](validation.json), [gate-aarch64.json](gate-aarch64.json), [gate-arm32.json](gate-arm32.json), [gate-arm-operands.json](gate-arm-operands.json), [shadow-result.json](shadow-result.json).

## Adapter benchmarks

| Unit | Original ns/scenario | Rust ns/scenario | Speedup | CLI verdict category |
| --- | ---: | ---: | ---: | --- |
| AArch64 | 1,250,598 | 898,029 | 1.39x | Ship: faster |
| ARM32 | 625,104 | 568,618 | 1.099x | Ship: timing tie |

The [AArch64](bench-aarch64.json) and [ARM32](bench-arm32.json) samples include JSON serialization, Python/native boundaries and the recorded workload mix. They are not raw C++ versus Rust instruction timings, and do not measure before-versus-after integration speed. The CLI considers below 0.9x slower and at least 1.1x faster; the ARM32 sample falls in between, so do not claim a demonstrated ARM32 speed improvement. Both remain eligible to ship under the CLI's verdict.

## Repeat the checks

Run from the Ferriton root, using the patched sibling rust-anything executable for the configured C++ `size_sources`:

```powershell
& ..\rust-anything\target\debug\rust-anything.exe gate rust/aarch64-unit --json
& ..\rust-anything\target\debug\rust-anything.exe gate rust/arm32-unit --json
& ..\rust-anything\target\debug\rust-anything.exe gate rust/arm-operands-unit --json
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --workspace --locked
python rust/decoder-properties/check_shadows.py
```

The shared core is included in workspace build/clippy. Its behavior is covered by the shared implementation's unit gate and both dependent CPU gates. Gate's crate-local lockfile warning does not reflect the authoritative workspace-root Cargo.lock, which is checked with `--locked`. The error scanner sees catching Python adapters, so its zero throw-site count does not represent C++ native error coverage; the previous shared-property [validation](../arm-operands-unit/validation.json) separately characterizes all six native errors.

Capstone remains Rust 5.0.6 versus oracle 5.0.7, and this is a finite corpus. Instruction execution and symbolic/taint/AST engines are outside this checkpoint; the next step is the scope decision in [architecture-plan.md](../architecture-plan.md).
