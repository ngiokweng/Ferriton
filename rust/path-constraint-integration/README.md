# PathConstraint implementation checkpoint

ADR-027 implements the approved native `PathConstraint` value object in the
single shared source `../ast-foundation-unit/src/port.rs`. The binding-free
`ferriton-ast-foundation-core` target exposes exactly that implementation.
`../path-constraint-unit` is a generated Python verification bridge with a thin
`src/port.rs` facade; there is no second graph or new registry dependency.

The public API adds `PathConstraint` with `new`/`Default`, value `Clone`,
`assign_from`, append, read-only branch access, fallible source/taken/predicate
and multiple-branch queries, and comment/thread accessors. Private-field
`BranchConstraint` exposes `is_taken`, source/destination addresses and a
borrowed shared predicate. Copies own separate containers/metadata while
retaining mutable AST identity. The predicate getter returns a strong handle;
branch ownership adds no AST parent. Safe Rust borrows exclude simultaneous
mutable/immutable self-assignment; the verification seam covers native
self-assignment by taking a value snapshot before replacement.

Only null predicates are rejected on append. Native first-taken order,
all-false/empty errors, full-u64 addresses, full-u32 thread IDs (default
`u32::MAX`), and length-aware UTF-8/NUL comments are preserved. No PathManager
filtering, predicate truth/category check or uniqueness restriction is added.
Five focused model tests cover all five exact errors, insertion atomicity,
first-taken ordering, metadata, shared mutation and ownership release.

## Verification

The new diff is **891/891**, with **12/12 gate checks**. All seven retained
corpora total **12,310/12,310** exact matches and pass their seven 12-check
gates. All eight generated shadows pass default/old/shadow/new/kill-switch:
40 mode runs with zero mismatches. Locked workspace tests pass **330** tests;
the separate pure consumer passes four more tests.

The bridge-inclusive observation benchmark measured 199,129.85 ns per native
adapter call and 101,132.14 ns per Rust call, **1.97x**. These are complete
recorded observation workloads, not a direct-getter or instruction-execution
microbenchmark. Exact values are retained in `bench.json`.

Native behavior was recorded before Rust edits. The immutable recording has
891 cases: the 662 planned native scenarios, generated transport cases and
18 inputs captured while running the five original getter method bodies and
16 malformed transport requests. The methods run unchanged, twice each,
against the documented direct-native replacement fixture; original x86
`setUp`, processing, manager and solver tests are not claimed. The same methods
and transport assertions are replayed through Rust in `original_getters.py`.
The adapter encodes native per-operation exceptions as data; the independent
native inventory checks all five exact messages in addition to bridge gate.

`validation.json` is the final machine-readable checkpoint. It audits eight
12-check gates and exact diffs for the new unit and retained foundation,
bitvector, transform, predicate, statement, array and numeric corpora. It
also records default/old/shadow/new/kill-switch replay, the bridge-inclusive
benchmark, locked workspace and consumer checks, source/DLL fingerprints,
native repetitions and preservation of previous artifacts. No recording,
normalization, tolerance, generated binding or previous report is changed to
obtain a pass.

The standalone `consumer/` workspace depends on the existing pure core only;
its normal dependency graph has neither PyO3 nor serde_json. Four tests cover
all 63 taken-flag combinations at lengths 0..5, all 512 scalar widths,
nonlogical categories, metadata boundaries, copying, variable/reference
updates and ownership. Its release executable runs from an empty directory
and releases three independent 20,000-deep mixed arithmetic/reference graphs
on a 256 KiB thread stack: final constraint drop, assignment from empty, and
final getter-handle drop. It drains unowned native depth anchors through
`AstContext::garbage`; the existing anchor policy is retained.

The sibling source-built `rust-anything/target/debug/rust-anything.exe`
(resolved path and SHA-256 in `tool.json`) honors the existing native
`size_sources`. Retained foundation/numeric size checks use those configured
sources. The installed tool's earlier adapter-only size findings remain
historical evidence in ADR-025; no gate is waived.

The generated bridge is a member of the existing root workspace. Its gate
prints the tool's per-package lockfile advisory; the authoritative root
`Cargo.lock` contains the new local package and is exercised by every locked
workspace check. Existing lockfile package records are unchanged.

## Reproduction

From the Ferriton root, after the pinned native oracle has been built as
documented in `../path-constraint-planning/README.md`:

```powershell
python rust/path-constraint-integration/verify.py --checks all
```

This refreshes gates/diffs, benchmark, shadows, locked Cargo checks, native
histories and the pure release consumer. Without `--checks`, the verifier
audits saved reports/artifact hashes, repeats the 662 native scenarios ten
times each, runs the empty-directory release consumer and refreshes the map.
Original test/reference files and historical recording files remain exact.
`before.zip` and `baseline.json` retain the 813 pre-implementation artifacts;
`production.diff` shows only additions to the shared implementation.

This checkpoint retains the existing finite acyclic, native-defined, normal
allocation domain. Arbitrary invalid UTF-8, cycles, allocation failure,
non-Windows targets and universal equivalence are not claimed. PathManager,
Instruction effects, symbolic state, taint, callbacks/Context, IR/ARM execution
and solver/LLVM services remain later units. Stop at this implementation
checkpoint before selecting another unit.
