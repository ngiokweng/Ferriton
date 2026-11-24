# Instruction verification facade

The generated PyO3 `scenario` bridge reuses
`../ast-foundation-unit/src/port.rs`. The production API is available from the
binding-free `ferriton-ast-foundation-core` crate; this facade adds no second
graph, registry dependency or execution engine.

See [the implementation checkpoint](../instruction-integration/README.md),
[validation](../instruction-integration/validation.json), ADR-029 and the
[approved plan](../instruction-plan.md). The immutable 1,245 native cases
include all 1,003 planned scenarios and captured selected original methods.
Generated `src/lib.rs`, `build.rs` and Python bindings remain tool-owned and
unchanged. `src/port.rs` delegates directly to the shared observation transport.

`OperandWrapper` preserves its tag and all active/inactive payloads.
`Instruction` owns separate copied collections and shared AST/expression
handles. Effect groups preserve native primary-key order; members within a
group are explicitly unordered under the approved equivalence boundary.
Native copy leaves Thumb indeterminate: safe `clone` initializes it false,
while `assign_from` preserves destination Thumb. `clear` retains architecture,
Thumb and undefined registers. These are data/effect methods, independent of
ARM instruction execution.

Reproduce the complete checkpoint from the repository root:

```powershell
python rust/instruction-integration/verify.py --checks all
```
