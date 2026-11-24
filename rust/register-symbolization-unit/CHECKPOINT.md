# Callback-aware register symbolization

ADR-071 implements the user-approved [ADR-070 plan](../register-symbolization-plan.md),
claim `codex-register-symbolization-2026-11-23`.
[Validation](../register-symbolization-integration/validation.json) |
[Preservation audit](../register-symbolization-integration/AUDIT.md) |
[Measured map](../register-symbolization-integration/PORT_MAP.md).

`ArmContext::symbolize_register` and scoped `CallbackContext::symbolize_register`
now return the outer `VariableHandle` through the callback-aware native stages.
The variable is weak-published before preservation reads, with an initial
zero AST value. Its captured concrete value is validated and updated before
the first raw write to canonical origin metadata. Only then is the REGISTER
expression ID reserved, simplified and published. Canonical parent assignment
installs the owner before the second raw write. Each callback runs without
CPU, registry, AST or callback-list borrows held by the operation.

Both raw writes preserve symbolic ownership and captured physical values.
Nested symbolization/allocations consume independent IDs and retain completed
state after failures. Concrete callback exceptions retain their kind's
suppression on retry. The insertion root survives both writes until return;
the variable-node argument expires immediately after insertion. This matches
native temporary lifetimes even when callbacks replace or remove owners.
A returned variable can remain live after its AST value dies, producing the
exact native dead-value error.

The shared registry adds short publication and value-update seams. The
existing callback-free symbolization/seeding APIs remain separate. The
shared value updater reports caller-held mutable variable borrows explicitly
instead of panicking; this is a Rust ownership boundary, not a native
borrow-equivalence claim. Direct Context symbolization adds no instruction
effect or attachment sweep.

All 1,659 recorded cases match exactly, including all 1,448 frozen inputs.
The source-aware rust-anything gate passes 12/12. Four generated shadow modes
each replay every case with zero mismatches. Source-aware size accounting
counts the unchanged facade and native observer: 498 Rust lines versus 259
source lines, 1.9x. No generated binding, recording, historical expected
result, known-difference waiver or float tolerance changes.

The unchanged native observer repeats 1,368 scenarios ten times, independently
checking 74,992 explicit assertions over 28,928 observation rows per pass.
Six supplementary native scenarios repeat ten times and check 54 independently
specified rows per pass for preservation-read owner replacement and final-write
owner removal/replacement. Twelve binding-free tests and two bridge tests
cover stage order, counters, errors, suppression, weak lifetimes, captured
writes, separate seeding and transport token rules. Unchecked AST traversal
fields remain native regression evidence.

All 37 retained adapters freshly match 45,792 native/Rust cases. The measured
map contains 38 adapters and 47,451 cases with unchanged recording pins.
Workspace format, locked offline all-target check, warnings-denied Clippy,
690 tests, debug modules and release build pass. Production dependencies are
unchanged; the root Cargo files add only this verification package.

The fixture benchmark measures 201.91 us native versus 30.92 us Rust, 6.53x,
including serialization, bridge transport, Context setup, callbacks and trace
output. Tool verdict: "Ship it: every function is faster in Rust, call included."
This does not measure ARM instruction execution or application speed.

The initial 3,766-file dirty boundary is preserved through 3,759 unchanged
artifacts and seven exact approved before-images. All 39 source-lock entries,
49 researched native-source fingerprints, source/binary identities, frozen
plans, recordings, wrappers and earlier verifiers remain checked.

Reproduce from the repository root:

```powershell
python rust/register-symbolization-integration/build.py
$symbolizationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$symbolizationPythonRoot;$env:PATH"
python rust/register-symbolization-unit/verify.py
```

Phases are workspace, retained, unit, bench and report, in separate processes
to avoid Windows DLL-loading conflicts with later builds. The existing
fingerprinted source-aware tool preserves every gate check. Root workspace
commands use the locked, offline dependency set. The report records the
implementation patch and source/test/documentation/evidence fingerprints.

Stop at this implementation checkpoint. No source binding is activated and
no subsequent unit is started. Memory symbolization, memory/array/aligned/
concretization allocation, callback-list/Context lifecycle mutation, BasicBlock
simplification, segment arithmetic, ARM execution/IR and solver/LLVM remain
separate. Native allocation failure, ID wraparound, unsupported forged metadata
beyond the stated fixtures, inconsistent private state, invalidated raw
references, cyclic graphs and unbounded callback recursion remain excluded.
Finite witnesses do not prove complete public API/application equivalence.
