# ARM SymbolicEngine byte memory proposal

The next unit in wave 3a adds byte-backed symbolic memory and the
`ALIGNED_MEMORY` cache to the shared SymbolicEngine model. It reuses the
existing AST, expressions, registry, modes, MemoryAccess and ARM concrete memory.
The scope and exact behavior come from the
[pinned source contract](research/symbolic-memory-contracts.md) and
[native checkpoint](symbolic-memory-planning/README.md).

| Surface | Proposed Rust contract |
| --- | --- |
| Byte state | Add an address-to-expression table to `SymbolicRegistry`. Expose single-byte lookup, an owning snapshot, range symbolization queries, and byte/range/all concretization. Persist the strong owners and keep the existing weak ID registry. |
| Reads | Build a memory AST or evaluate it using the current CPU memory as the fallback. Support all eight MemoryAccess sizes and wrapping addresses. Preserve native node order, shape, hash and expression identity. |
| Writes | Support symbolization, binding an existing scalar AST expression and setting a registered memory variable's concrete value. Preserve variable and expression allocation order, concrete synchronization, existing AST handles and validation precedence. |
| Aligned cache | Cache exact address/size keys, return the cache owner's live AST, invalidate wrapped overlaps and preserve mode toggling. Apply the native `ONLY_ON_SYMBOLIZED` insertion filter and reuse the existing AST factories for `AST_OPTIMIZATIONS`. |
| Concrete state | Add a callback-free memory interface alongside `RegisterState`, using address, width and the existing big integer type. ARM32 and AArch64 forward to their own CPU storage. Context-style writes compose CPU write followed by symbolic concretization. Concrete clear stays a CPU operation. |

Keep implementation in `ast-foundation-unit/src/port.rs` for both the plain
core and the new verification facade. Put the concrete memory interface beside
`RegisterState` so both CPUs can implement it without an AST dependency. The
engine receives a CPU reference per operation. The only dependency that
`analyze` lists for `symbolic_memory.py` is `triton`, with unknown Rust fit.
It supplies the test oracle. The proposed implementations use the existing
standard collections, `num-bigint` and shared cores.

This first memory unit covers fixed numeric addresses and the byte-vector
mode. Wave 3a still includes `MEMORY_ARRAY`, load/store index symbolization,
effective addresses, engine copy/removal, the remaining C++ memory-area
overloads, and instruction effects. Taint and callback dispatch follow in their
own units. Within the adapter package, `symbolic_memory.py` is the only open
unit, wave 0, with readiness 81 and a PyO3 bridge. The C++ work follows wave 3a
of the [project plan](semantics-plan.md).

After approval, scaffold the bridge from `rust/reference/symbolic_memory.py`
and record the [226 native scenarios and seven malformed requests](symbolic-memory-planning/inputs.jsonl)
before changing production Rust. Keep the recorded outputs and reuse the
existing parse conventions for u64 addresses, up to 512-bit values, and errors.
Use the binding-free ARM cores over the same concrete CPU storage in the new
consumer checks. Rebuild the affected facades, replay the new and retained
recordings, run the bridge benchmark and all shadow modes, then run the unit
gate and locked workspace checks. The native byte-memory and CPU sources are
the reference for the gate's size and failure coverage where the thin Python
seam cannot account for it.
