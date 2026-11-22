# Scalar bitvector AST extension plan

Native planning checkpoint completed under ADR-017; implementation completed
under ADR-018 on 2026-11-21. The user requested continuing after ADR-016's
six-kind AST/reference foundation. The scalar extension is implemented and
gated as recorded in [the implementation checkpoint](ast-bitvector-integration/README.md).
Original Triton remains pinned to
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Next unit and dependency order

Extend the **existing graph model** with 17 scalar bitvector operator kinds:

| Group | New kinds |
| --- | --- |
| Arithmetic | BVSUB, BVMUL, BVNEG, BVUDIV, BVSDIV, BVUREM, BVSREM, BVSMOD |
| Bitwise | BVAND, BVOR, BVNOT, BVNAND, BVNOR, BVXNOR |
| Shifts | BVSHL, BVLSHR, BVASHR |

Together with the six completed kinds this yields a bounded 23-kind model.
BVADD/BVXOR remain shared existing operations. Keep NodeHandle, AstContext,
SymbolicExpression and MemoryAccess identity and ownership in one model; do not
introduce a parallel AST or convert graph edges through JSON in production.

The [analyzer output](ast-bitvector-planning/analysis.json) ranks numeric.py and
concrete_cpu.py first, both completed, followed by ast_bitvector.py, the next
new seam. All ten Python adapters appear in package `reference`, wave zero;
opaque native dependencies make this unsuitable as a C++ dependency order.
Nine adapters have ports and unchanged recordings. The new seam has one
bridgeable `scenario(str)->str` export and is ready for a PyO3 verification bridge.

| Wave | State / next work |
| --- | --- |
| Prerequisites | Completed numeric/modes/variable/shared values, concrete CPUs and six-kind graph/reference foundation. |
| Proposed next unit | These 17 operators, all associated caches/parents/hash/printers, factory modes and integration into the existing graph. Include the checked raw numeric cache boundary described below. |
| Later graph families | BSWAP, rotations, extracts/extensions/concat; comparisons/logical/ITE; strings/let/quantifiers/arrays and AST-bearing instruction effects as needed by the accepted ARM scope. Re-plan each family from its source dependencies. |
| Later engine work | Symbolic state/path/taint/callbacks/Context, then IR and ARM execution families. |
| Separate decisions | Solver/LLVM capabilities, further platform builds and full cutover. |

## Implementation shape

After approval, bridge `ast_bitvector.py` into a new verification-only
`rust/ast-bitvector-unit` crate. Its `src/port.rs` exposes the scenario export
and loads the established model source as a public Rust module by path; it
does not depend on another generated PyO3 crate. This avoids the duplicate
`PyInit__native` issue documented in ADR-004. Its generated bindings remain
tool-owned. The model continues to live in
`ast-foundation-unit/src/port.rs` and to compile through the existing plain
`ferriton-ast-foundation-core` target. The verification targets compile that same
implementation; production consumers use only the plain core and never mix
handles from separate verification DLLs. No additional production AST crate
or copied graph implementation is proposed.

Extend the shared NodeType/NodeKind enums, constructors, initialization/hash
dispatch, iterative printers and verification operation parser there. Reuse
the existing graph algorithms for counted weak parents, propagation, copies,
references, context pools/anchors and iterative release. Retain the original
six-kind Python seam, native helper and immutable 879-case recording unchanged.

The numeric core already implements these operations, but its constant
constructor masks inputs to their declared width. Add a checked evaluated-value
constructor in the shared `numeric-unit/src/port.rs` that accepts only the
existing positive-width/u512 domain and preserves cached high bits. Use that
boundary when evaluating AST children; retain constant construction's existing
masking. This prevents an unmasked BVOR child from silently changing behavior
when composed with arithmetic, shifts or division. Reuse the existing numeric
evaluator through this boundary; do not duplicate its signed-u512 arithmetic.
The numeric core, foundation core and two verification crates remain a single
coupled implementation checkpoint, with all affected gates required.

## Exact contract and risks

Read [the source-cited operator research](research/ast-bitvector-operators.md),
[ownership](research/ast-graph-ownership.md), and
[shared type contracts](research/ast-shared-contracts.md) before coding. The
research enumerates every operator's init/hash/factory and all three printer
locations. The Python analyzer's dynamic-typing/exception samples in
ast_bitvector.py describe JSON transport; they do not discover native risks.

