# Callback clearing: native idle contract and proposed scoped Rust extension

ADR-088 planning checkpoint (2026-11-24), claim
`codex-callback-clear-plan-2026-11-24`. Production implementation requires
approval of this concrete unit, including its explicit Rust-only policy.

[Primary-source contracts](research/callback-clear-contracts.md) |
[Native/model results](callback-clear-planning/native-results.json) |
[Frozen inputs](callback-clear-planning/inputs.jsonl) |
[Validation](callback-clear-planning/validation.json) |
[Measured map](callback-clear-planning/PORT_MAP.md).

## Proposed unit and order

The previous ADR-087 scoped-removal implementation is complete. The next
bounded unit adds a documented `CallbackContext::clear_callbacks(&mut self)`
delegate to the existing `ArmContext::clear_callbacks`, and documents that
owning method. Reuse the current Vec/Rc stores and ADR-087 cursor helper.
No loop rewrite, suppression reset, traversal cap, active-stack registry,
unsafe code or new production dependency is proposed.

[Analyze](callback-clear-planning/analysis.json) identifies exactly one
adapter unit, `callback_clear.py`, in package `adapter`, wave 0, readiness
84, with a PyO3 verification bridge and one `scenario` export. This is the
first and only proposed unit. There are no `keep` or `blocked` units, external
dependencies or `none`/`unknown` crate fits in this adapter analysis. The
analysis describes the verification seam; it is not evidence that the whole
Triton implementation is portable or complete. PyO3 remains verification
only; the production API remains a binding-free Rust library.

Analyzer risks at `adapter/callback_clear.py:27,29,31,33` were inspected:
fixed schema keys are compared as a set, never emitted in set order; values
require exact Python `int`, excluding bool and floats, before bounded native
unsigned conversion; enum lookup accepts only declared strings; tuple
unpacking/range membership introduces no source-language string offsets.
Preserve decoded/duplicate/escaped JSON key behavior and exact malformed
results. The new adapter uses no regex. Verification may reuse Python stdlib
JSON through existing PyO3, as earlier units do; production never imports
the adapter or native observer.

## Two explicit behavior domains

**Native equivalence covers owning clear only when all traversals have
returned or unwound.** Native clear empties all five lists and sets its
defined guard false. It requires no architecture, is idempotent and does not
reset concrete suppression, modes, engines, AST context, selected symbolic
owners, IDs, taint or physical state. Re-registering callbacks restores the
defined guard. A concrete error followed by owning clear/re-registration
still leaves that kind suppressed; symbolic throw/null does not introduce a
concrete suppression flag.

**The proposed scoped method is a safe Rust extension.** A normally returning
native callback that clears its own list invalidates its active range-for
iterator. Clearing from nested callbacks also erases suspended ancestors'
anchors. These paths are excluded from native replay and native performance
claims. Clear-then-throw/null lifetime combinations remain uncharacterized;
the invalid-increment argument does not prove every such path undefined.
Idle-clear native results must not be reported as proof of scoped equivalence.

Approval explicitly accepts this policy, reusing ADR-087:

1. Clear commits immediately and drops all registration-store owners. Keep
   only each invocation's existing current Rc. Noncurrent captures can die
   immediately; currently executing or suspended callbacks remain owned
   until their existing paths release those Rcs. Do not retain a list snapshot.
2. Finish the current callback. Propagate its existing error; symbolic null
   still yields the existing null-node error before any anchor check.
3. For memory reads with a LEA, perform the existing LEA refresh before the
   cursor check, including any newly registered register callbacks. Clear
   does not skip refresh. Callback/refresh failure propagates with the current
   sticky suppression; success follows the existing reset sequence.
4. After successful callback/LEA completion, each traversal whose current Rc
   no longer appears ends at `next_callback`. Introduce no new error merely
   because clear erased an active anchor. Apply this independently to inner
   and suspended outer traversals.
5. Registrations made after clear remain installed. Reusing an ID creates a
   different Rc and cannot revive an erased cursor. Fresh nested dispatch
   sees new registrations subject to the existing concrete same-kind
   suppression and caller-bounded symbolic recursion; later top-level
   dispatch sees them too. They do not join the erased traversal on return.

## Frozen native evidence and limits

The new observer invokes `Context::clearCallbacks` only outside live
traversals. It freezes 3,200 scenarios, each checked against every row of an
independent source-derived model and repeated ten times: 32,000 deterministic
comparisons, 60,224 complete rows and 577,472 row fields per pass.
Six valid transport variants and 83 malformed requests yield 3,289 future
bridge inputs. The observer never calls native scoped clear.

