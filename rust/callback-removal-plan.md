# Callback-scoped removal and stable live traversal

Claim `codex-callback-removal-plan-2026-11-24` prepares ADR-086 after the
completed ADR-085 registration unit. This checkpoint researches and freezes
native behavior. Approval of this concrete plan precedes bridge generation
and production implementation.

## Proposed unit and order

1. Add `CallbackContext::remove_callback(kind, id) -> Result<(), String>`
   as a documented delegate to the existing owning method. Preserve
   first-matching-ID removal within the selected kind, duplicate entries,
   immediate visibility and the exact missing-ID error. There is no
   architecture/engine requirement for removal.
2. Repair the three existing dispatch loops in
   `arm-context-core/src/lib.rs` (baseline lines 348, 397 and 483).
   `Vec::remove` shifts indexes; incrementing the old index after erasing
   a preceding callback skips a valid surviving callback. Native std::list
   erasure preserves every other iterator. Use the invocation's existing
   cloned current Rc as its registration identity, compare by `Rc::ptr_eq`,
   and advance from its current location in the live list. Public IDs
   cannot identify the current entry because duplicates are valid.
3. Preserve the constant-time normal traversal path: if the same slot
   still holds that Rc, advance directly. Search for its new position only
   when a removal shifted it. Reuse the existing Vec/Rc stores and owning
   first-ID removal. Keep list borrows short; do not snapshot callbacks,
   retain unrelated closure owners or introduce a replacement container.
4. For mutable memory reads, relocate only after the callback and LEA
   refresh both succeed, then preserve the existing suppression reset and
   next-entry order. Register callbacks invoked during refresh may erase
   an earlier/later memory entry. Suspended outer traversals must likewise
   recover their own current Rc after nested callbacks mutate their list.

No new production dependency, active-dispatch registry, source activation,
Context lifecycle or scoped clear method is proposed. Existing owning
`clear_callbacks` remains available between dispatches and after unwinding.
It does not reset sticky concrete-kind suppression.

## Accepted domain and safe Rust behavior

The native-equivalence domain erases only entries which are not the current
iterator anchor of any active traversal. Removing a previously visited
entry or an upcoming entry is valid, including when its public ID equals
the currently executing entry's ID. Removing an idle other-kind entry or
a nonactive entry of a suspended ancestor is valid too. A blanket same-kind
or active-ID rejection would reject these valid programs.

Erasing an active native entry and returning normally invalidates its
pending iterator increment. Clearing during a callback does so to at least
one active traversal. Active erasure followed by an escaping exception
requires separate callable/capture lifetime analysis; this plan excludes
it as uncharacterized, without declaring every such program undefined.

The Rust method must still remain safe for all callers. Proposed explicit
extension: if an invocation's current Rc has disappeared, finish that
affected traversal after its callback and, for memory reads, LEA refresh
succeed. Preserve the returned symbolic owner and normal suppression reset.
Errors still propagate at their original stage. The invocation retains
only its current Rc until that stage ends. This policy adds no new error,
panic or traversal cap; it has no native-equivalence claim for active
erasures. Add separate Rust tests for this extension after approval.

Read [the primary-source research](research/callback-removal-contracts.md)
before implementing, particularly duplicate-ID identity, nested anchors,
LEA refresh and exception/lifetime boundaries.

## Plan analysis and adapter risks

[rust-anything analyze](callback-removal-planning/analysis.json) identifies
one ready package, `adapter`, with one wave-0 PyO3 unit,
`callback_removal.py`, as its sole `start_here` entry. Both `scenario` and
`lea_scenario` are bridgeable. No adapter unit is kept/blocked and no
external dependency has missing/unknown fit. This describes verification
transport for the proposed production slice, not the whole library.

Read flagged adapter sites at lines 17, 20, 28, 30, 32, 52, 54 and 56.
Tuple index/membership and constant-selector slicing do not index user
strings. Decoded dictionary keys form an unordered validation set; emitted
callback/state rows remain ordered. Flags require exact integers, rejecting
bools/floats. Preserve Python JSON duplicate/escaped-key, nonstandard-number
overwrite, negative-zero and malformed-request rules. No regex is used.
Verification may reuse Python stdlib JSON through existing PyO3, as prior
units do; production stays binding-free and never imports the native oracle.

## Frozen native evidence

