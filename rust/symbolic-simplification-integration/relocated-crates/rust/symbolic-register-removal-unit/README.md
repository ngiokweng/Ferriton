# ARM symbolic register expression removal

`SymbolicRegistry::remove_register_expression` removes a registered register
expression by ID, clears the cell for the parent of the handle's current
origin, and removes the ID. It leaves concrete register values and retained
AST handles untouched. The ID check intentionally preserves native behavior
for replaced/stale handles and same-ID handles from another registry.

The binding-free implementation lives in
`ast-foundation-unit/src/port.rs`. This PyO3 adapter reproduces the pinned
Triton observer for ARM32 and AArch64, including mutable origins, unassigned
volatile expressions, repeated removal and AArch64 `w0`/`x0` views. The native
contract and source fingerprints are in
[the planning checkpoint](../symbolic-register-removal-planning/README.md).

The adapter matches 224/224 recorded cases. All 23 retained adapters match
31,063/31,063 cases after rebuild, and all 16 affected gates pass. Each of
`old`, `shadow`, `new` and original-override mode replays the new corpus with
zero mismatches. The locked workspace passes formatting, check, Clippy,
all 555 tests and release build; the two new typed-core tests pass on both ARM
targets. The bridge benchmark measured 9,297 ns native versus 1,514 ns Rust
per case (6.14x), including observation transport.

From the workspace root, rebuild the native observer using the
[pinned planning instructions](../symbolic-register-removal-planning/README.md)
and run the implementation verifier:

```powershell
python rust/symbolic-register-removal-unit/verify.py
```

The verifier replays the frozen observations and invalid requests, all prior
adapter corpora, affected gates, shadow modes, typed-core tests and locked
workspace checks. This checkpoint excludes engine copy/assignment, memory-area
overloads, taint, callbacks and instruction execution.
