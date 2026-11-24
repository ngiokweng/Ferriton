# Callback-aware register symbolization

Claim `codex-register-symbolization-plan-2026-11-23` prepares ADR-070 after
ADR-069. This is one native planning checkpoint. Approve this concrete unit
before generating its Rust bridge or changing production implementation.

## Proposed unit

Add `ArmContext::symbolize_register` and the corresponding scoped
`CallbackContext::symbolize_register`, returning the existing `VariableHandle`.
Preserve native variable publication, concrete reads, both raw writes,
symbolic callbacks, nested allocations, consumed IDs and weak lifetimes.
Keep `symbolize_register_without_callbacks` and the standalone registry
seeding helper unchanged. Reuse existing crates and the shared AST graph;
no new production dependency is needed.

This is direct Context symbolization. It does not implicitly create instruction
effects or perform instruction-expression attachment. Memory symbolization,
memory/array/aligned/concretization allocation, callback-list or Context
lifecycle mutation, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate work.

## Analysis and order

The frozen [rust-anything analysis](register-symbolization-planning/analysis.json)
contains one package, `adapter` (order 1), and one ready wave-0 unit,
`register_symbolization.py`, using PyO3. It is the sole `start_here` candidate.
The adapter has no kept/blocked units or dependencies with unknown/missing
Rust fits. This classification covers the verification adapter; the complete
ARM execution/library migration still depends on the subsequent units above.

Read risk sites in
`register-symbolization-planning/adapter/register_symbolization.py:31-40`
before porting. The analyzer's high string-offset warnings concern selector
tuple lookup, not character slicing; preserve decoded selector strings.
The unordered-iteration warning concerns key-set equality, not key output
order. Preserve strict integer-token validation: booleans and floating-point
tokens cannot stand in for flags. Duplicate decoded keys follow Python's
last-value rule. Malformed requests return the exact invalid-request JSON
string. There is no regex matching in this adapter. The alias carried through
native observations is UTF-8 `outer 雪`.

## Source-derived stages

Read the [primary-source research](research/register-symbolization-contracts.md)
before implementation. Its citations use source pin
`0ff0315021c416995e169334b25eb84f818caaeb` and current Rust ownership seams.

1. Resolve the canonical parent and read the supplied register with callbacks
   before checking supplied mutability. An immutable attempt can therefore
   invoke a GET callback before failing. Release all internal borrows across
   callback dispatch.
2. Reserve and immediately weak-publish a REGISTER variable, using the
   supplied origin ID, width and alias. Create its zero-valued AST node and
   insert it with `zx_for_assign=false`, preserving parent high bits. A
   preservation read sees this published zero-valued variable and can create
   a different parent owner before insertion chooses that owner.
3. Validate and update the variable value using the concrete value captured
   by the first read. Perform the first raw write through canonical origin
   metadata. Its callback sees the updated variable before any outer
   expression ID has been reserved. Do not mask an oversized captured value
   to avoid the original error.
4. Run the existing staged REGISTER expression allocator with an empty
   comment. Reserve its ID before symbolic callbacks and publish only after
   success. Reuse the existing simplification traversal and allocation hooks;
   preserve nested state and independently consumed variable/expression IDs.
5. Validate the final root, assign canonical parent metadata, install the
   parent owner and capture its evaluated value. Perform the second raw
   write to that parent. Preserve owner changes and captured-value semantics
   when callbacks mutate an AST or fail. Ordinary Context writes also
   concretize symbolic state and are unsuitable for these two raw writes.
6. Keep the insertion root alive until return/unwinding, including through
   the second write. This differs from ADR-069's early temporary release.
   Return the outer variable, even when a replacement root no longer contains
   it. A live variable handle can outlive its AST node and then produce the
   exact dead-variable-value error. Concrete callback suppression remains
   set after a throwing callback; successful nested operations stay visible.

## Frozen native evidence