- Preserve finite acyclic graphs with sharing, mixed contexts, positive scalar
  operand widths 1..512 and normal allocation on the current Windows host.
  INTEGER remains the foundation's internal payload kind; its width-zero node
  is not a new scalar operand contract.
- BVOR's width comparison checks child zero against itself. Mixed-width OR
  succeeds, uses the first width, and retains bits above it. This is accepted
  original behavior to preserve, rather than an intentional difference.
- Shifts evaluate the right operand after narrowing to u32. Logical-shift
  factory optimizations compare the entire u512 instead, so modes can change
  results at counts such as 2^32. Follow original ordering exactly.
- Signed division/remainders/modulo use fixed signed 512-bit intermediates,
  defined zero divisors and original minimum-value overflow rules. Arithmetic
  helpers must accept raw cached values from upstream OR nodes.
- Factory AST_OPTIMIZATIONS precede node validation. They can bypass a width
  error and return an existing operand or a new constant. CONSTANT_FOLDING
  follows successful init. Observe identity, context and shape, not value alone.
- Unary nodes require at least one child and binary nodes at least two.
  Evaluation and printers use the required prefix; every child contributes to
  symbolization, parent registration, depth and hash. Extra children, including
  differing widths, remain within the characterized mutation API.
- Preserve child installation before an init failure, stale caches, repeated
  init parent counts, duplicate/unroll sharing and expression-root propagation.
  Positional hashes use repeated squaring, and depth rotation wraps at 512.

Raw address-dependent parent-vector order, several simultaneously failing
ancestor branches, arbitrary caller-created cycles, null-pointer undefined
behavior, allocation failures, array arguments and printing a child vector
shorter than its required arity retain the foundation's excluded/deferred
contracts. No float tolerance, known difference or noise normalization is proposed.

## Reproducible native evidence

Build and run [the verifier](ast-bitvector-planning/README.md). Its
[validation](ast-bitvector-planning/validation.json) and
[coverage](ast-bitvector-planning/coverage.json) record:

| Evidence | Result / limit |
| --- | --- |
| [Native scenarios](ast-bitvector-planning/observations.jsonl) | 2,137 scenarios, 125,431 operations per corpus, each run twice with exact agreement. Ordinary printer text is recorded completely. |
| Widths / printers | All 17 new kinds at every width 1..512, all three representations, plus variable-update propagation at each width. |
| Selected error inventory | All 31 reachable operator-init errors: 17 arity and 14 width messages. Two generic setChild errors bring the observed total to 33. All 17 array branches and allocation failures are explicitly excluded; BVOR's self-comparison width branch is unreachable. |
| Modes / mutation / composition | Four mode combinations, returned identity, mixed-width operands, signed/zero/overflow cases, shift truncation, raw OR values in both operand positions, extra children, post-error recovery, mixed contexts, references and copies. |
| Depth/hash | Every new kind at levels 511/512/513, including duplication. These are hash-boundary observations, not new 20,000-level native lifetime tests. Foundation depth/lifetime evidence remains historical. |
| [Original tests](ast-bitvector-planning/original-tests.json) | Twelve unchanged original test methods captured twice; 1,996 operations per captured corpus and 2,284 independent Python-native vs C++-native query checks across both runs. Four SX/ZX-containing methods run twice without capture; no original test_urem exists. |
| Foundation seam regression | All 879 retained cases revalidate against the extended native seam and existing original seam. This is native compatibility validation, not a newly executed Rust diff. |
| Preservation | Clean pinned original; 39 prior source fingerprints, 15 native helper fingerprints and 150 baseline source/configuration/corpus artifacts match. Nine prior adapter ports show no upstream changes. |

The solver-disabled oracle's original check_ast helper executes evaluation but
skips Z3/Bitwuzla assertions. Native success does not establish solver equivalence.
Generated C++ extends a fingerprinted copy of the existing observation transport
only at operator dispatch, arity guards and module names; all model operations
call the pinned Triton DLL. The prior transport remains unchanged.

## Dependency fit and kept/blocked scope

