# Context and callback-scoped mode controls

Claim `codex-callback-mode-plan-2026-11-24` prepares ADR-082 after the
completed ADR-081 concretization controls. This is a native planning
checkpoint. The proposed Rust implementation requires approval of this
one concrete unit.

## Proposed unit and order

1. Add `ArmContext::clear_modes(&mut self)`, clearing the existing shared
   Modes set. Clearing does not restore the constructor's default
   PC_TRACKING_SYMBOLIC flag.
2. Add `CallbackContext::set_mode(&mut self, mode: Mode, enabled: bool)`
   and `CallbackContext::clear_modes(&mut self)` as direct owner delegates.
   Reuse owning `set_mode`, `is_mode_enabled` and the existing Modes core.
3. Preserve one shared mode owner across Context, retained AST contexts
   and engines. Neither operation checks architecture, dispatches callbacks,
   resets engines, clears suppression, changes physical/taint/symbolic
   owners, allocates symbolic IDs nor rolls back earlier mutations on error.

No production crate, enum, storage algorithm or dependency is added.
Native Context mode methods are ordinary shared-set operations. A retained
AST context already lets callers reach shared modes indirectly; these
methods complete the direct Context facade.

The [rust-anything analysis](callback-mode-planning/analysis.json) has one
package, `adapter`, with one ready wave-0 PyO3 unit, `callback_mode.py`, the
sole `start_here` candidate. There are no kept/blocked adapter units or
missing/unknown dependency fits. This describes verification transport,
not ARM execution or a completed whole-library migration.

Read the [primary-source contracts](research/callback-mode-contracts.md)
and adapter risk sites at lines 27, 29, 31 and 34 before implementation.
The flagged string-offset operation is a tuple membership lookup, without
string slicing. Integer flags must reject booleans/floats, selectors must
be exact, and decoded object key sets are unordered. Keep Python JSON's
last duplicate-key value, escaped keys, negative zero and exact rejection
of malformed requests. Preserve observation/callback row order exactly.
No regex or application-text patterns are involved.

## Frozen native evidence

The [observer/model results](callback-mode-planning/native-results.json)
freeze 2,500 scenarios, with a baseline and ten deterministic comparisons
each: 25,000 comparison calls. The source-derived finite model checks all
26,700 complete rows and 227,000 object fields per pass. Four valid JSON
variants and 68 invalid requests produce 2,572 future bridge inputs.

The matrix covers all twelve declared modes, enable/disable/clear,
zero/full/single-bit/complement initial masks, both ARM targets, direct
controls, all five callback kinds, ordered two-callback chains, failure
after committed mode edits, concrete-kind sticky suppression on retry,
symbolic retry without that suppression, and unconfigured direct/symbolic
`processCallbacks` calls. Repeat direct controls and callback retries
observe idempotence and the retained mode state.

Every snapshot queries flags through the real Context. A previously
retained AstContext constructs `bvor(bv(7,8),bv(0,8))`: AST_OPTIMIZATIONS
returns the left owner, CONSTANT_FOLDING otherwise returns a BV, and
neither enabled returns BVOR. The preexisting BVOR remains unchanged.
Selected seeded register/memory owner IDs, physical values, taint, AST-context
identity and expression/variable counters are independently checked.
A temporary SymbolicEngine observation copy is destroyed before every
callback/control boundary; no copy artificially retains owners there.

Enclosing MEMORY_ARRAY memory-write synchronization can allocate ARRAY
and STORE after the callback edits modes. Its counters are explicitly
modeled as effects of that write, separate from allocation-free mode edits.
The matrix does not newly measure nested dispatch, symbolic null returns,
array/aligned read branches, every registry/path/owner lifetime, or actual
instruction execution. Finite traces do not establish complete public API
or application equivalence. No behavior waiver or float tolerance is added.

## Implementation and proof after approval

1. Copy the frozen adapter to a new reference, changing only the observer
   DLL location. Analyze/bridge that unit and record all 2,572 frozen
   inputs before production edits. Keep this observer, model, native
   observations and source pins unchanged.
2. Add only the three Context/scoped methods, with concise public
   docstrings. Use short shared-mode borrows; release them before nested
   Context operations. Keep mode consumers, storage, reset, engines,
   callback lists and suppression algorithms unchanged.
3. Add meaningful binding-free tests for shared mode identity, all declared
   flags/clear, unconfigured calls, current AST factory behavior, unchanged
   old nodes/selected owner state/counters, ordered callbacks, committed
   failures and retry suppression. Replay every frozen complete row through
   the production APIs. Nested/null or additional storage/lifetime claims
   require separately recorded native witnesses before they are reported.
4. Require exact build/diff, a bridge-inclusive benchmark, four shadow
   modes and all source-aware gate checks. Rebuild/replay all 43 retained
   adapters, run locked offline workspace checks and measure the adapter
   map without changing historical recording source pins.
5. Stop after this approved unit. Report fixture timing as transport and
   scenario cost; do not claim an ARM execution/application speedup.

## Deferred CPU-state replacement

The [separate source research](research/concrete-state-contracts.md)
finds that `setConcreteState` copies donor CPU callback routing as well as
physical state. ARM32 assignment also preserves destination Thumb/IT state.
The current Context-owned callback model does not represent a donor handler
owner. A full setter therefore needs its own safe routing/lifetime design
and native plan; copying values and calling the new all-controls would omit
valid observable behavior. It is not part of this proposed mode unit.

Callback-list mutation, Context reset/architecture replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. Existing Rust borrow-conflict boundaries and prior allocation,
ID-wraparound, invalid-metadata/private-state, invalidated-reference,
cyclic-graph and unbounded-recursion exclusions remain.

## Preservation and reproduction

The initial 4,855-file dirty boundary is preserved: 4,852 files remain
unchanged in place and MAP/HANDOFF/DECISIONS have exact before-images.
Production Rust, Cargo files, prior plans, recordings, generated bindings,
source locks and historical evidence retain their bytes. Historical
verifiers keep their original preservation boundaries; they are not edited
or resealed. New evidence rejects byte changes on rerun.

The [validation receipt](callback-mode-planning/validation.json) records
fresh locked offline workspace checks and all 740 tests, retained native/Rust
replays, the [measured map](callback-mode-planning/PORT_MAP.md), native
source/DLL identities and the retained source-aware gate executable.
No new Rust implementation, bridge, diff/gate, benchmark or source activation
is claimed at this planning checkpoint.

Keep native compilation and DLL-loaded verification in separate processes:

```powershell
python rust/callback-mode-planning/build.py
$modePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$modePythonRoot;$env:PATH"
python rust/callback-mode-planning/verify.py
```

Phases: `native`, `workspace`, `retained`, `map`, `report`. The verifier
reuses historical retained-replay mechanics only in memory, with this
checkpoint's output root and preservation boundary. Approval permits
implementation of this single unit only.
