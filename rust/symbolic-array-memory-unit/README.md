# Fixed-address ARM symbolic array memory

ADR-038 implements the approved `MEMORY_ARRAY` unit on the existing shared
`SymbolicRegistry` and both ARM CPU cores. This crate is the generated PyO3
verification facade for `symbolic_array_memory.py::scenario`; production
callers use `ferriton-ast-foundation-core` and the typed CPU interfaces.

The facade matches 377/377 recorded cases and passes all twelve gate checks.
All four shadow modes replay the frozen corpus with zero mismatches. The
bridge-inclusive benchmark is 421.73 us native versus 320.85 us Rust per case,
1.31x. Twenty prior adapters still match all 30,221 cases, seventeen directly
affected gates pass 12/12, and locked workspace checks pass all 549 tests.

The implementation preserves lazy array creation, 32/64-bit array indexes,
u64 addresses/origins, store order, live variables and retained reads, actual
CPU synchronization, stale aligned entries and mixed-mode errors. It also
repairs native CONCAT array rejection and Pcode array-reference rendering.

See the [implementation checkpoint](../symbolic-array-memory-integration/README.md),
[validation](../symbolic-array-memory-integration/validation.json),
[approved plan](../symbolic-array-memory-plan.md) and
[native source contract](../research/symbolic-array-memory-contracts.md).
The original recording and generated lib/build/wrapper/config files are
fingerprinted and unchanged. Do not re-record to accommodate a mismatch.

Effective addresses, symbolic-index instruction effects, engine copy/removal,
callbacks, taint and instruction execution remain separate units. Stop at this
implementation checkpoint before beginning the next unit.
