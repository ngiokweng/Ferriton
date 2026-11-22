# AST/expression graph design and next implementation checkpoint

Design evidence completed 2026-11-21. The user approved the first leaf integration
unit, which subsequently completed under [ADR-014](semantics-leaves-integration/README.md).
The concrete graph/reference adapter and coverage plan subsequently completed
under [ADR-015](ast-foundation-plan.md), and its bounded Rust implementation
completed under [ADR-016](ast-foundation-unit/README.md). The next scalar
operator plan is [ADR-017](ast-bitvector-plan.md). The design observations below
are historical.
This extends the accepted [semantics plan](semantics-plan.md), after ADR-012's
concrete CPU facade. Original: Triton
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Observations that determine the design

The [reproducible validation](ast-planning/validation.json) confirms 39 retained
original-source fingerprints and 163 retained source/configuration/corpus files.
The original checkout is clean. Ten Python graph scenarios, 16 direct native
assertions and six reused native lifetime tests run twice with identical results.
The lifetime test's generated copy changes exactly six architecture fixtures to
AArch64 because the existing oracle's Capstone supports ARM only. Neither Triton
source nor the retained rust-anything recordings is changed.

These are native design observations, not a Rust differential corpus or a gate.
The eight existing adapter ports still map without upstream changes. ADR-012's
four passing gates, 64 workspace tests and measurements remain historical results.
At that design checkpoint production Rust was unchanged, so its checks are not
represented as rerun. ADR-014 records the subsequent integration's fresh checks.

| Observed contract | Consequence |
| --- | --- |
| Repeated child slots share one parent identity; replacing one retains the other dependency. Dropping a parent releases its allocation while the child survives. | Strong child handles, weak counted parents; identity differs from structural equality. |
| A width-invalid `setChild` commits its new child before throwing and leaves old cached evaluation. A valid replacement can recover it. | Preserve source mutation/error order; mutation is not transactional. |
| `setAst` installs a new root before ancestor failure. Equal concrete/type/symbolized properties suppress refresh even when hash/depth differ. | Keep explicit caches and the native update predicate; do not recompute everything on every read. |
| Old expression roots retain reference-parent links after replacement. Variables update original/duplicate/unrolled graphs; later expression replacement affects the still-referencing graph only. | References must own real mutable expression objects, with explicit duplicate and unroll operations. |
| The variable-name pool is weak and retains dead-name tombstones; live nodes keep their context alive. | A context-owned arena that retains every node changes observable behavior. |
| Expression object copies share ASTs but omit disassembly; assignment retains destination disassembly. | Native object copy differs from handle clone and graph duplication. |
| SMT, Python and Pcode rendering read mutable context representation; folding/optimization modes change shape. | Printers and modes belong in every supported graph slice's behavior contract. |

The [ownership research](research/ast-graph-ownership.md) and
[shared type research](research/ast-shared-contracts.md) cite exact primary-source
locations, including requirements not exercised by these finite probes.

## Proposed ownership and dependency direction

Use one binding-free model package for AST/context/representations,
SymbolicExpression and native MemoryAccess. MemoryAccess owns its optional LEA
AST; expressions own full origin memory/register values; reference nodes own
expressions. Keeping these modules together closes the actual type cycle.
Execution Context, callback orchestration, CPU integration and engines depend
on the model from above. The model imports no CPU or future Context package.

```mermaid
flowchart LR
  N[Numeric core] --> G[Graph / context / expressions / MemoryAccess]
  M[Modes core] --> G
  V[SymbolicVariable core] --> G
  A[Existing architecture values core] --> G
  G --> E[Execution Context / callbacks / engines]
  C[Existing concrete CPU core] --> E
  E --> I[IR / ARM execution]
```

Recommend safe `Rc`/`Weak` handles with private allocation identities and short
`RefCell` borrows, ordered strong children and weak parent entries with native
u32 counters. A reference has a strong expression/root path outside its ordinary
children list. Symbolic IDs and AST hashes are not object identities. Mutable
metadata is shared through handles; explicit native object copies remain separate.
No borrow spans graph propagation, printing or future user callbacks.

The variable pool stores a weak node plus concrete value by native variable name.
Context depth anchors and their garbage timing are separate from the proposed
iterative release of uniquely owned records. The native context/anchor strong
cycle must not be silently removed. Iterative release is a design proposal, not
a tested Rust algorithm. The first graph implementation must prove its actual
drop behavior before completion. A permanent arena is not selected; a correctly
reclaiming arena would require additional counts, generations and context rules.

No thread-safety parity is established. Do not introduce `unsafe`, placeholder
expressions, generic SMT replacement, a callback stub or new registry dependencies.
Existing std and num-bigint/num-traits are partial implementation fits; they do
not supply Triton's graph hashes, mutation, representation or lifetime rules.

