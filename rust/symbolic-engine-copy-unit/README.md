# ARM SymbolicEngine copy construction and assignment

`SymbolicRegistry::clone()` copies independent counters and containers while
sharing live expression, variable, path-AST, mode, context and current array
owners. `SymbolicRegistry::assign_from()` adopts the source state but retains
the receiving `memory_array`, matching the pinned native `operator=` omission.
A retained destination root can disagree with the copied byte table and weak
registry, including equal numeric IDs for different expression objects.

The production implementation remains in `ast-foundation-unit/src/port.rs`,
shared by the binding-free AST core. CPU state remains explicit through
`RegisterState` and `MemoryState`; callers use the source CPU after assignment.
The verification dispatcher aliases its CPU owner to the source and invokes
`assign_from`, including safe assignment through a self snapshot. No second
engine model or raw CPU pointer is introduced.

The PyO3 adapter exercises the same 31 callback-free ARM32/AArch64 native
fixtures as the [frozen plan](../symbolic-engine-copy-planning/README.md).
Its bridge was generated and all 254 cases recorded before production edits.
The generated wrappers and recordings are preserved. Observation snapshots
are feature-gated and contain weak handles, so inspecting a copy cannot extend
its expression or variable lifetimes. JSON and Python remain verification only.

The fixtures also exposed the preexisting global register-capacity constant:
the pinned native ARM CPUs return all 1,436 global enum slots, while Rust
previously reserved 1,349. The shared constant and its existing assertion are
corrected. The [capacity evidence](../symbolic-engine-copy-integration/capacity-evidence.json)
retains the native observations and source hashes. This does not add non-ARM
register access or instruction execution.

The completed checkpoint matches 254/254 new cases and 31,287/31,287 retained
native and Rust cases. All 25 reference adapters pass 12/12 gate checks;
all four shadow modes match with zero mismatches. Locked workspace
fmt/check/clippy/tests/release pass with 575 tests, including eight new typed
consumer tests. The register-observer dispatcher alias test also passes.
The bridge-inclusive benchmark measures 34.74 us native versus 17.35 us Rust
per recorded case (2.00x). It does not measure ARM instruction execution.

Run the complete implementation verifier from the workspace root:

```powershell
python rust/symbolic-engine-copy-unit/verify.py
```

It checks native source/binary fingerprints and independent native assertions,
new and retained recordings, every reference-adapter gate, all four shadow
modes, binding-free consumers, the dispatcher CPU alias, locked workspace
checks, the bridge-inclusive benchmark and before/after preservation.
The [implementation audit](../symbolic-engine-copy-integration/README.md)
explains the historical baseline. The final run is recorded in
[validation.json](validation.json).

The bounded unit excludes cross-architecture assignment with a populated old
array, remaining native memory-area overloads, taint, callbacks and instruction
execution. Native CPUs must outlive engine uses; the typed core's explicit
CPU arguments keep that responsibility visible.
