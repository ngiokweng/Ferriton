# AST/reference foundation

The bounded six-kind AST/reference unit is complete. The PyO3 adapter in `ast-foundation-unit`
matches all 879 recorded observations. The binding-free `ast-foundation-core` compiles the same
`port.rs` with JSON/PyO3 verification code disabled.

`tests/public_api.rs` is an external-crate integration consumer for graph construction,
SymbolicVariable updates, SymbolicExpression roots/copy/formatting, and MemoryAccess LEA sharing.
The Rust unit tests also exercise deep iterative rendering and release, including a 20,000-level
reference chain on a 256 KiB thread stack.

Validation on 2026-11-21:

- `rust-anything diff`: 879/879 exact cases, no stalled trend.
- `rust-anything gate`: 12/12 checks pass; 3,056 Rust lines against 3,700 lines in the four
  configured native sources.
- Rust tests: seven AST unit tests plus the public API integration consumer; workspace tests and
  locked workspace clippy pass; locked offline release build passes.
- AArch64, ARM32, architecture-value, ARM operand, and AST foundation gates pass. The AST core's
  external dependency tree contains no PyO3 or serde_json.
- Native revalidation: 662 scenarios and 12,916 operations exact twice, 32 native error messages,
  60 depth probes twice, and six allocation/lifetime tests twice. The original Triton checkout
  remains clean at its pinned commit, and all 39 original source fingerprints match.
- The generated shadow passed all 879 cases in `old`, `shadow`, `new`, and kill-switch modes;
  shadow recorded 879 comparisons and zero mismatches.
- Re-run the shadow-mode corpus check with `python rust/ast-foundation-unit/check_shadow.py`.

The bridge benchmark measured about 0.37x the Python adapter throughput (128,106 ns original,
346,620 ns Rust per case). This is a JSON/PyO3 observation transport, not a typed-core benchmark or
a demonstrated speedup. Keep performance-sensitive callers on their existing path until a typed
consumer workload is measured.

The original six-kind graph milestone above is historical evidence. Subsequent ADRs extended this
same shared source through all supported AST node families, PathConstraint/PathManager, the
SymbolicEngine registry and ARM32/AArch64 symbolic register state. The [register checkpoint](../symbolic-register-unit/README.md)
adds three binding-free integration tests covering CPU/AST concrete-state sharing. Callback
dispatch, decorated ARM operands, instruction orchestration, taint, symbolic memory, solvers and
LLVM remain downstream work.
