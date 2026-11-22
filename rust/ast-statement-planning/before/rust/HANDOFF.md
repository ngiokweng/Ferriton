# Handoff

ADR-022 completes the approved sixteen-kind comparison/logical/ITE implementation.
Claim `codex-ast-predicate-2026-11-21` is complete; no unit is currently claimed.
The single production graph now supports 46 kinds through
`ferriton-ast-foundation-core`. No whole-library cutover has occurred.

Start with the [implementation checkpoint](ast-predicate-integration/README.md),
[validation](ast-predicate-integration/validation.json), ADR-022 in
[DECISIONS.md](DECISIONS.md), [MAP.md](MAP.md) and [PORT_MAP.md](PORT_MAP.md).
The [approved plan](ast-predicate-plan.md), [native planning checkpoint](ast-predicate-planning/README.md)
and [operator research](research/ast-predicate-operators.md) are preserved.

New predicates pass exact diff 1,554/1,554. Foundation 879/879, scalar 3,227/3,227,
transforms 2,081/2,081 and numeric 3,409/3,409 remain exact. All five gates pass
12/12. The foundation gate scans the shared production source: 5,042 Rust lines
against 4,907 configured native lines across eight sources. The six-line
predicate facade is verification only; generated bindings remain unchanged.

Typed factories preserve logical/BV types, raw caches, native ITE receiver-mode
validation bypass/identity and selected-branch symbolization, contexts, extra
children, partial errors, reference suppression, hashes and exact printers.
Public `search`/`extract_nodes` support the full graph. Native normal copied
references retain stale snapshots without registering their expression root;
explicit init reconnects updates. Two supplemental native scenarios record
that behavior, preserving the initial 1,552 cases as an exact byte prefix.

The independent Rust consumer covers all 46 kinds, new-kind search, expression
and MemoryAccess LEA handles, receiver modes/identity and updates. Its normal
dependency closure excludes Python/original/JSON. An empty-directory release
subprocess exercises 20,000 mixed predicate/logical/ITE/scalar/transform/reference
nodes on a 256 KiB stack, including iterative rendering/traversal/search,
duplication, unroll and release. Both consumer tests and locked fmt/clippy/
release checks pass. Locked workspace checks pass all 165 tests and release.

Old/shadow/new/kill-switch match 1,554/1,554 each; shadow compares all cases with
zero mismatches. Bridge timing is 2,707,100 ns original versus 2,288,733 ns Rust,
or 1.18x including JSON/PyO3 transport. Historical scalar 0.83x and transform
1.46x refer to different workloads; typed-core speed remains unmeasured.

Native revalidation matches the 1,341 planning scenarios ten times each over
five paired sequential histories, with 174,142 operations per run, 37 messages
and all 35 reachable selected init errors. Three unchanged original methods
run twice with 180 independent query checks; both supplemental cases run twice.
All 6,187 prior graph cases match retained native seams. Nineteen planning
artifacts stay byte-identical, with prior checkpoint documents retained before
their updates. The original is clean at its pin; all 39 source-lock and 15 native
inventory hashes match. Prior recordings, generated bindings and reports are
preserved; intentional checkpoint changes are itemized in validation.json.

The canonical map measures twelve adapters, all ported with no changed originals.
This is not a full C++ engine inventory or completed ARM instruction execution.
Load rust-anything on continuation and prepare the next bounded source-derived
plan before implementing another graph/engine family. ASSERT/COMPOUND/DECLARE/
FORALL/LET/STRING and arrays, symbolic/path/taint engines, Context/callbacks, IR
and ARM execution remain open. Solver/LLVM and additional platforms need separate
decisions. Positive-width acyclic graphs, ordinary allocation and existing
pointer-order/error-progress exclusions remain the current domain.
