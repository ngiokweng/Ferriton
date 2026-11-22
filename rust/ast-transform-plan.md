# Bitvector transform AST extension plan

Native planning checkpoint ADR-019 continues the completed ADR-018 scalar
operators. This plan proposes **one seven-kind extension** to the existing
graph; Rust implementation awaits approval. The source remains pinned to
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Next unit and order

| Group | Proposed new kinds |
| --- | --- |
| Byte permutation and rotation | BSWAP, BVROL, BVROR |
| Width and composition | CONCAT, EXTRACT, SX, ZX |

The completed foundation/scalar graph has 23 kinds. This coupled unit would
bring it to 30. Rotation with SYMBOLIZE_INDEX_ROTATION expands into the already
implemented BVSMOD/BVSUB/BVSHL/BVLSHR/BVOR. Concat/extract simplifiers use the
existing references and the seven new kinds. There is no missing node-family
dependency to approximate with a concrete-only implementation.

The [analyzer](ast-transform-planning/analysis.json) ranks `numeric.py`,
`concrete_cpu.py` and `ast_bitvector.py` first (all implemented), followed by
`ast_transform.py`. It is a ready, wave-zero Python adapter with one bridgeable
`scenario(str)->str` function. Package `reference` contains eleven adapters;
ten have ports. Its Python dependency order is not the native C++ dependency
order: all adapters hide native calls. The dynamic-typing/exception samples at
`reference/ast_transform.py:27`, `:29`, `:31` concern observation transport;
the source-cited [operator research](research/ast-transform-operators.md)
identifies the actual migration risks.

| Wave | Disposition |
| --- | --- |
| Prerequisites | Verified numeric/modes/variables/shared values/concrete CPUs and the 23-kind AST/reference graph. |
| Next implementation unit | These seven kinds, overloads, factories/modes/identity, reference-aware simplifiers, initialization caches/hash/depth, mutation/error state and all three printers. |
| Later graph families | Comparisons, logical operations, ITE, and strings/let/quantifiers/arrays as required by accepted ARM execution. Each needs separate characterization and approval. |
| Later engines | Symbolic state/path/taint, callbacks/Context, AST-bearing instruction effects, IR and ARM execution families. |
| Separate decisions | Solver/LLVM services, additional release platforms and whole-library cutover. |

There is no UI/editor unit to keep in the accepted slice. Original tests and
unrelated architectures remain reference infrastructure. The analyzer's
`unknown` dependencies are `triton` and the local native oracle modules. They
are verification infrastructure, not proposed production dependencies. No
verified drop-in crate replaces Triton's observable AST. Extend the existing
application implementation, using its existing std/num-bigint/num-traits and
core dependencies; no new registry dependency is proposed.

## Shared implementation and API

After approval, bridge `ast_transform.py` into `rust/ast-transform-unit` as a
verification-only facade following `ast-bitvector-unit`. Its `src/port.rs`
imports the **same** `ast-foundation-unit/src/port.rs` source by path and exposes
the scenario entry. Keep generated bindings tool-owned, and do not depend on
another generated PyO3 crate. Production callers continue through
`ferriton-ast-foundation-core`; preserve NodeHandle, context, expression and
MemoryAccess identity rather than introducing a second graph.

Add the seven NodeType/NodeKind variants, init/hash/printer/parser dispatch,
typed factories and simplifiers to that shared source. The public surface must
distinguish u32 and AST rotation counts and binary and collection concat
construction; collection identity and receiver-context behavior are observable.
Use ordinary Rust slices/collections for vector/list inputs whose native
semantics are the same, while retaining distinct native fixtures in verification.
Keep references/parents/copy/unroll/retention/release in the existing model.

Read [ownership](research/ast-graph-ownership.md) and
[shared contracts](research/ast-shared-contracts.md) before implementing. Extend
the current numeric boundary only if necessary; it already preserves raw u512
caches. New graph-specific cache/width behavior must not be silently normalized
through `BitVector::new` or discarded by a checked numeric width constructor.
Do not change already recorded numeric behavior or duplicate signed arithmetic.

## Supported contract and risks

- Retain finite acyclic graphs with sharing, mixed contexts, normal allocation
  and valid UTF-8 on the current Windows host. Scalar operands have widths
  1..512; INTEGER is the existing metadata kind and may hold full u512 payloads.
  BSWAP succeeds on positive byte-aligned widths. Normal successful
  concat/extract/extension results have positive widths at most 512.
- Rotation u32 overloads ignore SYMBOLIZE_INDEX_ROTATION. The AST overload
  snapshots the evaluated count into INTEGER when the mode is off; count updates
  then do not propagate. With it on, signed modulo and existing factories build
  a live graph. Preserve all eight mode combinations, low-u32 count conversion,
  full INTEGER text/hash, raw OR inputs and nested width-error precedence.
- Full-width EXTRACT and zero-bit SX/ZX return the original handle regardless
  of modes. Singleton collection CONCAT likewise returns its element. BSWAP
  has no constant-folding branch. CONCAT initializes before folding, and folds
  before simplifying. Receiver context and operand context can differ.
