# Symbolic memory expression removal

ADR-040 covers the memory branch of Triton's native
`SymbolicEngine::removeSymbolicExpression` for ARM32 and AArch64. It follows
the completed byte memory, array memory and effective-address units in wave 3a.
The [Rust implementation](symbolic-memory-removal-unit/README.md) reuses the
shared registry, retained handles and the existing byte and aligned tables.

| Order | Unit | Status |
| --- | --- | --- |
| Prerequisites | AST handles, byte memory, aligned cache, array memory and direct LEA | Implemented through ADR-039 |
| Wave 3a | Remove a live memory expression handle issued by the same engine | Implemented under ADR-041 |
| Later, wave 3a | Register expression removal, engine copy and assignment, native-only area overloads | Separate ownership and API contracts |
| Later waves | Taint, callbacks, ARM instruction execution and the standalone library | Depends on the corresponding engine and integration units |

## Native contract

The registry checks the supplied expression ID first. If that ID is absent,
the removal is a no-op. For a present memory expression, it uses the handle's
current origin to erase byte mappings in the origin range and invalidate
overlapping aligned entries where applicable. It then erases the supplied ID.
The erased byte mappings can refer to other expressions, whose registry IDs
remain available for as long as they have live owners. Existing reads and
references retain their ASTs. Concrete CPU bytes do not change.

In `MEMORY_ARRAY` mode, removal erases byte mappings but skips both the array
store and the aligned-cache invalidation. Fresh array reads can therefore still
return the old value after the last byte mapping has gone. Explicit
concretization is a separate operation that copies concrete bytes into the
array. The native aligned cache is reused after the array mode is disabled.

The pinned [native verifier](symbolic-memory-removal-planning/README.md)
records six fixture families at two address boundaries for each ARM target.
They cover repeated removal, stale owners, a two-byte aligned owner, latest
and previous array owners, aligned cache retained across a mode change, and
a changed origin on the supplied handle. The corpus checks byte mappings, ID
lookup, concrete values, and new and retained ASTs independently. The
[source inventory](symbolic-memory-removal-planning/source-inventory.json)
identifies the native revision and linked binary.

## Approved Rust implementation

1. Add a memory removal operation to `SymbolicRegistry` in
   `ast-foundation-unit/src/port.rs`. Check ID presence before touching
   state. Read the current origin from the handle, walk the origin range with
   wrapped addresses, erase its byte mappings and reuse the existing
   mode-aware aligned invalidation.
2. Factor the table-erasure step so ordinary concretization can still choose
   to store concrete bytes in the array. Removal needs neither a CPU write nor
   a new array node. Remove the target ID after erasing the range. Preserve
   the existing volatile API and add typed assertions for the two ARM targets.
3. Use `symbolic_memory_removal.py` with a generated PyO3 verification bridge
   and the frozen input corpus. Compare exact lookup errors, registry IDs,
   byte mappings and AST observations, then run the bridge benchmark, shadow
   and gate. Replay the existing adapters before closing the unit.

The adapter analyzer lists one bridgeable export and no external dependencies.
The native API is available in the existing pinned Triton DLL. The C++
observer and Python transport stay in the reference and verification path.
Null or foreign handles, register removal and full engine copy have separate
ownership contracts.

## Source references

All paths are relative to the pinned Triton checkout.

| Source | Relevant behavior |
| --- | --- |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:429` | Checks ID membership, uses the supplied handle's origin, calls concretization with `array=false` and then erases the ID. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:123` | Walks the origin's byte range with unsigned address arithmetic. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:138` | Guards the array store separately from byte-table removal. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:186` | Skips aligned invalidation while array mode is enabled. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:450` | Reports an absent ID as `symbolic expression id not found`. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:859` | Uses the array root or exact aligned entry before reconstructing from individual bytes. |
| `src/libtriton/engines/symbolic/symbolicExpression.cpp:246` | Stores the supplied origin on the expression independently of byte-table placement. |
