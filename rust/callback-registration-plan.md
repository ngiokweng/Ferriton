# Callback-scoped registration and live append dispatch

Claim `codex-callback-registration-plan-2026-11-24` prepares ADR-084 after
the completed ADR-083 mode controls. This is a native planning checkpoint;
production implementation awaits approval of this concrete unit.

## Proposed unit and order

1. Expose the owning registration APIs on `CallbackContext`: `on_memory_read`,
   `on_memory_read_mut`, `on_register_read`, `on_memory_write`,
   `on_register_write` and `on_symbolic_simplification`. Reuse existing
   signatures, caller-selected CallbackId values and `'static` closure
   ownership. All six methods delegate to the owning Context; immutable
   and mutable memory reads continue sharing one list and suppression flag.
2. Change the three dispatch loops in `arm-context-core/src/lib.rs`
   (baseline lines 347, 394 and 477) to check the live length after each
   callback. Native stores are `std::list`: callbacks appended during a
   traversal run later in that same traversal, after the existing tail.
   Clone only the current `Rc` before invocation, so appending can safely
   reallocate the Rust Vec without retaining a list borrow.
3. Preserve duplicate IDs as separate entries; immediate cross-kind
   registration; concrete same-kind suppression; guarded symbolic reentry;
   committed appends after exceptions/null returns; and the separate
   memory-read callback -> LEA refresh -> suppression reset sequence.
   Registration requires no architecture and does not reset engines,
   modes, physical/symbolic/taint state, counters or suppression.

No production dependency, callback-storage representation, registry algorithm
or callback-removal/clear facade is added. Do not cap traversal length or
recursion: the original permits nonterminating callback programs. Fixtures
use explicit one-shot guards and finite chain depths.

The [rust-anything analysis](callback-registration-planning/analysis.json)
contains one ready wave-0 PyO3 unit, `callback_registration.py`, the sole
`start_here` candidate, with two bridgeable exports. No adapter unit is kept
or blocked, and no external dependency fit is missing/unknown. This describes
verification transport over already-researched production cores, not a
completed whole-library migration.

Read [primary-source contracts](research/callback-list-contracts.md) and
adapter risk sites at lines 27, 29, 31, 34, 36, 60, 62 and 64 before
implementation. Flagged string operations are tuple index/membership and
tuple slicing of constant selector tables, without user-string offsets.
Exact integer flag types reject booleans/floats. Decoded key sets are
unordered. Preserve Python JSON duplicate-key/escaped-key/negative-zero
rules and exact malformed-request rejection. Callback and observation rows
remain ordered. No regex or real-text pattern is involved.

## Frozen native evidence

The [native results](callback-registration-planning/native-results.json)
freeze 2,862 scenarios with a baseline plus ten deterministic comparisons
each, totaling 28,620 comparison calls. A source-derived model independently
checks all 51,870 complete event/snapshot rows and 224,202 row fields per
pass. Eight valid transport variants and 123 malformed requests yield
2,993 future bridge inputs, across both exports.

The 2,856 registration scenarios cover both ARM targets, unconfigured
symbolic dispatch and registration of concrete targets before architecture
selection. All five callback kinds appear as source and target. The matrix
crosses one/two appended entries, equal identities with distinct closures,
zero/two preexisting target callbacks, chain depths zero through two,
same-kind and cross-kind nested calls, and success/throw/null outcomes.
Only symbolic sources permit the null outcome. Unconfigured concrete target
probes preserve architecture-check precedence.

The finite model distinguishes initial callbacks, appended callbacks,
chained appends, nested completion and four outer/target attempts. Snapshot
rows check status, retained AST-context identity, retained node value,
mode mask, physical register/byte values, selected symbolic owner IDs,
taint and expression/variable counters. Temporary native engine copies die
within observation, before any subsequent callback boundary.

