# ARM memory LEA and symbolic array reads

ADR-039 completes the bounded direct LEA and symbolic load-index unit proposed
in [the native planning record](../symbolic-address-plan.md). The shared
implementation lives in `SymbolicRegistry` in
`../ast-foundation-unit/src/port.rs`, compiled by the binding-free
`ferriton-ast-foundation-core`. The `symbolic-address-unit` crate is a
verification adapter; it does not add a production instruction dispatcher.

## Checkpoint results

- New adapter diff: **219/219** exact cases.
- All **20 retained adapters** rebuilt and matched **30,221/30,221** cases.
- The new adapter and **17 directly affected crates** pass all **12/12 gate
  checks** each.
- Old, shadow, new and original-override modes each replay **219/219** cases;
  the shadow run records **219 comparisons and zero mismatches**.
- Workspace formatting, locked/offline check, Clippy with warnings denied,
  tests and release build pass. The test log contains **551 passing tests**.
- Two binding-free typed tests cover ARM32 and AArch64 direct LEA, live register
  updates and symbolic array reads.
- The fresh bridge benchmark measures **14,637 ns native versus 6,472 ns Rust
  per case (2.26x)**. It includes Python/JSON/PyO3 observation transport and
  does not measure typed-core or ARM instruction throughput.

See [validation.json](validation.json) for the adapter, retained-case, gate,
shadow and workspace results, and the command transcripts in this directory.

## Implemented boundary

`MemoryAccess::init_lea_ast` constructs a 32-bit ARM32 or 64-bit AArch64
bitvector from the direct base, index, scale and displacement fields. The
resulting LEA node is retained by `MemoryAccess`, and its numeric address is
initialized from the node evaluation. Symbolic register references stay live:
changing a register variable updates the referenced LEA value and concrete
parent register state. The stored numeric address is not implicitly
recalculated after those updates.

With `MEMORY_ARRAY` enabled, a memory read indexes the array using the retained
LEA plus the byte offset. `SYMBOLIZE_LOAD` keeps that index symbolic; when the
mode is disabled, the index is evaluated and represented as a concrete
bitvector. The fixed concrete memory address still selects the backing CPU
bytes and memory origin.

Decoder-specific shifts/extensions, segment and PC-relative addressing,
negative or subtracting indexes, symbolic stores, writeback, implicit
instruction effects, `ONLY_ON_SYMBOLIZED`, instruction dispatch, memory
copy/removal, area overloads, taint and callbacks remain outside this unit.
No intentional behavior difference or float tolerance is accepted.

## Reproduce

From the workspace root, with the pinned oracle and source-built
`rust-anything` executable available:

```powershell
python rust/symbolic-address-integration/verify.py
```

The verifier runs the new adapter, all retained diffs, the direct gates, shadow
modes and locked/offline workspace checks. The frozen native inputs and
observations remain in `symbolic-address-planning`; do not regenerate them as
part of ordinary Rust validation.

The benchmark is an adapter-path measurement, not a speed claim for the
binding-free model. Stop at ADR-039 before beginning another implementation
unit.
