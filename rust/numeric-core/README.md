# ferriton-numeric-core

Plain Rust library compiling the verified `numeric-unit/src/port.rs` without its
Python/JSON verification feature. Exports `BitVector`, `UnaryOp` and `BinaryOp`;
production dependencies are the existing num-bigint and num-traits crates.
No Python, AST graph, solver or original runtime is needed.

Values have widths 1..512 and preserve native masking, defined division by zero,
signed 512-bit intermediates, low-u32 shift counts and OR's unmasked/mixed-width
quirk. Errors retain their verified text. See [ADR-014 evidence](../semantics-leaves-integration/README.md).

The external tests and example link all three semantics leaves, shared values and
both verified CPU targets:

```powershell
cargo test -p ferriton-numeric-core --no-default-features --locked
cargo run -p ferriton-numeric-core --example semantics_leaves --release --locked
```

The example's `--replay` mode and `tests/support` are corpus test transport,
available only in test/example targets. They are not a public JSON library API.