[Native results](callback-removal-planning/native-results.json) freeze
4,104 scenarios: 4,056 removal scenarios and 48 actual mutable memory/LEA
scenarios. Each has a baseline and ten deterministic comparisons, totaling
41,040 comparisons. The independently source-derived model checks every
86,873 complete event/snapshot row and 431,611 row field per pass.
Twelve valid JSON variants and 147 malformed requests produce 4,263 frozen
future bridge inputs across both exports.

The matrix covers both ARM targets, all five kinds and unconfigured
symbolic dispatch; earlier/later/first-duplicate/same-active-ID removals;
missing errors caught and propagated; removal followed by append; immediate
nested target dispatch and removal of a nonactive ancestor entry; concrete
suppression and guarded symbolic nesting; committed throws/null results;
retries; and owning clear/re-registration after traversals have unwound.
Some refresh-failure witnesses fail before their planned erasure; their
complete rows distinguish uncommitted operations from committed removals.

Native closure captures hold separate shared sentinels. Weak probes confirm
that erased noncurrent captures expire immediately and surviving captures
remain alive, without retaining a whole callback snapshot. These are finite
callable-capture lifetime witnesses, not full destructor-order/reentry or
AST/expression/variable lifetime equivalence. State snapshots observe actual
retained AST identity/value, physical values, modes, selected symbolic owner
IDs, taint, counters and surviving closure tokens. Temporary engine-copy
observations die before later callback boundaries.

The LEA cases erase earlier/later memory entries from either the memory
callback itself or a register callback during LEA refresh. They change the
live operand and base, optionally append another read callback, and record
callback failure, refresh failure and sticky-suppression retries. The first
unchanged callback already refreshes the operand, so its held initial LEA
root is distinct even if a later callback fails before another refresh.

No active-entry erasure, scoped clear, destructor reentry, symbolic node
replacement, full registry/path/AST weak-owner lifetime, disabled reads,
array/aligned branch or ARM execution is newly measured. Finite witnesses
do not establish complete public API/application equivalence.

## Implementation and proof after approval

1. Copy the frozen adapter to a new reference, changing only the observer
   DLL path. Analyze/bridge this one unit and record all 4,263 frozen inputs
   before production changes. Preserve all native/model/recording bytes.
2. Add the scoped delegate and a small generic cursor helper with the
   unchanged-slot fast path, then update the three loops. Keep native
   errors, first-ID removal, committed failure and suppression behavior.
   Do not add a production dependency or regenerate older bindings.
3. Add binding-free tests covering every callback kind, shared mutable and
   immutable memory-read storage, earlier/later removal, duplicate IDs and
   current-ID collisions, append after erase, nested ancestor shifts,
   caught/uncaught absence, throw/null retry, LEA refresh and prompt release
   of noncurrent capture owners. Replay every frozen complete row through
   the production APIs. Test the active-entry Rust extension separately.
4. Require build, exact diff, source-aware gate, bridge-inclusive benchmark
   and four shadow modes for this new unit. Rebuild/replay all 45 retained
   adapters, run locked offline workspace checks and measure the port map
   without changing historical recording source pins.
5. Stop after this one approved unit. Report fixture timings as scenario
   and transport measurements, without extrapolating ARM execution or
   application speed. Scoped clear, Context reset/architecture replacement,
   CPU-state replacement, BasicBlock simplification, segment arithmetic,
   ARM execution/IR, solver and LLVM remain separate units.

## Preservation and reproduction

The initial 5,224-file dirty boundary is preserved through 5,221 unchanged
files and three exact documentation before-images. Production Rust, Cargo,
all earlier plans/recordings/generated wrappers/shadows, source pins and
historical evidence retain their bytes. Historical verifiers keep their
own boundaries; the new verifier reuses helpers only in memory and does
not reseal old reports.

[Validation](callback-removal-planning/validation.json) records fresh
workspace checks, 757 tests, all 45 retained native/Rust replays totaling
75,760 exact cases and checked source/DLL/tool identities. The
[measured map](callback-removal-planning/PORT_MAP.md) preserves all recording
source pins. This checkpoint generates no new Rust bridge and claims no
new-unit Rust diff/gate, benchmark, shadow or source activation.

Keep native builds and DLL-loaded checks in separate processes:

```powershell
python rust/callback-removal-planning/build.py
$removalPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$removalPythonRoot;$env:PATH"
python rust/callback-removal-planning/verify.py
```

Verifier phases: `native`, `workspace`, `retained`, `map`, `report`.
Frozen evidence rejects changes on rerun. Approval permits production
implementation of this one concrete unit, including the explicit safe Rust
extension above; source activation remains separate.