Six additional scenarios exercise actual edits to the live memory operand
on both ARM targets. The initial callback appends another memory callback
and changes base/displacement. The existing tail and appended callback see
the per-callback refreshed address/LEA; the appended callback edits again.
Separate callback and register-callback/LEA-refresh failures preserve the
append and sticky memory suppression, so retry bypasses callbacks. Retained
preexisting LEA nodes and physical reads are checked explicitly.

The recorded symbolic callbacks return their input owner or null. Replacing
it with a different node, full registry/path/weak-owner lifetimes, disabled
read callbacks, array/aligned memory branches and appends from nested callbacks targeting an ancestor
active traversal are not newly measured. Finite traces establish the
listed scenarios only, not complete API/application equivalence.

## Implementation and proof after approval

1. Copy this frozen adapter into a new reference, changing only its observer
   DLL path. Analyze/bridge the single unit and record both exports with all
   2,993 frozen inputs before production edits. Retain observer/model bytes,
   observations, source fingerprints and initial recording.
2. Add the six documented scoped delegates and change only the three
   traversal loops as above. Retain typed callback signatures and exact
   concrete/null-return errors. Return errors rather than panic. Keep short
   list/state borrows; retain the separate mutable memory-read path.
3. Add meaningful binding-free tests for live same-kind appends through all
   six delegates, existing-tail order, duplicate IDs, finite append chains,
   immediate cross-kind nested dispatch, concrete suppression versus guarded
   symbolic recursion, committed throw/null failures and retry, mutable
   operand/LEA refresh order and failure tails. Replay every frozen complete
   row through the real production APIs. Add native witnesses before making
   any broader node-replacement, lifetime or traversal claims.
4. Require exact build/diff, source-aware gate, bridge-inclusive benchmark
   and four shadow modes for the new unit. Rebuild/replay all 44 retained
   adapters, run locked offline workspace checks, and measure the map while
   preserving historical recording source pins.
5. Stop after this approved unit. Report fixture timing as transport and
   scenario cost; make no ARM execution/application speed claim.

## Deferred operations

Removal and clearing require a separate iterator/ownership contract.
Native removal of the currently executing entry invalidates its iterator;
clear destroys every active entry. Erasing a different entry can be defined,
so treating every same-kind mutation as undefined would also be incorrect.
Cross-kind mutation can affect an outer nested traversal and requires
tracking all active invocations before a safe general design is proposed.
This unit exposes registration alone and preserves the existing owning
remove/clear methods unchanged.

Context reset/architecture replacement, CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. CPU replacement retains the donor callback-owner constraints in
[concrete-state research](research/concrete-state-contracts.md). Existing
caller-held Rust borrow conflicts and native allocation, ID-wraparound,
invalid-metadata/private-state, invalidated-reference, cyclic-graph and
unbounded-recursion exclusions remain.

## Preservation and reproduction

The initial 5,038-file boundary is preserved: 5,035 files stay unchanged in
place, and MAP/HANDOFF/DECISIONS have exact before-images. Production Rust,
Cargo files, earlier plans, recordings, generated bindings, source locks
and historical evidence retain their bytes. Historical verifiers keep
their existing boundaries and are not resealed. New evidence rejects byte
changes on rerun.

The [validation receipt](callback-registration-planning/validation.json)
records fresh workspace checks, all 747 tests, 44 retained native/Rust
replays totaling 72,345 cases, source/DLL identities and the retained
source-aware gate executable. The [measured map](callback-registration-planning/PORT_MAP.md)
preserves every recording source pin. This planning checkpoint generates
no new bridge and claims no new Rust diff/gate, benchmark or source activation.

Keep native compilation and DLL-loaded verification in separate processes:

```powershell
python rust/callback-registration-planning/build.py
$registrationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$registrationPythonRoot;$env:PATH"
python rust/callback-registration-planning/verify.py
```

Phases: `native`, `workspace`, `retained`, `map`, `report`. Retained mechanics
are reused only in memory, under this checkpoint's output root and preservation
boundary. Approval permits implementation of this one concrete unit only.
