# Callback-scoped physical architecture clear checkpoint

ADR-091 implements the user-approved [ADR-090 plan](../callback-architecture-clear-plan.md),
claim `codex-callback-architecture-clear-2026-11-24`. The user's "是"
approved this single unit. The frozen plan, native sources/observer/model,
unprojected observations, earlier recordings and historical proofs retain
their bytes.

## Production behavior

`CallbackContext::clear_architecture()` delegates to the existing owning
method and returns its unit success or exact unconfigured architecture error.
Owning and scoped methods now have concise docstrings. Physical clear zeroes
register/memory storage while retaining CPU/engine owners, modes, AST,
symbolic seeds and their values, taint, IDs, callback entries/captures and
concrete suppression. The CPU clear algorithms, three traversal loops,
cursor helper, storage and production dependency manifests are unchanged.

Clear does not end a traversal. Pending reads see cleared physical values;
successful pending writes commit after callback completion and use existing
Context concretization. Callback errors retain the committed clear, skip
the pending write and retain concrete-kind suppression. Symbolic errors/null
keep their previous behavior. Same-kind concrete nested dispatch stays
suppressed; other kinds and caller-bounded symbolic nesting remain possible.

Memory LEA refresh still follows each successful memory-read callback,
before suppression resets. The header's force=true default updates both AST
and numeric address. A callback failure skips refresh; a register callback
error during refresh leaves its previous operand and sticky flags. This is
native physical-clear behavior, separate from ADR-089's Rust-only policy
for erasing callback registrations.

## Evidence domains

The new verification bridge exactly matches all 809 recorded cases, including
all 598 frozen inputs. Recording preceded production changes. The only
approved output projection removes the native-only `exclusive` snapshot
field in the new reference before recording. Each frozen output is checked
against the same projection; no existing recording or frozen unprojected
native observation changed. The Rust Context bridge never fabricates a tag
constant or calls the native observer/model as its implementation.

The source-aware gate passes 12/12. Old, shadow, new and original-override
modes replay all 809 cases with zero mismatches. Generated bindings and
shadow retain their hashes. Three verification Rust tests cover strict JSON
tokens/duplicate keys, retained seed/capture state and refresh-failure retry.
Twenty-four separate JSON traps additionally compare native/Rust, including
overwritten nonfinite tokens, excessive integer digits and overwritten deep
nesting; 240 repeated original comparisons are retained. Python stdlib JSON
is used only through the existing verification PyO3 dependency.

The unchanged native matrix repeats 480 scenarios ten times: 4,800
deterministic comparisons. All 11,346 complete unprojected native rows and
92,184 row fields/pass match the independent source-derived model. Actual
native tags remain in this separate frozen evidence. The matrix includes
both ARM targets, all five kinds, duplicate IDs/positions, repeated clear,
same/cross-kind nesting, pending operations, callback throw/null, retries,
actual LEA success/failure, retained state/capture probes, Thumb and propagated
unconfigured symbolic errors.

Eight binding-free Rust tests exercise both real Context CPUs, all five
kinds plus immutable/mutable memory facades, both clearing positions,
idempotence, pending reads/writes, committed errors/sticky retry, symbolic
null retry, caught/propagated unconfigured errors, nested concrete suppression,
capture retention and actual LEA callback/refresh failures. A separate test
within those eight queries both real standalone CPU cores for exclusive-tag
survival, including wrapped addresses, and ARM32 Thumb survival.

The scoped view has no Thumb query. Its trace carries the last actual owning
Thumb observation; the owning API queries it again after each dispatch.
Direct tests check real post-dispatch Thumb. These callback-local trace
fields do not constitute an independent in-callback Thumb measurement.
Likewise, CPU-core tag tests do not claim to query tagged private Context
state. IT decoder state is source-derived and unchanged, without a new
decoder witness. Finite captures do not prove full graph/registry/path-owner
lifetimes or destructor order/reentry.

## Validation and performance

Current measured results and fixture timings are recorded in
[validation.json](../callback-architecture-clear-integration/validation.json),
[bench.json](../callback-architecture-clear-integration/bench.json) and the
[adapter map](../callback-architecture-clear-integration/PORT_MAP.md).
All 47 retained adapters freshly match 83,945 native/Rust cases. The measured
map has 48 total adapters and 84,754 recorded cases with unchanged source
pins. Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
791 tests and debug/release builds pass.

Benchmark timing includes fixture setup, JSON parsing/projection/serialization,
observations, malformed requests and bridge transport. Native averages
170.595 us per scenario, Rust 44.234 us: 3.86x, with a ship verdict.
It does not establish direct clear-method, ARM execution or whole-application speed. No native
active registration-clear or new reset/reselection/CPU replacement behavior
is inferred.

No new equivalence claim covers arbitrary symbolic replacements, full owner
lifetimes, area/disabled/ARRAY/ALIGNED branches, symbolic LEA bases, clear
from a LEA register callback, Context reset/reselection, donor CPU-state
replacement, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver or LLVM. Existing borrow conflicts, invalid metadata, allocation/ID
overflow, cyclic graphs and unbounded recursion retain their boundaries.

## Preservation and reproduction

The initial 5,671-file workspace boundary is retained through 5,665 unchanged
files and six exact approved before-images. Cargo adds only this verification
package; all previous package entries and production manifests retain their
bytes. Frozen planning, recordings, generated wrappers and historical evidence
are not resealed. All 39 source locks, 52 native source fingerprints, pinned
checkout, selected retained observer/dependency DLLs and source-aware gate
tool are checked. [Audit](../callback-architecture-clear-integration/AUDIT.md).

```powershell
$architectureClearPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$architectureClearPythonRoot;$env:PATH"
python rust/callback-architecture-clear-unit/verify.py
```

Phases: workspace, retained, unit, bench, report. Keep compilation and DLL-loaded
phases in separate processes. Current implementation receipts may be refreshed;
historical verifiers keep their original boundaries. The unit-local lockfile
advisory is separate from the locked workspace checks. Stop after this approved
unit. No original binding is activated and no next unit is started. Load
rust-anything on continuation.
