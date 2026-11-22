# Handoff

ADR-021 completes native planning for sixteen comparison/logical/ITE kinds.
Claim `codex-ast-predicate-plan-2026-11-21` is complete; no unit is claimed.
The production graph still has thirty kinds from ADR-020. Load rust-anything
and obtain approval of the concrete plan and this next single implementation
unit before bridge/record/Rust edits. No whole-library cutover has occurred.

Start with [the plan](ast-predicate-plan.md),
[native checkpoint](ast-predicate-planning/README.md),
[validation](ast-predicate-planning/validation.json), ADR-021 in
[DECISIONS.md](DECISIONS.md), [MAP.md](MAP.md) and
[PORT_MAP.md](PORT_MAP.md). Read
[operator research](research/ast-predicate-operators.md) before implementing.

Native evidence passes 1,341 scenarios twice and four further complete paired
sequential replays: ten exact native executions per scenario, 174,142 operations
per run, all 35 reachable selected init errors and 37 messages. Three unchanged
original methods run twice with 180 independent Python/C++ query checks.
All 6,187 previous graph cases match both native seams. All 266 baseline
artifacts, 39 source-lock and 15 native inventory hashes match; the original
is clean at its pin. No fresh Rust gate/diff/benchmark was run for planning.

An initial mixed reference/LNOT case exposed address-dependent sibling update
progress before an ancestor throws. The final corpus separates successful
reference-chain suppression and single-path error/recovery, using independent
equivalent roots. No output normalization or existing Rust recording change
was used. `verify.py` now diagnoses differing operations and checks repeated
whole-corpus allocation history against the exact initial outputs.

The pending implementation extends the single source in
`ast-foundation-unit/src/port.rs`, compiled by `ferriton-ast-foundation-core`.
Bridge the new `reference/ast_predicate.py` verification facade and record its
planning inputs before production edits. Preserve logical versus BV types,
ITE receiver modes and validation bypass, selected handle identity/context,
raw u512 comparison caches, reference update suppression, partial error caches,
overloads, hashes and exact printers. The plan requires full new/retained
diffs/gates, typed consumer with new-kind search, 20,000-depth mixed graphs on
256 KiB, benchmark/shadows and locked workspace checks.

The canonical map measures twelve adapters: eleven unchanged Rust ports and
one pending predicate adapter. Earlier implementation evidence remains in
[ADR-020's checkpoint](ast-transform-integration/README.md): 2,081 exact new
cases, four gates 12/12, 119 workspace tests and transform bridge 1.46x.
The historical scalar bridge result is 0.83x; typed-core speed is unmeasured.
All prior recordings/generated bindings and reports are preserved.

Other graph families, symbolic/path/taint engines, Context/callbacks, IR and
ARM execution remain open. Solver/LLVM and additional platform choices still
need separate decisions. Width-zero scalar execution, arrays, cycles, pointer
order, order-dependent failing ancestor progress and malformed-arity printing
retain their existing exclusions.
