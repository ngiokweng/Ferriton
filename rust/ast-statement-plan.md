# Non-array AST statements and bindings plan

This is the next bounded native planning checkpoint after ADR-022. It proposes
one six-kind extension to the existing 46-kind shared graph. Rust implementation
awaits approval of this concrete plan. The original remains pinned to
`0ff0315021c416995e169334b25eb84f818caaeb`.

| Next unit | New kinds |
| --- | --- |
| Statements and declarations | ASSERT, COMPOUND, DECLARE |
| Quantifier and binding metadata | FORALL, LET, STRING |

LET creates a STRING child; FORALL consumes existing VARIABLE and logical kinds.
The six kinds require no array, solver or engine implementation. Their completion
would give the shared graph all **52 non-array kinds**. ARRAY/SELECT/STORE remain
a separate family. This is not completion of ARM instruction execution.

Read the [source research](research/ast-statement-operators.md),
[ownership](research/ast-graph-ownership.md) and
[shared contracts](research/ast-shared-contracts.md) before implementation.

## Plan order and dependencies

The [fresh analyzer](ast-statement-planning/analysis.json) inventories thirteen
Python characterization adapters. All are wave zero because the adapters hide
native C++ calls, not because the C++ engine has no dependencies. Its first
ports are existing numeric/concrete-CPU/predicate adapters; twelve adapters are
already ported. The new `ast_statement.py` adapter exports one bridgeable
`scenario(str)->str` function. Its dynamic-typing/exception samples describe
JSON observation transport (`ast_statement.py:26`, `:28`, `:30`); the research
file identifies the native risks. `ast_statement.py` is fourth in `start_here`
and the only adapter without an existing Rust port.

| Wave | Disposition |
| --- | --- |
| Prerequisites | Completed shared values, numeric/modes/variables, concrete CPUs, expressions/references and 46 AST kinds. |
| Next implementation | These six kinds, factories, context/identity/modes, payloads, caches/hash/depth, committed errors, mutation, copies/references, search and three printers in the same graph. |
| Later graph family | ARRAY, SELECT, STORE and array declarations; characterize before approval. |
| Later engines | Symbolic/path/taint state, callbacks/Context, instruction effects, IR and ARM execution families. |
| Separate decisions | Solver/LLVM, additional platforms, release packaging and whole-library cutover. |

There are no UI/editor `keep` units in this slice. Original tests and unrelated
architectures remain reference infrastructure. Analyzer dependencies with fit
`unknown`, including `triton` and the private native oracle modules, are
verification infrastructure. No verified drop-in crate replaces Triton's
observable AST graph. Extend the existing implementation using its existing
std/num-bigint/num-traits/core dependencies; no new registry dependency or
handwritten third-party substitute is proposed.

## One production implementation

After approval, bridge `ast_statement.py` as `rust/ast-statement-unit`, with a
verification-only facade importing `ast-foundation-unit/src/port.rs` by path,
as the predicate facade does. Generated bindings remain tool-owned. Do not add
a dependency on another generated PyO3 package or create another graph.
Production callers continue through `ferriton-ast-foundation-core`.

Extend the shared NodeType/NodeKind, initialization/hash/printer/transport
dispatch, typed factories and STRING payload accessor. COMPOUND/FORALL take
ordinary Rust slices/collections; keep native vector/list fixtures distinct in
verification. Preserve real NodeHandle/context/expression/MemoryAccess LEA
identity, parent multiplicity, reference suppression, shallow copies, unroll,
iterative traversal/render/release and existing retention behavior.

## Supported contract and risks

- Preserve finite acyclic shared graphs, mixed contexts, ordinary allocation,
  current Windows/MSVC host and valid UTF-8. Successful scalar widths remain
  1..512. COMPOUND and STRING have defined metadata width zero; LET may copy a
  metadata body's zero width. This does not authorize arbitrary width-zero
  scalar arithmetic, rotation or BSWAP.
- Only FORALL is logical. ASSERT requires a logical first child but remains
  nonlogical, copies its width and masks evaluation. DECLARE requires an actual
  VARIABLE, copies its raw caches and remains nonlogical; references to
  variables do not pass its kind check. FORALL requires actual VARIABLE binders
  plus a logical final body, is width one, and always evaluates to zero.
  Repeated binders are accepted. This port does not evaluate quantifiers.
- LET requires STRING in slot zero, copies slot two's raw width/evaluation and
  remains nonlogical even for a logical body. It does not resolve or substitute
  aliases. Preserve raw high BVOR caches through LET/REFERENCE without masking.
  COMPOUND evaluates to zero and accepts arbitrary in-domain child kinds.
- These factories always allocate/init/collect and do not fold or simplify in
  response to AST_OPTIMIZATIONS or CONSTANT_FOLDING. Singleton COMPOUND retains
  a distinct handle. ASSERT/DECLARE inherit operand context; FORALL inherits
  body context; LET inherits binding-expression context and creates its alias
  there. COMPOUND/explicit STRING use the receiving context.
- STRING hashes native `std::string` bytes, including signed high-byte
  conversion on the accepted Windows target. Do not iterate Rust Unicode
  characters or normalize text. Preserve empty strings, whitespace, controls,
  combining sequences, emoji, embedded NUL and raw unescaped printer output.
  The [boundary report](ast-statement-planning/string-boundary.json) records
  Python constructor truncation at NUL separately. The proposed **typed core
  follows the length-aware C++ string/stream contract**, as this native seam
  does; it does not adopt that Python transport truncation. This concrete
  domain/transport distinction is part of the implementation approval.
