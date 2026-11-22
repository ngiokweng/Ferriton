# ARM SymbolicEngine byte memory

ADR-036 adds byte-backed symbolic memory and the exact address and size
cache used by `ALIGNED_MEMORY`. The shared AST core owns byte expressions
and exposes an owning snapshot, memory AST and value reads, symbolization,
assignment, and concretization. An aligned hit returns the cached expression's
current AST. Otherwise a read concatenates symbolic byte references and
concrete bytes in little-endian order.

ARM32 and AArch64 implement `MemoryState` over their existing concrete storage.
Addresses wrap at 64 bits on both CPUs. The registry synchronizes a memory
variable's value at its origin. A Context-style concrete write drops overlapping
symbolic entries after the CPU accepts the write. Concrete clear changes only
the CPU storage.

- The PyO3 adapter matches 444/444 recorded cases, including all 226 native
  scenarios and seven malformed requests from the planning checkpoint.
- The adapter gate passes 12/12 checks. All four shadow modes replay 444 cases
  each, with zero mismatches across the 444 comparisons in shadow mode.
- The Rust adapter averages 154.16 µs per case versus 272.73 µs for the pinned
  Triton adapter, a 1.77× speedup with the Python boundary included.
- The two binding-free consumer tests exercise both ARM cores, address wrapping,
  failed writes, aligned AST identity, and retained references.
- Fifteen affected adapters were rebuilt and matched all 17,454 prior cases.
  Locked workspace check, Clippy with warnings denied, all 525 tests, and the
  release build passed.

Array memory, effective addresses, engine copy and removal, remaining C++
area overloads, instruction effects, taint and callbacks are separate units.

To repeat the adapter checks from the workspace root:

```powershell
rust-anything build rust/symbolic-memory-unit
rust-anything diff rust/symbolic-memory-unit
rust-anything bench rust/symbolic-memory-unit --min-ms 1500
rust-anything shadow rust/symbolic-memory-unit
python rust/symbolic-memory-unit/check_shadow.py
rust-anything gate rust/symbolic-memory-unit
```

[Validation](validation.json) · [Approved plan](../symbolic-memory-plan.md) ·
[Native contract](../research/symbolic-memory-contracts.md)
