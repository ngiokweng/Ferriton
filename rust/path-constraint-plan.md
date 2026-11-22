# Native PathConstraint value-object port plan

Planning checkpoint: 2026-11-21, ADR-026. Original oracle: Triton
`0ff0315021c416995e169334b25eb84f818caaeb`. This proposes one Rust implementation
unit after the completed 55-kind AST/array checkpoint. It does not authorize or
claim that implementation.

## One bounded unit and dependency order

Implement the native `PathConstraint` value object on the existing shared graph:
ordered branch metadata, comment/thread fields, copy/assignment, exact fallible
getters, and strong shared predicate ownership. The native class needs only AST
handles and primitive values; unlike `PathManager`, it has no Instruction,
SymbolicEngine, Context, callback or solver dependency. The source-derived
[contract research](research/path-constraint-contracts.md) refines the formerly
combined path-management prerequisite accordingly.

Follow the established shared-source pattern: add the value object and its
verification-only scenario operations to
`rust/ast-foundation-unit/src/port.rs`, so the existing binding-free
`ferriton-ast-foundation-core` exports the same types without Python/JSON.
Generate `rust/path-constraint-unit` from `rust/reference/path_constraint.py`
only after this plan is approved. Its `src/port.rs` must be a thin verification
facade compiling the same shared implementation, like the existing AST
facades; leave generated bindings tool-owned. Do not create another graph or
reimplement existing AST operators. No registry dependency is proposed.

The implementation sequence is:

1. Bridge the adapter and record this native corpus before any Rust edit.
2. Add the value type, tests and verification operations to the shared model.
3. Build, reach exact diff, benchmark including the bridge, generate the shadow,
   exercise all modes and pass gate; retain the existing graph corpora.
4. Verify public typed APIs with a binding-free external consumer and locked
   workspace checks. Update the map and stop at this one-unit checkpoint.

Subsequent work remains separately planned: Instruction/effect contracts and
PathManager algorithms integrated with symbolic state, followed by taint and
ARM semantics/IR. This unit completes only the native value object.

## Measured analyzer boundary

[analysis.json](path-constraint-planning/analysis.json) finds one package,
15 Python adapters and no parse failures, UI, keep or blocked adapter units.
All are wave 0 because the adapters are observation facades. Its `start_here`
order is numeric, concrete CPU, array, path constraint, predicate, statement,
scalar bitvector, transform, foundation and architecture values; all except
path constraint are already ported. This is not a C++ dependency inventory or
evidence of instruction execution coverage.

The analyzer marks `triton` and the native oracle modules, including
`-path-constraint-oracle`, with crate fit `unknown`. These are existing test
oracles, not proposed production dependencies. The application-specific native
value contract has no selected drop-in crate; port its small source algorithm
with std `Vec`, `String`, integers and the already verified `NodeHandle`.
Solver/LLVM dependency fit remains unresolved and outside this unit. Original
Python tests/scripts and x86/RISC-V execution stay reference material.

## Native contract and risks

The full research has source citations; the implementation must read at least:

- `../Triton/src/libtriton/engines/symbolic/pathConstraint.cpp:17-39`:
  default undefined thread ID is `u32::MAX`; copies own separate vector/comment
  values while retaining the same predicate pointers; destruction releases
  branch ownership.
- `pathConstraint.cpp:43-51`: append rejects null before mutation and otherwise
  keeps the supplied flag, addresses and AST unchanged. It checks neither
  logical category nor evaluated truth, width, symbolization, source/destination
  consistency, uniqueness or number of taken branches.
- `pathConstraint.cpp:55-87`: source, taken address and taken predicate return
  the first taken branch in insertion order. All-false and empty vectors throw;
  multiple-branch status tests length only, with its own empty error.
- `pathConstraint.cpp:91-108` and
  `includes/triton/pathConstraint.hpp:46-101`: full `u32` thread IDs, full `u64`
  addresses, length-aware string metadata and the read-only branch container.
- `bindings/python/objects/pyPathConstraint.cpp:120-145,173-209,219-229,295-301`:
  wrapper snapshots/share semantics and its narrower NUL-terminated comments.
  This unit preserves the native UTF-8 string contract, not that wrapper's NUL
  truncation; arbitrary invalid UTF-8 bytes remain an explicit exclusion.
- `rust/ast-foundation-unit/src/port.rs:345-368,628-660`: use existing shared
  identity and iterative release, rather than cloning graphs or adding parent
  edges for external owners.
