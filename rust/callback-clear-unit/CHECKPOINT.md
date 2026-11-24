# Callback-scoped clear checkpoint

ADR-089 implements the approved [ADR-088 plan](../callback-clear-plan.md),
claim `codex-callback-clear-2026-11-24`. The user approved the concrete unit
and its explicit Rust-only active-clear policy with "是". Frozen planning,
recordings and all earlier dirty workspace contents retain their bytes.

## Production behavior

`CallbackContext::clear_callbacks()` delegates to the existing owning
`ArmContext::clear_callbacks()`. Owning and scoped methods are documented.
Clear needs no architecture, removes every registration and leaves concrete
suppression alone. The three loops, Rc cursor helper, callback storage,
production dependencies, engines, modes and state algorithms are unchanged.

The approved Rust extension commits clear immediately, finishes the current
callback and any required memory LEA refresh, then ends each affected
traversal at its existing missing-anchor check. Callback/refresh errors still
propagate at their original stage; symbolic null retains its exact error
before the cursor check. Successful work follows the existing suppression
reset; errors retain sticky concrete suppression. Fresh same-ID registrations
have distinct Rcs, survive clear and can appear in fresh dispatch, subject to
existing suppression. They cannot revive erased current/ancestor cursors.

Only each current or suspended invocation retains its current Rc. Noncurrent
captures lose their store owners immediately; active captures remain owned
through their success/error paths, including LEA refresh. No list snapshot,
unsafe code, traversal cap, active-stack registry or new production dependency
is introduced. Finite capture probes do not establish destructor order/reentry
or full graph/registry/path-owner lifetime equivalence.

## Separate evidence domains

Native equivalence covers owning clear only after every traversal has
returned or unwound. All 3,500 recorded original/Rust cases match exactly,
including every one of the 3,289 frozen planning inputs. Source-aware gate
passes 12/12; old, shadow, new and original-override modes replay the full
corpus with zero mismatches. Generated bindings and shadow retain their
bytes. No known-difference waiver, tolerance change or recording edit is used.

The unchanged native/model matrix checks every 60,224 complete event/state
row and 577,472 field per pass across 3,200 scenarios, repeated ten times
(32,000 comparisons). It covers both ARM targets, unconfigured symbolic
dispatch, all five kinds, duplicate IDs, repeated idle clear, concrete and
symbolic failures, all 32 reinstallation masks, the actual defined guard
and finite capture weak probes. Snapshots query actual retained AST
identity/value, physical values, mode mask, selected seed expression IDs,
taint, allocation counters and surviving closure tokens. Temporary registry
copies used to observe counters die before later callback boundaries.

Twenty-four separate JSON traps additionally match original and Rust results
with 240 repeated original-adapter comparisons: overwritten NaN/Infinity,
negative zero, large overwritten integers, excessive integer digits and
deep overwritten nesting. Verification uses Python stdlib JSON through the
existing PyO3 bridge. Rust never imports the original adapter/observer;
production remains binding-free.

**Active scoped clear is a Rust-only extension.** Native normal return after
clearing active list anchors would increment an invalidated iterator. No
native active-clear cases or timings are claimed. Native clear-then-throw/null
lifetime variants remain uncharacterized, rather than all being declared
undefined. Idle native replay cannot establish scoped-clear equivalence.

Nine binding-free Rust-only tests separately cover all five active kinds,
immutable/mutable memory registrations, immediate/idempotent clear,
same-ID re-registration, fresh nested visibility and concrete suppression,
cross-kind/symbolic ancestor clearing, current/suspended/noncurrent capture
retention, committed errors/nulls, actual LEA refresh after clear, new
register callbacks during refresh and clear from a refresh callback.
They distinguish callback failure before refresh from refresh failure and
check sticky memory/register retries. Three verification-port tests cover
strict JSON typing, idle capture release/defined guard and symbolic null retry.

All 46 retained adapters rebuild and freshly match 80,445 native/Rust cases.
The measured map has 47 adapters and 83,945 recorded cases with unchanged
source pins. Workspace fmt, locked offline all-target checks, warnings-denied
Clippy, 780 tests and debug/release builds pass.
[Validation](../callback-clear-integration/validation.json) |
[Measured map](../callback-clear-integration/PORT_MAP.md).

## Measured performance and limits

[Benchmark](../callback-clear-integration/bench.json) includes JSON
parsing/serialization, fixture setup, observations and the bridge. Across
the 3,500 recorded idle-scenario cases, native averages 248.025 us per call
and Rust 64.527 us, a 3.84x speedup with a ship verdict. Malformed requests
are included. This measures the owning-clear verification scenario and
transport, not the direct clear method, active scoped clear, ARM execution
or application speed.

No new equivalence claim covers arbitrary symbolic replacement, full
destructor/graph ownership, disabled/array/aligned reads, Context lifecycle,
CPU-state replacement, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver or LLVM. Existing borrow conflicts, invalid metadata,
allocation/ID overflow, cycles and unbounded recursion retain their boundaries.
The original library is not activated and the whole-library migration remains
incomplete.

## Preservation and reproduction

The initial 5,487-file dirty boundary is preserved through 5,481 unchanged
files and six exact approved before-images. Cargo adds only the new
verification package; existing dependency entries and production manifests
retain their bytes. Frozen planning, original recordings, generated files
and historical evidence are unchanged. All 39 source-lock entries,
52 researched native source fingerprints, pinned checkout, native/observer/
dependency DLLs and source-aware gate executable are checked.
[Preservation audit](../callback-clear-integration/AUDIT.md).

Use isolated Python 3.14.6 and keep compilation and DLL-loaded phases separate:

```powershell
$clearPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$clearPythonRoot;$env:PATH"
python rust/callback-clear-unit/verify.py
```

Phases: `workspace`, `retained`, `unit`, `bench`, `report`. Current receipts
may be refreshed; historical verifiers retain their original preservation
boundaries and are not resealed. Gate's missing-unit-lockfile advisory refers
to the unit-local lockfile; workspace checks use the existing workspace lock
with `--locked --offline`. Stop after this completed approved unit. Load
rust-anything on continuation before selecting the next bounded unit.