- Simplifiers dereference real expressions and inspect nested CONCAT,
  EXTRACT and SX/ZX. Structural equality, contiguous ranges, operand order,
  gaps/overlap, identity, parent cleanup and single-bit extraction exceptions
  matter independently of evaluated value.
- Concat shifts/ORs raw cached values without a final width mask; SX tests the
  entire high portion for sign extension, and ZX masks to its new width. Preserve
  the observable consequences of unmasked BVOR inputs.
- Native SX/ZX use **u32 wrapping addition** for extension plus operand width.
  Accept full-u32 arguments whose wrapped result is 1..512, including
  `0xffffffff + 8 -> 7`; record normal oversized errors and partial caches.
  Mutation's INTEGER slots retain full u512 payloads but convert only their low
  u32 for evaluation. Printers can expose the full payload or a narrowed value.
- Preserve committed child installation, cache writes before errors, stale hash,
  repeated init and extra-child effects. Failed CONCAT can change size/depth/
  symbolization before error; failed EXTRACT can also change evaluation; failed
  SX/ZX change size first. Valid-arity printer errors remain observations.
  Invalid cached widths still use native fixed-u512 mask/shift semantics; an
  observed width `0xffffffff` has mask/value zero. Do not allocate a BigUint
  mask with that many bits when rendering or querying an error snapshot.

Width-zero scalar construction/execution, including extension wrapping to zero,
is excluded: native rotation can divide by zero and BSWAP can loop for an
unbounded duration. Observe invalid-width caches after supported native errors,
but do not use those transient states as new successful scalar operands. Arrays
and their error branches, allocation failure, raw pointer/null undefined
behavior, caller-created cycles, address-dependent parent-vector order,
simultaneous failing-ancestor ordering, and printing a child vector shorter
than its required arity retain prior exclusions. No normalization, intentional
difference or float tolerance is proposed.

## Native evidence

[Reproduction instructions](ast-transform-planning/README.md),
[coverage](ast-transform-planning/coverage.json) and
[validation](ast-transform-planning/validation.json) retain the original's exact
observations. Every explicit scenario runs twice with exact agreement. There
are **1,870 scenarios and 75,817 operations per run**, with 17 distinct native
errors. All thirteen reachable selected initialization errors are observed;
shared INTEGER/child errors and nested BVSMOD errors are also retained. Coverage
includes every source width 1..512, all 64 aligned BSWAP widths and 448
misalignments; extension result widths 2..512; concat widths 2..512 through
binary/vector/list forms; all three representations; mode-dependent rotation
construction/updates; identity/simplification; raw-cache composition; INTEGER
narrowing; error recovery; references, duplicates, contexts and levels
511/512/513 for all seven kinds.

Twenty unchanged original test methods are captured twice: evaluator BSWAP and
rotations, four division/remainder methods previously requiring SX/ZX, and
thirteen in-domain simplification methods. Native Python query projections are
independently checked against the C++ observation helper. The native build has
no solver support; solver assertions are not claimed. Original instruction-
execution and solver/callback-only tests remain outside this checkpoint.

Both retained native seams and this new seam agree on all 879 foundation cases
and 3,227 scalar cases. The planning baseline preserves 180 existing artifacts,
including every prior Rust implementation/configuration/corpus, generated
bindings and the historical reference map. All 39 source-lock hashes match;
the original worktree is clean at its pin. Prior Rust gates remain historical.

## Implementation completion checks

1. Claim this single implementation unit, bridge the new adapter, then record
   its generated and explicit workloads before Rust edits. Preserve all previous
   recordings and observations. Generated bindings remain unchanged by hand.
2. Extend only the single shared model and any required already shared numeric
   helper. Include focused Rust tests for each derived rule above and the
   original's error/cache ordering. No unsafe ownership shortcut or placeholder.
3. Require exact full diffs and gates for the new unit, scalar unit, foundation
   and numeric unit. The foundation gate must scan the actual shared production
   source, not only the tiny facade. New native size sources should include
   AST/context, collection-template header and all three printers; retain prior
   accounting and corpus/error checks. Run each failed gate's prescribed fix.
4. Link a plain external Rust consumer creating all seven kinds and symbolic
   rotation expansions together with existing nodes, expressions and real LEA
   handles. Check its production dependency closure excludes Python/original
   runtime and verification transport. Exercise iterative render/traverse/
   duplicate/unroll/release for depth 20,000 on a 256 KiB stack in a subprocess,
   including rotation, width-preserving transform compositions and references.
5. Run the bridge benchmark and full old/shadow/new/kill-switch corpus replays;
   report slowdown if measured. Migration is the goal; a JSON/PyO3 timing does
   not establish typed-core performance. Keep the prior 0.83x limitation visible.
6. Pass locked workspace fmt/clippy/tests/release checks; repeat this native
   verifier and baseline/source preservation checks. Regenerate the canonical
   port map, update ADR/MAP/HANDOFF, and stop before another graph/engine family.

Approval of this concrete seven-kind plan, including its wrapped-positive
extension domain and completion checks, is required before bridge/record/Rust
implementation. ADR-019 records completed planning, not implementation approval.
