# Direct solver-free AST simplification and symbolic callback dispatch

Claim `codex-symbolic-simplification-plan-2026-11-23` prepares the next bounded
unit after ADR-063. The user's continuation authorizes native research and this
concrete plan. Production implementation and bridge generation await approval.

## Proposed unit and dependency order

Add direct AST simplification and explicit symbolic callback dispatch to the
existing binding-free graph core, `ArmContext` and scoped `CallbackContext`.
Reuse shared node identity, current child access, checked `set_child`, parent
initialization and the existing replacement-compatibility predicate. Use a FIFO
worklist and an AST-returning callback list; do not create another evaluator.

The unit includes ordinary registration, duplicate identities, first-match
removal and clear outside dispatch; chained returned owners; breadth-first
walks; retained aliases; null/errors; and bounded nested simplify/dispatch.
Expression creation remains explicitly callback-free in this unit. The existing
`new_expression_without_callbacks` API and registry allocation paths retain
their contracts. Native automatic allocation integration needs a later plan:
it reserves an ID before simplification and calls arbitrary Context code from
register, memory, array, aligned and instruction creation paths. Those paths
need coordinated prepare/resume stages before callbacks can safely run there.

[Analyzer output](symbolic-simplification-planning/analysis.json) gives one
package, `adapter`, one ready wave-zero unit, `symbolic_simplification.py`,
and the PyO3 bridge. It analyzes the bounded Python observation facade, not the
whole C++ library. There are no facade keep/blocked units or external
dependencies. Original Python tests, native sources, observers and wrappers
stay reference/verification infrastructure. This adds no UI/editor slice.

| Dependency | Fit and disposition |
| --- | --- |
| Existing shared AST graph | Existing verified Rust implementation; partial equivalence is supported by finite recordings. Reuse its ownership, mutation and cache APIs. |
| FIFO queue and callback owners | Standard `VecDeque`, `Rc` and existing scoped callback plumbing; no new production crate or dependency. |
| Native graph/simplifier | Application behavior being migrated; no missing crate is silently substituted. |
| PyO3 and JSON | Existing characterization transport, outside production dependency paths. |
| Solver, LLVM, BasicBlock dead-store elimination | Separate units. Solver/LLVM capability choices remain unresolved; no implementation is proposed here. |

| Analyzer risk | Facade source | Handling |
| --- | --- | --- |
| String offsets, high | `symbolic_simplification.py:31`, `:32` | Preserve decoded JSON keys and full UTF-8 output; no UTF-16 slicing is introduced. |
| Unordered iteration, high | `symbolic_simplification.py:29` | Check the complete key set independently of object order; observations and callback order remain ordered. |
| Dynamic typing, medium | `symbolic_simplification.py:29`, `:34` | Reject boolean/float selectors; preserve duplicate-key and malformed-input behavior. |
| Exceptions, low | `symbolic_simplification.py:27` | Separate transport rejection from exact native callback/initializer errors in observation rows. |

After approval, perform this one unit in order:

1. Copy the [frozen facade](symbolic-simplification-planning/adapter/symbolic_simplification.py)
   to `rust/reference/symbolic_simplification.py`, adjusting only its native-build
   path. Analyze and bridge into `rust/symbolic-simplification-unit`. Record every
   [frozen input](symbolic-simplification-planning/inputs.jsonl) before production
   edits, including generated transport cases. Preserve all native witnesses,
   models, outputs and source pins.
2. Add a public callback-supplied simplification helper beside the existing graph
   primitives. It checks a nonnull root, returns the exact root without traversal
   if no symbolic callback is selected, and otherwise uses the native FIFO
   algorithm. Expose callback-free registry access through the same helper.
   Do not hold a registry/AST borrow while invoking the supplied chain.
3. Add `CallbackKind::SymbolicSimplification` and an AST-returning list to the
   existing Context callback container. Keep the four concrete suppression
   slots separate: symbolic dispatch has no suppression flag. Preserve callback
   identity/removal and clear semantics. Include the fifth list in aggregate
   callback accounting.
4. Expose direct `simplify` and explicit AST callback dispatch on Context and its
   scoped view. The explicit dispatcher must represent optional input/output
   owners: with no callbacks a null input passes through unchanged, while each
   invoked callback's null return is an error. A proposed callback type is
   `Fn(&mut CallbackContext<'_>, Option<&NodeHandle>) -> Result<Option<NodeHandle>, String>`.
   Direct simplify returns a nonnull owner and checks configured symbolic state
   first. Clone each callable briefly and release internal borrows before
   calling user code, including during nested dispatch.
5. Add typed tests using both real ARM CPUs for exact owner identity, chained
   replacements, edge-occurrence order, parent/cache updates, partial failures,
   nested operations, and callback management outside dispatch. Include a deep
   iterative walk in a small-stack thread. The native planning depth case is
   only 64 levels; it does not establish arbitrary-depth behavior. Keep the
   characterization bridge implementation in its `src/port.rs`; generated
   wrappers remain tool-owned.
6. Build, exact diff, bridge-inclusive bench, four shadow modes and gate the new
   port. Follow the benchmark verdict without implying application speedups.
   Rebuild/replay retained adapters, run appropriate gates and locked offline
   workspace checks, refresh the map/handoff and stop at this unit's checkpoint.

## Native rules and integration risks

Read the [primary-source research](research/symbolic-simplification-contracts.md)
before implementation. It cites pinned native and current Rust source lines.
The direct simplifier and explicit dispatcher are different contracts:

- Context's solver-free `simplify` checks the symbolic engine before null-root
  validation. The direct native simplifier rejects a null root even with no
  callbacks. With no symbolic callbacks it returns the same owner unchanged.