The matrix covers ARM32/AArch64 and unconfigured symbolic invocation; all
five kinds; one/two registrations with duplicate public IDs; successful
callbacks, concrete/symbolic throw and symbolic null; one/two clears after
return/unwind; and every one of the 32 reinstallation masks. All five kinds
are retried before and after reinstallation. A wrong AST overload observes
the actual Context defined guard without executing a callback. Full snapshots
check actual retained AST identity/value, physical values, mode mask, selected
seed expression IDs, taint, allocation counters and surviving capture tokens.
Temporary engine copies used for counter observation die before later events.

Weak probes measure finite callable-capture ownership. They do not establish
destructor order/reentry or full AST/expression/variable/registry/path-owner
lifetime equivalence. Post-clear missing-removal errors and actual LEA-refresh
failures are not newly modeled here; prior removal evidence is retained.
LEA behavior during active clear belongs to the separate Rust-only tests below.

## Implementation and proof after approval

1. Copy the frozen adapter into a new reference, changing only its observer
   DLL path. Analyze/bridge this single unit and record all 3,289 frozen
   inputs before production edits. Keep frozen observations/model/source
   inventory byte for byte. Write verification port logic in `src/port.rs`;
   generated bindings remain tool-owned.
2. Add the scoped delegate and concise owning/scoped docstrings explaining
   arguments, unit return and active-clear behavior. Leave the existing
   `next_callback`, all three loops, stores and suppression paths unchanged.
3. Replay all frozen native rows through production owning APIs, then add
   direct binding-free tests for the new scoped policy. These tests are
   explicitly Rust-only and must not enter native match or benchmark counts.

| Rust-only test family | Required observable policy |
| --- | --- |
| All five active callback kinds | Current callback finishes; erased tails do not run; later dispatch has no old callbacks |
| Immutable/mutable memory-read registrations | Both facades clear the same live stores |
| Clear twice; clear then same-ID registration | Idempotent clear; fresh Rc remains installed but does not revive erased cursor |
| Fresh nested calls after registration | Concrete same-kind remains suppressed; cross-kind and guarded symbolic dispatch see new entries |
| Nested ancestor clear | Each affected current/suspended traversal ends after its own successful boundary |
| Clear then callback error or symbolic null | Original error precedes cursor completion; concrete retry remains sticky |
| Clear inside actual memory callback | LEA refresh still occurs and can invoke newly registered register callbacks |
| Clear from register callback during LEA | Pending memory anchor stays erased; refresh success/failure and sticky retry preserve existing order |
| Finite current/suspended/noncurrent captures | Noncurrent owners release promptly; active Rc owners release when each path finishes/unwinds |

4. Require build, exact recorded diff, source-aware gate, bridge-inclusive
   idle-fixture benchmark and four shadow modes. A passing native gate covers
   the owning adapter; direct tests cover the scoped extension. Never invent
   native active-clear observations or record Rust results as native truth.
   Report benchmark numbers solely as idle scenarios/transport measurements.
5. Rebuild and replay all 46 retained adapters, run locked offline workspace
   checks and update the measured map without changing historical source
   pins. Stop after this one approved implementation unit. Original source
   activation remains separate.

## Preservation and reproduction

This planning checkpoint preserves the initial 5,408-file dirty boundary:
5,405 files in place and three exact documentation before-images. Production
Rust, Cargo, prior plans/recordings/generated bindings/shadows and historical
evidence retain their bytes. Historical verifiers retain their own boundaries;
shared helpers are rebound only in memory under this checkpoint's baseline.
The pinned checkout, 39 source-lock entries, 52 researched native sources,
native/dependency/retained observer DLLs and source-aware gate tool are checked.

Fresh workspace and retained results are recorded in
[validation](callback-clear-planning/validation.json). No scoped method or
Rust verification bridge is generated at this planning checkpoint; no new
Rust diff, gate, benchmark, shadow or source activation is claimed.

Keep native compilation and DLL-loaded phases in separate processes:

```powershell
python rust/callback-clear-planning/build.py
$clearPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$clearPythonRoot;$env:PATH"
python rust/callback-clear-planning/verify.py
```

Verifier phases: `native`, `workspace`, `retained`, `map`, `report`. Frozen
evidence rejects changed bytes on rerun. Approval permits only this bounded
implementation and its explicit Rust extension. Context architecture/reset,
CPU-state replacement, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate. Existing invalid metadata,
allocation/ID overflow, cycles, unbounded recursion, caller-held conflicting
Rust borrows, destructor reentry and array/aligned-read boundaries remain.