## Completed first implementation unit: binding-free semantics leaves

This integration checkpoint completed under [ADR-014](semantics-leaves-integration/README.md).
The following specification records the approved work. Before it, numeric, modes
and SymbolicVariable imported PyO3 at file scope and linked generated Python
initialization entry points. The new plain targets now share those verified
implementations with verification code disabled.

Implemented changes:

1. Add `ferriton-numeric-core`, `ferriton-modes-core` and
   `ferriton-symbolic-variable-core` plain library targets sharing the existing
   corresponding `src/port.rs`, following `architecture-values-core`.
2. Gate only Python/JSON scenario transport and transport-only tests behind the
   verification feature, enabled by the current unit packages. Preserve generated
   `src/lib.rs`, wrappers, public verification exports and parsing behavior.
3. Keep existing numeric, mode and metadata method bodies unchanged. No new
   global variable allocator, mode effects or graph behavior belongs here.
4. Add one plain Rust consumer linking all three and the existing value/CPU
   targets. Exercise values through their public APIs, including copy independence,
   PC-tracking clear behavior, defined zero division, fixed-512 signed arithmetic,
   unmasked OR quirks and metadata constructor errors.

Files expected to change: workspace Cargo manifests/lockfile; the three unit
manifests and verification guards in their port files; three new core manifests;
consumer tests/example; validation scripts/evidence and checkpoint documentation.
No original adapters, recordings, native original code or generated bindings
need alteration. No registry addition, float tolerance or known difference is
proposed.

Completion requires all of:

- Three rust-anything gates pass individually; unchanged corpora match exactly:
  numeric **3,409**, modes **4,707**, SymbolicVariable **2,392** (10,508 total).
- Original-source/configuration/corpus preservation audit; port map has no stale
  recording. Audit Rust method changes separately from verification guards.
- A single consumer links the plain targets without duplicate initialization
  symbols. Its normal dependency closure has no PyO3, Python runtime, generated
  verification package or Triton runtime. The numeric core uses the already
  present arithmetic crates; modes and variable cores use std for behavior.
- Public typed consumer tests check native expected behavior. Retained valid
  scenarios should also be replayed through these target APIs using test-only
  transport; malformed Python-JSON inputs remain covered by the existing bridges.
- Locked workspace formatting/clippy/tests/release build and consumer execution
  from an empty directory with Python environment removed pass. Run core tests
  without verification features to avoid workspace feature-unification masking.
- Full-corpus shadows still pass for the three affected adapters in old, shadow,
  new and kill-switch modes. Report fresh bridge benchmarks as transport timings;
  do not infer a direct typed-API speedup from them.

This integration unit passed all listed completion checks; see the linked
checkpoint for exact counts and measurements. It required no new C++ adapter
or bridge scaffold because its three characterized implementations already existed.

## Subsequent bounded graph/reference foundation

After leaf integration, the [concrete adapter/coverage plan](ast-foundation-plan.md)
reached ADR-015; approve its bounded implementation before graph code. Start with
INTEGER, BV, VARIABLE, BVADD, BVXOR and REFERENCE, all
supported constructors/queries/mutation/duplication/unroll and their hashes,
depth, evaluation, shape and SMT/Python/Pcode rendering. Include real expression
root/copy/origin behavior and full native MemoryAccess data/LEA sharing needed to
close the type cycle. A decoded memory snapshot is not this native value type.
Additional internally required node kinds must enlarge the reviewed scope rather
than be hidden stubs. Report every other node family as unported.

Before implementation, create thin Python/native observation adapters, analyze
them, bridge one coupled unit, and record original workloads twice, including
applicable original tests. Observe labelled graph relations/aliasing without
using pointer-derived Python `hash(node)` as a structural hash. Parent-order
output remains a separate unresolved contract; current probes count membership
only and do not normalize ordering. Use original `getHash()` for structural hash.

Required additions to the current probes include all supported source errors and
post-error state; name/width collisions and native-only overloads; repeated init
and copy counter quirks; absent expression roots; full origin metadata; deep
chains at 9,999/10,000/10,001 and multiple anchor levels; garbage timing; reference
chains and shared intermediate handles; mixed contexts; deep traversal and drop
under small-stack subprocesses. Cyclic inputs need an explicit native-defined
domain before claiming parity; a native crash is not an approved Rust behavior.

The graph unit needs build, exact diff, bench, shadow, native Rust lifetime tests
and gate before its own checkpoint. Only supported behavior can be called done.
All other AST families (including arrays and rotations), operand/instruction
effect contracts, callbacks, symbolic state, paths, taint and ARM execution remain
later units in dependency order. Solver/LLVM capabilities still require separate
decisions and a capable oracle.