- Structural init registers all children, accumulates symbolization/depth and
  hashes extra children. STRING init ignores its child vector, resets depth to
  one and symbolization false, but generic traversal/copy still visits children.
  A normal copy can register STRING's extra children even when init did not.
  `setChild` registration is distinct from `addChild` and subsequent init.
- Preserve validation precedence, installed children and old caches after
  errors, repeated init, copied partial errors, parent counts and recovery.
  FORALL always treats its last child as body: appending changes the binder
  prefix. Raw native sibling-update progress when one branch throws remains
  outside the established address-order contract.
- DECLARE invalid-sort printers throw safely; Python intentionally uses the
  SMT printer's error name. Preserve those messages. FORALL printers reinterpret
  binders without checking their kinds, so printing nonvariable binders is
  undefined and excluded even when nested. Missing-arity printer states,
  including empty COMPOUND, are excluded. Native empty STRING stream rendering
  is valid; the problematic C++ `AbstractNode::str()` helper is not the stream
  API being ported.
- Native Python `duplicate()` invokes `newInstance(..., true)` and unrolls
  references. The seam's `duplicate` is the C++ normal copy and `unroll` is its
  unrolling copy. Preserve both distinct behaviors; the unchanged original
  Python test is captured as `unroll`.

Arrays/array-specific declaration branches, solver conversion/name resolution,
LLVM, allocation failure, raw pointers/null UB, cycles, address-dependent parent
ordering and existing malformed-state exclusions remain deferred. No intentional
behavior difference, tolerance or normalization is proposed for recorded native
cases. Arbitrary invalid UTF-8 byte strings need a separate API/domain decision.

## Native evidence

The [checkpoint](ast-statement-planning/README.md),
[coverage](ast-statement-planning/coverage.json) and
[validation](ast-statement-planning/validation.json) retain reproducible complete
observations. Cases cover all widths 1..512, all six kinds and three printers,
ASCII controls plus UTF-8/combining/emoji/NUL/empty payloads, hash byte/length
boundaries, collection overload/order/repeated binders, receiver contexts/modes,
aliases, partial errors/copies, extra children, explicit ancestor init, reference
root cache suppression, unroll/search, and deep hash rotation boundaries
511/512/513. STRING's depth remains one; its boundary fixtures vary byte content
and length rather than claiming structural depth growth.

There are **783 scenarios and 39,574 operations per run**, with 13 distinct
error messages. All 783 scenarios agree exactly across all ten executions.

All ten selected initialization error sites and all three DECLARE printer throw
sites are observed. The three complete unchanged original SMT/Python
representation and duplication methods run twice, with 1,032 independent
Python/C++ query checks. Eight extra string checks cover native hashes/text;
two NUL cases separately show the Python transport boundary. Solver assertions
and lifting methods are not claimed.

Every case is run twice plus four complete sequential paired histories against
the same exact baseline (ten executions each). All **7,741 prior AST cases**
match both their retained seams and the new seam. The audit retains 609 prior
artifacts: 605 byte-identical at their current paths and four checkpoint
documents archived before intentional updates. All 39 source-lock and 15 native
inventory hashes match; the original remains clean at its pin. Production Rust,
manifests/lockfile, prior recordings, generated bindings and old reports remain
unchanged. No new Rust gate/diff/benchmark is claimed by native-only planning.

## Implementation completion checks

1. Claim this one implementation unit after approval. Bridge/record generated
   and explicit inputs before Rust edits; retain every existing recording and
   generated binding. Use existing patched rust-anything size accounting.
2. Extend only the one shared graph and necessary shared helpers. Add focused
   Rust tests for native byte hashing/NUL, category/context/mode rules, raw
   caches, STRING extra children and error/cache/parent ordering. No unsafe
   shortcut, solver substitute, placeholder or hand-edited generated wrapper.
3. Require exact full diffs and gates for the new unit, predicates, transforms,
   scalar, foundation and numeric. The foundation gate scans actual production
   source. Account for native AST/context/header and all three printers,
   retaining error/corpus checks; run each failed gate's prescribed fix.
4. Link a plain external Rust consumer composing all 52 non-array kinds,
   expressions and real LEA handles. Check typed string access, new-kind search,
   zero-width metadata, contexts/aliases, native logical categories, references,
   extra children and error recovery. Its normal closure must exclude Python,
   original runtime and JSON verification transport. In an empty-directory
   release subprocess, exercise 20,000 mixed statement/binding/quantifier/
   predicate/scalar/transform/reference nodes on a 256 KiB stack, including
   iterative render/traversal/search, duplicate/unroll and release. Build
   FORALL binders/ASSERT conditions with valid kinds; avoid excluded printing.
5. Run bridge-inclusive benchmarks and complete old/shadow/new/kill-switch
   corpus replays. Report slowdowns; transport timing is not typed-core speed.
   Retain historical scalar 0.83x, transform 1.46x and predicate 1.18x as distinct
   workload measurements.
6. Pass locked workspace and standalone consumer fmt/clippy/tests/release.
   Revalidate native histories, unchanged methods, old cases and preservation.
   Update the canonical map, ADR/MAP/HANDOFF and stop at this implementation
   checkpoint before any array or engine family.

Approval of this six-kind plan, including defined zero-width metadata and the
length-aware native UTF-8/NUL contract, is required before bridge/record/Rust
implementation. ADR-023 records completed planning, not implementation approval.