[Native results](register-symbolization-planning/native-results.json) and
[validation](register-symbolization-planning/validation.json) record the
measurements. The observer covers 1,368 scenarios: ARM32/AArch64; parent,
subregister, byte and flag destinations plus AArch64 immutable destinations;
optimized/unoptimized roots; absent/pre-existing symbolic state; two concrete
seeds, including nonzero preserved high bits; and 19 callback modes.

Modes include constant replacement, nested volatile creation, nested
symbolization during initial and preservation reads, the first write and
symbolic simplification, null/wrong-width returns, failures at both GET and
both SET stages, callback mutation of variable values and final owner ASTs,
and retries after concrete callback exceptions. Custom narrow ARM32 metadata
deliberately retains the physical register ID, exposing native oversized
variable-value errors. Immutable prepopulation uses a separate mutable `x1`.

Each scenario is observed once and compared with ten fresh native runs:
13,680 determinism comparisons plus 1,368 baseline calls. Four valid JSON
variants and 76 invalid requests bring the frozen transport corpus to 1,448
inputs. Every repeated run is checked against the finite model, which derives
74,992 explicit assertions across 28,928 observation rows per pass. It checks
counter consumption, publication stages, canonical write metadata, physical
and symbolic values, selected weak-owner lifetimes, partial failure and
suppressed retries. Intermediate AST traversal and unchecked fields remain
native regression evidence; this is not a complete equivalence proof.

Native unordered registries are observed by sorted ID membership. Callback
and trace order remain exact. No previous expectation, known-difference
waiver or float tolerance changes.

## Implementation and verification after approval

1. Copy the frozen adapter to a new reference, changing only its observer DLL
   path. Analyze and bridge that unit, then record all 1,448 frozen inputs
   before production edits. Keep the observer and recordings unchanged.
2. Implement the two Context APIs using the shared registry, AST context,
   callback-aware insertion reader, staged allocator and raw-write continuation.
   Add a small shared value-validation/update seam only if needed; preserve
   existing callback-free helpers. Never keep CPU, registry, AST or callback
   borrows across user code.
3. Add binding-free tests for both writes, prior-owner preservation,
   zero-valued publication during preservation reads, nested counters,
   exception timing, suppression, temporary-root lifetime and dead AST values.
   Supplement the frozen matrix with focused native/Rust witnesses for owner
   replacement/removal and caller-held borrow conflicts where needed.
4. Build, exact diff, benchmark, four shadow modes and gate this unit. Gate
   must pass before completion. Replay every retained adapter, check the
   locked workspace, update the measured map and stop after this one unit.

## Preservation and reproduction

The initial 3,743-file artifact boundary is preserved in 3,740 unchanged
files and three exact documentation before-images. Production Rust, Cargo
manifests/lockfile, earlier plans, generated bindings, recordings, source
locks and historical verifiers remain unchanged. Native checkout/binary
identities and all 39 source-lock entries are verified. The new inventory
also pins every researched native source used by this checkpoint.

All 37 retained adapters are rebuilt and freshly replayed against native code
and Rust: 45,792 cases in each. The isolated measured map preserves original
recording source pins and records source/manifest provenance. Workspace fmt,
locked offline all-target check, warnings-denied Clippy, 676 tests and release
build pass. These checks validate the retained implementation; this plan
claims no new Rust diff, gate, benchmark or source activation.

Reproduce from the repository root:

```powershell
python rust/register-symbolization-planning/build.py
$symbolizationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$symbolizationPythonRoot;$env:PATH"
python rust/register-symbolization-planning/verify.py
```

Phases are `native`, `workspace`, `retained`, `map` and `report`. Keep build
and DLL-loaded replay phases in separate processes. Evidence is written once;
subsequent runs reject changes. The report hashes the evidence, verification
sources, plan, research and current map/handoff/decisions.

## Approval checkpoint

Approve this bounded unit before bridge generation or production edits.
Allocation failure, ID wraparound, invalid private state, native invalidated
references, unsupported forged metadata beyond the stated fixtures, cyclic
graphs and unbounded callback recursion remain excluded. Existing Rust borrow
errors stay explicit. Solver/LLVM capabilities and the remaining whole-library
migration are separate decisions and checkpoints.
