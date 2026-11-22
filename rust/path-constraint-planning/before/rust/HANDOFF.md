# Handoff

ADR-025 and claim `codex-ast-array-2026-11-21` complete the approved
ARRAY/SELECT/STORE implementation. Stop at this verified unit checkpoint; no
next unit is selected.

Start with [ast-array-integration/README.md](ast-array-integration/README.md),
[ast-array-plan.md](ast-array-plan.md), ADR-025 in [DECISIONS.md](DECISIONS.md),
[MAP.md](MAP.md) and [PORT_MAP.md](PORT_MAP.md). Native characterization and
its pinned source evidence remain in [ast-array-planning](ast-array-planning/).

The one shared production graph now supports the 52 non-array kinds plus
ARRAY, SELECT and STORE, with array declarations. The production source remains
`ast-foundation-unit/src/port.rs`; the binding-free
`ferriton-ast-foundation-core` and the new verification facade compile the same
model. Array index metadata is full `u32`, arrays and stores have width zero,
SELECT is eight-bit, and addresses use the low 64 bits. Sparse memory is
excluded from AST hashes. STORE owns a copied snapshot; direct ARRAY writes
leave existing AST caches and stored snapshots unchanged.

The array unit passes exact diff 166/166 and gate 12/12. Shadow, old and new
modes each replay all 166 cases; shadow reports zero mismatches. The bridge
benchmark is 1.78x. Retained diffs pass for foundation 879, scalar bitvectors
3,227, transforms 2,081, predicates 1,554, statements 994 and numeric 3,409.
Retained foundation and numeric gates have one current failure each: the
rust-anything size ratio compares the shared implementation with a small Python
adapter. Their formatting, clippy, tests, build, API and recorded behavior
checks pass. Other retained AST facade gates pass.

The binding-free external consumer has seven passing tests, including public
array constructors, cache independence, low-64-bit lookup, and STORE snapshot
copying. Workspace formatting, locked workspace check/tests, consumer clippy
and release build pass. Solver/LLVM conversion, symbolic memory/execution
engines, callbacks/Context, IR and ARM execution remain open. Choose and approve
any further work separately.