- `../Triton/src/libtriton/engines/symbolic/pathManager.cpp:155-253`:
  downstream path derivation/filtering is separate. Do not introduce its
  logical/mode checks into `PathConstraint::addBranchConstraint`.

Suggested API: private-field `BranchConstraint` records with read-only getters;
`PathConstraint::{new, default}`, value `Clone`, `assign_from`,
`add_branch_constraint(..., Option<&NodeHandle>) -> Result<(), String>`, a
read-only branch slice, fallible source/taken/predicate/multiple queries, and
thread/comment getters/setters. Return a cloned handle from the predicate
getter. The optional append argument exists to reach the native null error;
successfully stored branch predicates stay non-null. Preserve all five native
error messages exactly.

Branch flags and addresses are snapshots independent of later AST evaluation.
Node mutation and expression-root replacement must remain visible across
constraint copies, while appended branches and metadata changes stay local to
each copy. Keeping or copying a branch adds strong ownership without adding an
AST parent, changing a hash or reconstructing a node. Assignment must release
replaced predicates and handle self/empty assignment consistently.

## Native evidence captured before implementation

[Native validation](path-constraint-planning/validation.json) passes 662
scenarios with 8,270 operations per run, ten byte-identical native executions
per scenario. It covers all widths 1..512, all 63 taken-flag combinations for
lengths zero through five, address/thread boundaries, UTF-8/NUL/long comments,
null errors, copies, self/replacement assignment, mutable aliases, expression
references, mixed contexts, modes and staged release of all owners.

All 55 actual native AST enum kinds are retained as predicates in each of the
three printer modes, including zero-width/string/array nodes. Native insertion
does not filter those categories. Every one of the five throw sites is reached
and its exact message retained. Null append preserves the preceding state.
Copy/getter/assignment fixtures independently assert identity, field values,
hash/parent behavior and weak lifetime release.

Five getter test method bodies from the original `test_path_constraint.py`
run unchanged twice. Their documented replacement fixture creates two native
branches `(true,17,108,true)` and `(false,17,23,false)` directly; schema-only
adapters forward native getter results. The original x86-processing `setUp`,
solver queries, Context/PathManager behavior and full original suite are not
claimed. See [original-tests.json](path-constraint-planning/original-tests.json).

All 8,901 retained AST recording cases replay byte-for-byte through the extended
native seam: foundation 879, scalar 3,227, transform 2,081, predicate 1,554,
statement 994 and array 166. The original stays clean at the pinned commit;
39 existing source-lock hashes, 17 compiled native fingerprints, four further
source/test inventory hashes and the retained DLL digest are verified.
The 793-artifact baseline checks production source, manifests/lockfiles,
recordings, bindings and previous reports for exact preservation; only named
checkpoint/index documents may change.

The finite acyclic graph and native-defined allocation domain remain in force.
No cycles, malformed native pointers, raw parent-pointer ordering, arbitrary
invalid UTF-8, allocation failure, non-Windows target or universal equivalence
claim is added. No normalization, tolerance or intended behavior change is
proposed. Native evidence is not a Rust diff, benchmark or gate.

## Required implementation verification and checkpoint

The new unit must pass every gate check, exact recorded diff and all four shadow
modes (default/shadow/old/new); report bridge timing and honor its verdict.
Focused Rust tests must reach the five errors, first-taken and all-false rules,
all metadata boundaries, independent containers/shared predicates, mutation,
copy/assignment release and getter ownership. A typed consumer must link the
binding-free core only, cover these operations and release a 20,000-deep graph
on a 256 KiB stack in a release subprocess.

Retain exact foundation/scalar/transform/predicate/statement/array and numeric
diffs; run their gates plus locked workspace fmt/check/clippy/tests/release and
the standalone consumer. Do not edit old recordings or generated wrappers to
make those checks pass. The incoming array checkpoint reports size-ratio-only
failures for foundation and numeric with the installed tool: those compare
shared Rust with short observation adapters. Earlier successful checkpoints
used the existing source-built
`../rust-anything/target/debug/rust-anything.exe`, which honors their configured
native `size_sources`. Use the documented executable and record its fingerprint
when revalidating; any remaining failed check is a blocker to a complete gate
claim, not grounds for silently bypassing it or changing measured semantics.

Approval requested: this one native `PathConstraint` value-object implementation
and its shared-core verification boundary. Stop after it passes the stated
checkpoint, before selecting PathManager or engine implementation.
