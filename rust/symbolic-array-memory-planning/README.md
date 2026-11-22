# Fixed-address MEMORY_ARRAY native planning checkpoint

ADR-037 prepares the next bounded unit after ADR-036. The
[proposal](../symbolic-array-memory-plan.md) awaits implementation approval;
the [source contract](../research/symbolic-array-memory-contracts.md) records
the exact native quirks and risk locations. Production Rust is unchanged.

The native observer runs **158 ARM32/AArch64 scenarios** ten times each with
identical output, **2,932 operations per corpus run**, 1,212 independent
expected-value/shape/error-state assertions, nine exact errors and eight
malformed requests. It covers all eight MemoryAccess sizes, array allocation
and IDs, read snapshots, assignment, variable updates, concretization, wrapped
and 32-bit-aliased addresses, 128-store histories, overlaps, mixed modes and
SMT/Python/Pcode output.

Three unchanged original test method bodies pass twice on each ARM target:
`TestSymbolicArray.test_8`, `TestSymbolic.test_bind_expr_to_memory` and
`test_bind_expr_to_multi_memory`. The fixture selects ARM and enables the three
array/load/store modes; the other original array tests require x86 execution
and/or a solver and are excluded explicitly.

All **30,221 retained native scenarios** from twenty adapters replay exactly.
The verifier preserves 834 prior artifacts, checks all 39 prior source-lock
hashes and fingerprints 15 selected original source files. The original tracked
worktree remains clean at Triton
`0ff0315021c416995e169334b25eb84f818caaeb`; existing untracked files are preserved.
The native module is pinned by both path and SHA-256. No Rust source, existing
manifest, original adapter, recording or generated binding changes here.

The checked adapter map contains **20 ports and one unported observer**:
`symbolic_array_memory.py`, wave 0 within the Python adapter package, readiness
81, priority 55, PyO3. The unknown `triton` dependency is the native test oracle;
the production proposal adds no dependency. C++ engine/ARM execution coverage
is tracked separately from this Python map.

Run from the Ferriton root using the existing pinned oracle and rust-anything
executable:

```powershell
python rust/symbolic-array-memory-planning/verify.py
```

The verifier repeats observations, reruns original methods and all retained
native cases, audits preservation, runs analyze/map and refreshes its reports.
It refuses to overwrite differing `inputs.jsonl` or `observations.jsonl`.
`prepare.py` is a one-time initializer; do not regenerate the preserved
baseline or overwrite the observer to make an audit pass.

[validation.json](validation.json) contains counts, original test exclusions,
error messages and evidence hashes. The captured inputs are ready for the
implementation's rust-anything recorder after approval. This planning checkpoint
has no new Rust build/diff/bench/shadow/gate claim. Effective addresses,
symbolic-index instruction effects, memory copy/removal, native area overloads,
taint, callbacks and instruction execution remain later units.
