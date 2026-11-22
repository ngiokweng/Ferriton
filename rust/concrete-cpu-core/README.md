# Concrete CPU core

`ferriton-concrete-cpu-core` is a binding-free Rust facade over the verified
AArch64 and ARM32 CPU targets. Its default feature set contains no Python,
PyO3, verification adapter or Triton runtime. The optional `verification`
feature exposes the JSON scenario transport used by the retained native
characterization corpus; the PyO3 bridge enables that feature only for tests.

`ConcreteCpu::new(64)` creates AArch64 state and `ConcreteCpu::new(32)` creates
ARM32 state. The facade accepts shared `RegisterId`s, `u64` addresses, byte
slices and `BigUint` values. Reads return Rust values (`BigUint` and `Vec<u8>`),
not JSON hex strings. `register()` returns copied shared metadata; it remains
separate from each CPU target's architecture-specific concrete register handle.

`decode()` returns `DecodedInstruction` with typed register, immediate, memory
and barrier operands. Register vector lanes, subtraction properties, memory
PC-relative values, instruction flags and control-flow fields are retained.
Existing decoder JSON APIs continue to return their recorded legacy shape.

The consumer tests cover W/X and APSR aliases, rejected writes without state
mutation, wrapping memory, exclusive-tag validation and persistence, Thumb/IT
state, and typed decoder metadata. Run them with:

```powershell
cargo test -p ferriton-concrete-cpu-core --locked
cargo clippy -p ferriton-concrete-cpu-core --all-targets --locked -- -D warnings
cargo run -p ferriton-concrete-cpu-core --example typed_cpu --release --locked
```
