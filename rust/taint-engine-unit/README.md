# Direct ARM TaintEngine

ADR-049 implements the approved ARM32 and AArch64 APIs. The binding-free
`TaintEngine` stores taint by parent register ID and wrapped u64 byte
address. It shares the symbolic registry's mode settings and uses the
existing operand and expression types. [Approved plan](../taint-engine-plan.md)

- `is_register_tainted` and `set_register_taint` work across aliases.
  `tainted_registers` resolves the parents through the supplied CPU.
- `is_memory_range_tainted` checks bytes. The access query can also check
  base, index and segment registers when pointer mode is enabled.
- `taint_assignment` and `taint_union` preserve source and destination
  width rules, including live reads across overlapping addresses. For
  memory destinations they then update current symbolic byte expressions
  using the final byte state. The byte and expression flags can differ.

The observer recorded 674 cases before production edits, including the 463
frozen ARM and invalid-input cases. All 674 match exactly. The new unit
passes all twelve gate checks with the repository's pinned rust-anything
2.1.0, which uses both the native observer and its Python entry point for
the size check. The Python wrapper represents a null-engine constructor
error for comparison. The typed Rust constructor requires a registry
reference.

The 26 retained adapters matched all 32,034 cases in both native and Rust
replays. Twenty affected gates passed and all four shadow modes matched
674/674 with zero mismatches. Locked workspace formatting, check, Clippy,
589 tests and the release build passed. The bridge benchmark measured
162.94 µs native and 62.59 µs Rust per scenario, a 2.60× speedup including
Python calls and JSON serialization.

Run the implementation verifier from the repository root:

```powershell
python rust/taint-engine-unit/verify.py
```

The direct Rust tests use both ARM CPU cores and cover parent aliases,
wraparound and live overlap, pointer-only assignment, and current versus
retained expression flags. The verifier rebuilds and replays existing
adapters, runs all four shadow modes and captures locked workspace checks
and the bridge benchmark. [Validation](validation.json) ·
[Typed tests](../ast-foundation-core/tests/taint_engine.rs)
