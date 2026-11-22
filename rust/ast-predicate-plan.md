# Comparison, logical and ITE AST extension plan

ADR-021 is the native planning checkpoint following ADR-020's completed
thirty-kind shared graph. This proposes **one sixteen-kind extension**;
Rust implementation awaits approval. The original remains pinned to
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Proposed unit and order

| Group | New kinds |
| --- | --- |
| Signed predicates | BVSGE, BVSGT, BVSLE, BVSLT |
| Unsigned predicates | BVUGE, BVUGT, BVULE, BVULT |
| Equality and logical composition | DISTINCT, EQUAL, IFF, LAND, LNOT, LOR, LXOR |
| Conditional selection | ITE, with scalar or logical branches |

These coupled kinds would bring the single shared graph from 30 to 46 kinds.
They add no unresolved node-kind or solver dependency. A concrete boolean-only
implementation would lose handles, logical types, references and mutable caches.

The [fresh analyzer](ast-predicate-planning/analysis.json) ranks `numeric.py`,
`concrete_cpu.py`, `ast_predicate.py`, `ast_bitvector.py`, `ast_transform.py`,
`ast_foundation.py`, then earlier value/variable/mode/CPU adapters in
`start_here`. All except `ast_predicate.py` are already implemented. Package
`reference` has twelve ready, wave-zero Python adapters; the new adapter exposes
one bridgeable `scenario(str)->str` function. This dependency order measures
observation adapters rather than the underlying C++ graph.

| Wave | Disposition |
| --- | --- |
| Prerequisites, complete | Numeric/modes/variables, shared values/CPU facade and the thirty-kind AST/reference graph. |
| Next single implementation unit | These sixteen kinds: factories/overloads, logical status, evaluation, caches/hash/depth/parents, mutation/errors, references/copies/unroll and all three printers. |
| Later graph families | ASSERT, COMPOUND, DECLARE, FORALL, LET, STRING and arrays as required for accepted ARM execution; separate characterization plans. |
| Later engines | Symbolic/path/taint, callbacks/Context, instruction effects, IR and ARM execution. |
| Separate decisions | Solver/LLVM, additional release platforms and whole-library cutover. |

No UI/editor unit needs keeping in the accepted slice. Original tests/runtime
and unrelated architecture execution remain reference-only. The analyzer marks
`triton` and local oracle modules as dependencies with fit `unknown`. They are
verification infrastructure, not proposed production dependencies. No verified
crate replaces Triton's observable AST. Extend the existing std/num-bigint/
num-traits implementation; no new registry dependency or hand-written solver
substitute is proposed.

## Shared implementation boundary

After approval, bridge `ast_predicate.py` into `rust/ast-predicate-unit` as a
verification-only facade following `ast-transform-unit`. Its `src/port.rs`
imports the same `ast-foundation-unit/src/port.rs` source. Leave generated
bindings tool-owned; do not depend on another generated PyO3 crate. Production
callers continue through `ferriton-ast-foundation-core`.

Extend NodeType/NodeKind, init/hash/render/parser dispatch and typed AstContext
factories in that single model. Expose binary and collection LAND/LOR/LXOR;
preserve context distinctions. Rust collection inputs may share slice APIs
where vector/list semantics agree; verification retains both native overloads.
Keep node/expression/context identity and real MemoryAccess LEA handles. Reuse
the established raw evaluated-value numeric boundary and signed arithmetic.

Read [operator research](research/ast-predicate-operators.md),
[ownership](research/ast-graph-ownership.md) and
[shared contracts](research/ast-shared-contracts.md) first. Analyzer typing risks
at `reference/ast_predicate.py:28`, `:30` and exception risk `:26` concern
observation transport; actual native risks have file/line citations in the
operator research and complete source error inventory.

## Observable contract and risks

- Preserve finite acyclic graphs, sharing, mixed contexts, ordinary allocation
  and valid UTF-8 on the current Windows host. Scalar operands/results have
  widths 1..512. INTEGER remains metadata. Logical nodes differ from one-bit BV.
- All factories except ITE allocate/init/collect regardless of optimization or
  constant-folding modes. Do not add constant comparison, self-equality,
  repeated-operand, double-negation or same-branch simplifications.
- ITE uses the **receiver's modes** to return an existing branch when either
  AST_OPTIMIZATIONS or CONSTANT_FOLDING is on and its condition is nonsymbolized.
  This happens before logical-condition, branch-width and branch-type validation.
  Preserve success with nonlogical conditions, unequal-width branches and mixed
  logical/scalar branches on this native path. Preserve selected handle/context.
  Symbolized conditions still reach validation.
- Binary nodes inherit the first operand context; LNOT inherits its operand and
  ITE its condition. Collection LAND/LOR/LXOR use receiver context, require two
  children and never return singleton identity. Preserve binary/vector/list
  overloads and all four optimization/folding combinations.
- Comparison/EQUAL/DISTINCT validate the first pair's widths and use raw u512
  caches. Signed predicates reuse modular sign extension without masking high
  bits first. Preserve raw bits through bit 511 with declared sign clear/set.
  Logical/scalar width-one comparison is accepted.
- ITE is symbolized for a symbolized condition; otherwise only the chosen
  branch controls that flag. All children contribute parents/depth, including
  extras and unchosen branches. Existing scalar factories may fold the resulting
  nonsymbolized node even when its unchosen branch contains variables.