| Dependency | Fit / disposition |
| --- | --- |
| Existing AST/modes/variable/value cores | Reuse the single verified model and lower-level implementations. Extend the graph's dispatch; no replacement AST library. |
| Existing numeric / num-bigint / num-traits | Partial fit. Add the raw evaluated-value boundary, retain fixed-u512 quirks and reuse arithmetic. No new registry dependency. |
| std Rc/Weak/RefCell and collections | Existing partial ownership fit, with source-specific counted parents and iterative release. Reuse and regress those contracts. |
| Triton graph / solver AST substitutes | No verified drop-in crate. This family is accepted source-port scope, not a new generic solver implementation. |
| `_ast_bitvector_oracle` | Analyzer reports unknown crate fit for this local native verification module. It is test infrastructure, not a production runtime dependency needing a Rust replacement. |
| PyO3 / JSON | Existing temporary verification transport. Excluded from the plain production core. |
| Python/native tests and unrelated architectures | Kept as reference/verification. No UI/editor unit applies. |
| Engines / arrays / solver / LLVM | Outside this bounded unit. Engines still need remaining graph/data contracts; solver/LLVM still need separate capability decisions and an enabled oracle. |

## Completion requirements

1. Preserve the old artifacts, bridge the new adapter, and record before coding.
   Include the 2,137 explicit inputs, all existing 879 foundation inputs and the
   12 captured originals (already included in the explicit set); retain exact
   expected outputs. Keep the old foundation and numeric recordings immutable.
2. Implement the 17 kinds in the existing model and the checked raw numeric
   boundary, then wire the verification facade to the same source. Refresh only
   if exported signatures change. Add focused Rust tests for source quirks and
   graph composition; preserve all previously supported behavior.
3. Require exact complete diffs and passing gates for the new bitvector unit,
   existing foundation and numeric units. The foundation gate must scan the
   shared implementation itself: a passing tiny verification facade alone is
   insufficient for code/size/error checks. Configure native size sources for
   the new unit to include AST/context and printer sources; retain existing
   source-size accounting and check the actual shared implementation as well.
4. Run a plain external Rust consumer using mixed old/new nodes, raw-value
   composition, real expressions and MemoryAccess LEA handles. Verify the
   dependency closure has no Python/original runtime. Exercise iterative
   traversal/rendering/release on a 256 KiB stack at depth 20,000 using unary,
   binary and reference compositions; retain the foundation's deep checks.
5. Run the bridge benchmark and full old/shadow/new/kill-switch replay; report
   slowdown if measured. These JSON/PyO3 timings do not establish typed-core
   speed. Migration remains the goal, without an unmeasured speed claim.
6. Pass locked workspace formatting, clippy, tests and release build; repeat
   the native verifier and preservation checks, regenerate the port map, update
   ADR/MAP/HANDOFF and stop before another graph family or engine unit.

Approval: the concrete 17-kind extension, its stated domain and reuse strategy,
including the raw numeric boundary and all completion checks, was accepted in
ADR-018. The completed implementation evidence follows.

## ADR-018 implementation checkpoint

- `ast_bitvector.py`: exact diff 3,227/3,227; gate 12/12.
- Retained `ast_foundation.py`: exact diff 879/879; gate 12/12.
- Numeric unit: exact diff 3,409/3,409; gate 12/12. Its checked evaluated-value constructor retains high cached bits and rejects zero/over-512 widths and values outside u512.
- The plain external Rust consumer creates all 17 added kinds and composes mixed-width BVOR values with shifts/division. Its dependency tree contains no PyO3 or JSON transport.
- Unary, binary and reference graphs at depth 20,000 passed rendering, duplication, traversal and release checks on a 256 KiB stack in an isolated subprocess.
- Old, shadow, new and kill-switch shadow runs each matched 3,227/3,227 cases; shadow recorded 3,227 comparisons and zero mismatches.
- `cargo fmt --all -- --check`, locked workspace clippy/tests and the locked release build passed. Native revalidation passed 2,137 scenarios twice (125,431 operations per run), with 33 observed messages; all 879 foundation observations agree across both native seams. The pinned original remains clean and its 39 source hashes match.
- The bridge benchmark measured 488,682 ns/call for Python and 590,219 ns/call for Rust (0.83x). This measures the PyO3/JSON adapter path, not typed-core performance; it does not demonstrate a speed gain.
- Of the 150 planning-baseline artifacts, 144 remain byte-identical. The six changed artifacts are the shared AST implementation, numeric implementation, their refreshed diff histories, and the workspace manifest/lockfile needed for this unit.

The supported domain and deferred cases remain those above. No intentional
difference, new registry dependency, solver/LLVM capability or engine behavior
was added. Stop here; characterize and plan a later graph family separately.
