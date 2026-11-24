# Native concretization STORE and byte-owner lifetime witnesses

These additive witnesses isolate the high-risk ownership contracts in
ADR-078 without changing the frozen planning corpus. Native source pin:
`0ff0315021c416995e169334b25eb84f818caaeb`. Citations below are relative to
`rust/oracle-native/triton-pinned/`. The runner independently derives every
complete row before freezing native observations.

The matrix covers ARM32/AArch64, AST_OPTIMIZATIONS off/on, one/two-byte
ranges, explicit access concretization and automatic area-write tails,
and three ownership modes: 48 scenarios. Each has a baseline and ten fresh
native comparisons. Automatic area writes disable physical SET callbacks;
the concretization GET and symbolic callbacks still run.

All modes symbolize one ordinary byte using public APIs. The fixture then
releases its strong variable/expression observations, retaining only weak
ones. No Instruction or additional retained seed expression masks expiry.
The seed is the target first byte except in the captured-STORE mode, where
it is a separate byte at 0x2000. A separately retained volatile ARRAY and
STORE at index nine form a disjoint replacement with no old-owner edge.

At the first concretization STORE allocation, the captured-STORE mode clears
all symbolic memory and returns the disjoint STORE. The old current array
and its variable remain alive through replacement index/value callbacks:
the original local cell references the old expression, even though no memory
owner or replacement root reaches it. Both expire before the next byte's
GET and allocation, or before return for a one-byte range.

The byte-owner mode returns the same disjoint STORE without clearing. Its
old byte-table owner remains present during all replacement callbacks, then
disappears after successful allocation/installation and byte erasure. The
old expression and variable expire before the next byte/return; keeping
every completed byte owner in a loop local would fail the two-byte case.

The reachable-chain control returns the original incoming STORE unchanged.
After byte-owner erasure, the old expression and variable remain alive
through the array reference chain, including at the next byte and return.
This distinguishes required expiry from an unconditional weak cleanup rule.

Native sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:138-150`
keeps the local cell through allocation, installation, origin update and
byte erase; `:154-157` clears memory owners; `:383-425` allocates lazy arrays
and stores expressions weakly; `src/libtriton/includes/triton/symbolicEngine.hpp:74-90`
declares weak registry entries and strong memory roots;
`src/libtriton/ast/ast.cpp:3019-3022` retains referenced expressions;
`src/libtriton/engines/symbolic/symbolicSimplification.cpp:183-215` traverses
replacement nonzero-width children. AST parents are weak and these shallow
graphs do not trigger depth retention in `src/libtriton/ast/astContext.cpp:46-61`.

Only scalar rows survive observation. The final engine snapshot is made
after the operation, and no snapshot spans a callback. Full rows include
owner/variable liveness, byte membership, node kinds/widths/evaluations,
expression IDs/origin, physical values and final array selections.
`observations.inc` is an exact compact rendering of the same frozen native
rows, consumed by the binding-free Rust test without adding a JSON dependency.

Build and load in separate processes using the retained Python 3.14.6 PATH:

```powershell
python rust/memory-concretization-integration/lifetime/build.py
$concretizationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$concretizationPythonRoot;$env:PATH"
python rust/memory-concretization-integration/lifetime/verify.py
cargo test -p ferriton-arm-context-core --test memory_concretization_lifetime --locked --offline
```

The runner checks the native checkout, retained source hashes and dependency
DLLs, then freezes source/binary provenance and observations once. Later runs
reject changes. These finite witnesses establish callback, next-byte and
return lifetime boundaries. They do not distinguish equivalent strong owners
in the callback-free interval after allocator return and before byte-call
exit, or establish arbitrary callback/API/application equivalence. No bridge
cases, historical recordings, known differences or float tolerances change.