- Preserve init/error ordering. Comparisons/IFF/ITE validate before ordinary
  cache writes; LAND/LOR/LXOR/LNOT reset/partly accumulate caches before a late
  logical-kind error. Validate every child after a decisive AND/OR value; retain
  prior parent writes and stale hash. LNOT evaluates its first child but validates
  every extra child.
- Fixed-arity kinds evaluate/print only required-prefix children; extras affect
  hash/depth/parents and usually symbolization. Preserve positional versus
  commutative hashes and levels 511/512/513. Duplicate/unroll rewire edges without
  initialization; partial invalid caches survive.
- References cache logical status. Replacing logical true with BV(1,1) triggers
  updates despite equal evaluation/width. Equal observable properties can instead
  suppress updates and leave stale hash/depth. Preserve committed roots/children,
  downstream errors and recovery.
- Keep exact SMT/Python/Pcode text, including equal infix signs for signed and
  unsigned comparisons, IFF/LNOT parentheses, and n-ary XOR's chained
  `bool(P) != bool(Q) != bool(R)`. Native evaluation remains parity.

Width-zero scalar execution, arrays, allocation failures, raw pointer/null UB,
cycles, address-dependent parent-vector order, simultaneous failing-ancestor
order and insufficient-arity printing retain prior exclusions. Error caches are
observations, not permission to execute arbitrary invalid scalar widths. No
normalization, intentional difference or numeric tolerance is proposed.

Native sibling update progress before an ancestor throws is address-dependent
even if only one branch fails. The initial reference suppression fixture mixed
a successful reference sibling with a failing LNOT and observed different
logical/depth/hash caches. The final corpus separates a successful reference
chain from a single-path LNOT error/recovery case. Independent equivalent roots
also avoid inheriting their own parent edges during expression replacement.
No recorded Rust expectations were changed and no output was normalized.

## Native evidence

[Reproduction](ast-predicate-planning/README.md),
[coverage](ast-predicate-planning/coverage.json) and
[validation](ast-predicate-planning/validation.json) retain **1,341 scenarios**
run twice with exact agreement, **174,142 operations per run** and **37 native
messages**. All 35 reachable selected init errors are observed; eleven array
branches and allocation failures are deferred. Two additional messages concern
shared child-index/null setter failures.

Four further complete sequential paired replays compare against the initial
outputs exactly: ten native executions per scenario in total. This checks
allocation-history effects as well as immediate paired agreement.

Coverage includes widths 1..512; exhaustive comparison pairs at widths 1..4;
logical truth tables at arities 2..5; three printers; overloads/contexts/modes;
symbolic repeated operands; ITE pre-validation identity and branch symbolization;
raw caches through bit 511; references/logical transitions; partial errors/copy/
unroll/recovery; ancestor init; and all sixteen depths 511/512/513. Native search
filtering for new kinds remains for the implementation consumer: the retained
transport filter accepts only foundation kinds. Children extraction traverses
new kinds. No deep native lifetime claim is added by these bounded probes.

Three unchanged original methods run twice with architecture fixtures changed
to AArch64: evaluator `test_iff`/`test_logical` and simplification `test_ite`.
Capture contributes 168 operations and 180 independent Python/C++ query checks
across both runs. The oracle has no solver support. Whole representation test
fixtures use deferred kinds and are not claimed as unchanged-method coverage.

All 879 foundation, 3,227 scalar and 2,081 transform recordings match their old
and new native seams: **6,187 prior cases**. All 266 baseline artifacts remain
byte-identical; the prior canonical map is retained in `prior-PORT_MAP.md` while
its current version is regenerated. Rust implementations/configuration, prior
recordings/generated bindings and previous reports are unchanged. All 39
source-lock and 15 native inventory hashes match; the original is clean at its
pin. No fresh Rust gate/diff/benchmark is claimed for native planning.

## Implementation completion checks

1. Claim this single implementation unit after approval; bridge and record
   generated inputs plus `ast-predicate-planning/inputs.jsonl` before Rust edits.
   Preserve old observations/recordings; leave generated bindings tool-owned.
2. Extend the one shared model and only necessary shared numeric helpers. Add
   focused Rust tests for the derived rules, errors/caches/references/printers.
   No unsafe ownership shortcut or placeholder.
3. Require exact full diffs and gates for new predicates, transforms, scalar,
   foundation and numeric. The foundation gate scans actual shared production
   source; include native AST/context/header and all three printers in source
   accounting. Preserve corpus/error checks; run each failed gate's fix.
4. Link a plain external Rust consumer composing these sixteen kinds with the
   previous thirty, expressions and MemoryAccess LEA handles. Verify logical
   references, new-kind search, collection/symbolic identities and ancestor
   updates. Exclude Python/original/JSON from its production closure. Exercise
   iterative render/traverse/duplicate/unroll/release at depth 20,000 on 256 KiB
   in an empty-directory release subprocess, including ITE/logical/scalar/
   transform/reference compositions.
5. Benchmark with bridge costs included and replay the full new corpus under
   old/shadow/new/kill-switch. Report regressions; transport timing does not
   establish typed-core speed. Retain historical scalar 0.83x and transform
   1.46x as separate workload measurements.
6. Pass locked workspace and standalone-consumer fmt/clippy/tests/release;
   revalidate native/preservation evidence; refresh canonical map/ADR/MAP/HANDOFF
   and stop at this unit's implementation checkpoint.

Approval of this sixteen-kind plan, including native ITE validation-bypass/type
behavior, is required before bridge/record/Rust implementation. ADR-021 records
native planning, not implementation approval or whole-library cutover.
