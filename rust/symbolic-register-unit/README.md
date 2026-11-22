# SymbolicEngine register state

This checkpoint adds ARM32/AArch64 register-expression state to the shared AST
core. The implementation lives in `ast-foundation-unit/src/port.rs`; the
`symbolic-register-unit` PyO3 package is a verification adapter, and
`ast-foundation-observer` compiles the same AST source without a Python module
initializer for that adapter.

The binding-free API receives a `RegisterState` on each operation. It stores
an architecture-sized parent-register table without borrowing or retaining a
CPU. `RegisterState` provides callback-free concrete reads and writes; the CPU
targets preserve their existing public methods and share their concrete
storage with the AST core. Assignment returns the concrete value for the caller
to synchronize. Register symbolization performs that synchronization itself.

Validation results:

- Native adapter diff: 217/217 exact cases, including six pinned ARM32/AArch64
  scenarios and invalid-input traps.
- Gate: 12/12 checks pass.
- Shadow: old, shadow, new, and original-override modes each replay all 217
  cases; shadow recorded 217 comparisons and zero mismatches.
- Bridge benchmark: 10,431.56 ns native versus 3,437.56 ns Rust per case,
  3.03x including the JSON/PyO3 observer.
- Binding-free consumer: three register tests pass alongside the existing AST
  public API and registry tests. They cover `wN`/`xN`, `vN`/`qN`, ARM32 state,
  assignment synchronization, concretization, and assignment error ordering.
- The prior AST foundation adapter still matches 879/879 cases in diff and all
  four shadow modes.
- Workspace `cargo check`, Clippy with warnings denied, tests, and release
  build all pass after separating the CPU-backed observer feature. The
  observer also compiles with verification enabled and its ARM-core feature off.

The unit gate applies to the bridge adapter. The AST core itself is verified by
the binding-free workspace checks and the AST foundation's original 879-case
recording; its bridge size gate is not applicable to this extension because
the adapter source was already a thin scenario driver.

Scope remains limited to core register metadata and unshifted ARM32/AArch64
register operands with no callbacks registered. Shifted, extended and vector
lane operand transformations, instruction execution, taint, symbolic memory,
x86-only aliases, and solver behavior remain separate work.

See [implementation validation](validation.json), the [approved plan](../symbolic-register-plan.md),
and [native observations](../symbolic-register-planning/README.md).