- Explicit Context AST dispatch requires no configured architecture. It uses
  the aggregate *any callback* guard; with no callbacks even an unrelated kind
  passes through. With any callback present, the AST overload accepts only the
  symbolic kind. Concrete-only registrations therefore affect wrong-kind
  validation without adding symbolic traversal.
- Callback outputs are reinjected in registration order. The root chain runs
  once, then its replacement is queued. Each queued parent's current children
  are inspected in increasing slot order, and each nonzero-width child runs
  the chain before installation and enqueueing. There is no visited set,
  fixed-point loop or expression-reference unroll.
- The width filter applies to children. Zero-width Array, Store, Integer and
  String roots still run callbacks. Logical children have width one and are
  visited. A shared DAG can invoke callbacks multiple times on the same owner
  and again on descendants reached through repeated queued occurrences.
- A replacement root can have another width or kind. Do not introduce an
  early same-width check. Child replacement calls the existing `set_child`
  first, which changes links and may fail during parent initialization; only
  afterwards does the native simplifier test replacement compatibility and
  conditionally reinitialize the parent. Previous mutations and cached state
  survive later exceptions. Do not roll back or repair native partial states.
- Callback errors stop the current chain. Symbolic callbacks have no sticky
  suppression and a later call or bounded nested call runs the chain again.
  Keep graph, CPU, registry, instruction and callback-list borrows out of user
  callbacks. Callback list and Context lifecycle mutation during dispatch stay
  outside this slice.

The existing graph code already provides the required compatibility predicate
and checked mutation operations. Any mismatch in those reused operations must
be fixed against native evidence within an explicitly archived implementation
boundary; do not compensate in the transport or change the recordings.

## Frozen evidence and what it establishes

[Validation](symbolic-simplification-planning/validation.json) links reproducible
checks. The source-pinned observer runs 400 scenarios ten times identically:
312 traversal/chain cases, 48 failure cases, eight nested cases, twelve list
management cases and twenty entry-point boundary cases, divided evenly across
ARM32 and AArch64. Four valid transport variants and 150 malformed requests
produce 554 frozen recordable inputs.

The independent Python DAG model computes arithmetic, symbol reachability,
retained-owner identity and complete ordered traces for the walk family.
The model checks failure visit prefixes, selected partial-state values, retry
behavior, nesting, chain management and entry-point errors. Reported 33,678
checks count explicit invariants and fields compared by full modeled-trace
equality; they are not 33,678 distinct scenarios. There are 7,414 non-printer
observation rows and 1,014 exact three-representation printer rows per pass.
Hashes, levels, parent counts, raw edge snapshots and other unchecked fields
remain frozen native regression evidence, not independently computed claims.
The initial summary mistakenly counted error labels as messages; its exact
before-image and the metadata-only correction are retained in
[metrics-correction.json](symbolic-simplification-planning/metrics-correction.json).
No request, expected output, model source or native fixture was changed by that
reporting correction.

The corpus covers DAG repetition, root replacement/pruning, chained arithmetic,
new same-value owners, logical/metadata/reference/array boundaries, symbolized
inputs, late child-width failures after earlier replacement, callbacks returning
null, deliberate callback exceptions, no-engine/null precedence, aggregate
concrete-only guards, duplicate identity removal, clear and bounded nesting.
These are finite witnesses, not proof for arbitrary graphs or callbacks.

The preservation boundary hashes 2,671 pre-existing files, preserving 2,668
in place and three exact documentation before-images. It includes the existing
dirty work and all ADR-063 evidence. All 39 source-lock entries, original native
sources, older observers/recordings, production Rust, Cargo manifests and the
lockfile remain unchanged. Older verifiers keep their historical boundaries.

All 34 retained adapters freshly pass 43,341 cases against both native code
and rebuilt Rust. Workspace format, locked offline all-target check, Clippy
with warnings denied, 647 tests, debug-module build and release build pass.
[The regenerated tool map](symbolic-simplification-planning/PORT_MAP.md) carries
verified historical diff receipts for byte-matched current ports; native/Rust
replay is fresh. This is adapter coverage, not complete public API coverage.
No new Rust bridge, diff, gate, shadow activation or benchmark is claimed here.

Reproduce from the repository root using the retained isolated Python runtime:

```powershell
$simplificationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$simplificationPythonRoot;$env:PATH"
python rust/symbolic-simplification-planning/build.py
python rust/symbolic-simplification-planning/verify.py
```

Verification phases are `native`, `workspace`, `retained`, `map` and `report`,
with builds preceding DLL loading and each phase running in its own process.
Frozen artifacts reject later differences. Use this checkpoint's preservation
boundary, not rewritten older verifiers.

## Boundaries and next checkpoint

Public callback replacement of valid acyclic nodes is included, including
different-width roots and source-defined child-width failures. Arbitrary
callback-driven child-list/owner mutation beyond returned replacements is not
characterized by this corpus and remains separate; any broader support must
first add a separately frozen supplement. Nested direct simplify/dispatch is
included. The existing scoped concrete and symbolic APIs remain accessible,
but automatic simplification during expression allocation is not introduced.

Keep automatic expression creation hooks, BasicBlock simplification,
callback-list/lifecycle mutation during dispatch, segment arithmetic, ARM
execution/IR and open solver/LLVM decisions separate. Cyclic graphs, dangling
pointers, null dereferences inside callbacks, nonterminating callback recursion,
allocation failure and native undefined behavior are excluded. ADR-029's
allocator-dependent equivalent-key pointer ordering boundary remains in force.

Stop at this concrete planning checkpoint for approval of this single unit.
Source activation and later units need their own go-ahead.
