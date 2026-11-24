# Callback-scoped Thumb query and setter plan

ADR-092 native planning checkpoint, 2026-11-24. Claim
`codex-callback-thumb-plan-2026-11-24`. Implementation awaits approval of
this one bounded unit. Continue from completed ADR-091 while preserving its
recordings, unprojected observations and initial dirty workspace.

## Proposed production change

Add only these methods to the scoped `CallbackContext`:

```rust
pub fn is_thumb(&self) -> bool;
pub fn set_thumb(&mut self, thumb: bool);
```

Delegate to the existing owning `ArmContext` methods and document both
owning/scoped query and setter. ARM32 queries its actual current flag and
sets it immediately. AArch64 and an unconfigured Context return false and
ignore the setter. There is no architecture error, new callback dispatch,
PC write, CPU/engine replacement or change to suppression. All five callback
kinds can use these operations, including direct unconfigured symbolic
dispatch. [Primary-source research](research/callback-thumb-contracts.md).

ADR-091's verification trace cached its last actual owning Thumb observation
because this scoped query was absent. This unit will query actual scoped
state at every callback visit and setter. Preserve ADR-091's evidence as
recorded; do not rewrite its bridge or retroactively strengthen its claim.

## Concrete ordering

An ARM32 PC write dispatches callbacks before writing the PC. After callback
success, an odd requested PC turns Thumb on if it is false; an even requested
PC does not turn Thumb off. Stored PC clears bit zero. Thus a scoped setter
can report false inside the callback even though the successful pending odd
PC write subsequently makes the owning query true. AArch64 retains its
own ordinary PC write behavior and has no Thumb state.

A callback exception leaves its explicit Thumb mutation committed, skips
the pending access and retains existing concrete-kind suppression. A retry
can then perform the pending PC write without calling that callback.
Symbolic null/exception paths preserve the mutation and existing error
order. Later callbacks observe the immediate flag, with duplicate public
IDs remaining separate registrations. Same-kind concrete nesting stays
suppressed; cross-kind nesting and bounded symbolic nesting remain valid.

Memory callbacks retain the real LEA refresh after each successful entry
and before suppression resets. The native header defaults force=true.
Callback failure skips refresh; a failure from the LEA register callback
propagates before the next memory entry. Neither error rolls back Thumb.
The setter itself performs no refresh and changes no physical register.

## Native evidence and analyzer order

The new [observer, model and verifier](callback-thumb-planning/) characterize
1,056 scenarios, each repeated ten times: 10,560 deterministic comparisons.
Every complete ordered row matches an independently source-derived model:
25,400 rows and 212,984 row fields per pass. Six valid transport variants
and 139 malformed inputs freeze 1,201 future bridge inputs. No output field
is projected away, and every recorded Thumb observation comes from the
actual native query.

The matrix covers ARM32/AArch64 plus unconfigured explicit symbolic dispatch;
all five callback kinds; initial true/false, setter true/false, repeated
setters, both positions among duplicate-ID registrations, success/throw/
symbolic null, same/cross-kind nesting, actual odd/even PC writes, committed
failures and sticky retries. Real mutable memory operands distinguish LEA
refresh success, skipped refresh and register-callback refresh failure.
Snapshots retain representative physical state, seeded symbolic IDs/values,
mode flags, taint, counters, AST identity/value and finite capture probes.
These probes do not establish complete owner/destructor lifetimes.

`rust-anything analyze` selects `callback_thumb.py` first: one adapter package,
wave 0, PyO3 bridge, ready with readiness 84. This verification seam has no
keep/blocked units or external dependencies with missing/unknown crate fit.
It is not an analysis of the entire C++ library. Existing owning lifecycle
APIs remain in Rust; active scoped reset/reselection is blocked pending a
separate owner/anchor policy. Donor CPU copying is a separate contract.
UI/unrelated original tooling remain outside the accepted ARM library slice;
solver and LLVM require their previously deferred capability decisions.

Analyzer risks at `adapter/callback_thumb.py:27,30,32,34` were inspected.
The schema set is compared only for membership, never emitted in set order;
`.index` resolves fixed tuples, not offsets into strings; exact Python int
checks exclude bool/float before unsigned conversion. Preserve duplicate and
escaped JSON keys and overwritten nonfinite tokens. No regex is involved.
The existing verification-only PyO3 dependency may call stdlib JSON for this
transport; production remains binding-free and must not import the native
observer, Python adapter or independent model.

## Implementation after approval

1. Create a new reference from the frozen adapter, changing only the DLL's
   relative location. Analyze/bridge one unit and record all 1,201 frozen
   inputs plus generated edge cases before production edits. Check every
   frozen result against the unchanged observations, without projection,
   tolerance or known-difference waiver. Capture real test calls when present.
2. Add the two scoped delegates and concise owning/scoped docs. Keep CPU
   algorithms, flags, PC assignment, callback traversal/storage, engines,
   suppression, LEA refresh and production dependencies unchanged. Add no
   unsafe code, new policy, source activation or lifecycle delegate.
3. Write the verification implementation only in generated `src/port.rs`.
   Use real owning/scoped Rust APIs for every Thumb observation, including
   inside callbacks; do not cache or synthesize the flag. Keep bindings and
   wrappers tool-owned; refresh if signatures change.
4. Add binding-free tests for all five kinds and both memory facades, both
   targets and unconfigured symbolic dispatch; both slots, repeated setters,
   same/cross-kind nesting, odd/even PC writes, committed failure/sticky retry,
   symbolic null, retained seeds/modes/taint/AST/captures and actual LEA error
   order. Preserve prior recordings and tests. No new decoder/IT, exclusive
   Context API, lifecycle or instruction-execution claim belongs here.
5. Build, require exact diff on every recorded case, benchmark with bridge
   costs reported as scenario/transport costs, generate/replay four shadow
   modes and pass the source-aware 12-check gate. Rebuild/replay all 48
   retained adapters, run locked offline workspace checks and produce a
   separate measured map. Stop after this single implementation checkpoint.

## Preservation and reproduction

The baseline archives three documentation before-images and fingerprints
5,781 initial files. All initial production Rust, Cargo files, recordings,
generated bindings and historical proofs must retain their bytes. Only
`MAP.md`, `HANDOFF.md` and `DECISIONS.md` may change from that baseline, with
their exact originals preserved. The new observer links to the existing
pinned native DLL, without modifying its checkout or rebuild. Historical
verifiers retain their own boundaries; do not reseal them.

The retained map comprises 48 adapters and 84,754 recorded cases. Fresh
retained replays, workspace checks and the isolated map are required by
[the checkpoint verifier](callback-thumb-planning/verify.py); their results
are sealed in [validation.json](callback-thumb-planning/validation.json).
No new Rust diff, gate, benchmark, bridge or activation is claimed by this
planning checkpoint.

```powershell
$thumbPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$thumbPythonRoot;$env:PATH"
python rust/callback-thumb-planning/build.py
python rust/callback-thumb-planning/verify.py
```

Phases: native, workspace, retained, map, report. Keep builds and DLL-loaded
checks in separate processes. Stop for approval of this concrete plan and
its two delegates, as rust-anything requires. BasicBlock simplification,
segment arithmetic, donor CPU routing, active lifecycle replacement, ARM
execution/IR, solver and LLVM remain separate. Load rust-anything next.
