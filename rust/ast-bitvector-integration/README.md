# Scalar bitvector AST implementation checkpoint

ADR-018 completes the 17-kind scalar operator extension on the shared AST
model. The new `ferriton-ast-bitvector` crate is a PyO3 verification facade;
the binding-free consumer calls the same implementation through
`ferriton-ast-foundation-core`.

The new unit passes its gate 12/12 and exact diff 3,227/3,227. The retained
foundation passes 12/12 and 879/879; the numeric unit passes 12/12 and
3,409/3,409. No known differences or numeric tolerances are configured. Focused
Rust tests cover all 17 operators, mixed-width BVOR raw-cache composition,
full-width shift-factory checks, folding and graph integration.

The external consumer builds every added node kind and composes references,
expressions, values and the existing AST. Its normal dependency tree contains
no Python/PyO3 or JSON transport. In a subprocess with a 256 KiB stack, unary,
binary and reference graphs at depth 20,000 passed rendering, duplication,
traversal and release. The old, shadow, new and kill-switch replays each match
3,227/3,227 cases; shadow performs 3,227 comparisons with zero mismatches.

Native revalidation passed all 2,137 scenarios twice with exact agreement
(125,431 operations per run and 33 observed native messages). All 879 retained
foundation cases agree across both native observation seams. The pinned
original is clean and all 39 source-lock hashes match. Workspace formatting,
locked clippy, tests and release build pass.

The bridge benchmark measured 488,682 ns/call for Python and 590,219 ns/call
for Rust (0.83x). This includes JSON and PyO3 transport and is not a typed-core
benchmark; do not claim a speedup from this measurement.

The planning snapshot contains 150 artifact hashes. 143 still match byte for
byte. Six differences are expected implementation changes: the AST and numeric
port sources, their regenerated diff histories, and the workspace manifest and
lockfile. The seventh is the historical
`reference/rust/PORT_MAP.md`, regenerated with the current mapper while
temporarily excluding this unit so it continues to describe the 9/10 state.
Its bytes differ from the earlier snapshot; the current canonical
[`PORT_MAP.md`](../PORT_MAP.md) reports 10/10.

The accepted finite-acyclic graph domain and deferred families remain as listed
in [the plan](../ast-bitvector-plan.md). No solver/LLVM capability or ARM
instruction execution was added. Stop at this checkpoint and get approval
before preparing the next graph-family plan.
