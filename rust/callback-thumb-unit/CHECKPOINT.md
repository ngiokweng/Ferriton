# Callback-scoped Thumb checkpoint

ADR-093 implements the user-approved [ADR-092 plan](../callback-thumb-plan.md),
claim `codex-callback-thumb-2026-11-24`. The user's "開始" approves this
single unit. Frozen planning, native sources/observer/model/observations,
previous recordings/generated files and the initial dirty workspace retain
their bytes.

## Production behavior

`CallbackContext::is_thumb()` returns the owner's actual current ARM32 flag;
`set_thumb(bool)` immediately delegates to the owner and returns unit.
AArch64 and an unconfigured Context return false and ignore setters. Concise
owning/scoped docs describe the contract. The setter neither writes the PC
nor dispatches another callback. CPU algorithms, engine owners, callbacks,
traversal/storage, suppression, LEA work and production dependencies are
unchanged. There is no new unsafe code or lifecycle policy.

An ARM32 PC write calls its callbacks before committing the requested PC.
The last callback's flag is visible to the pending write: an odd PC turns
Thumb on when false; even PC does not turn Thumb off. Stored PC clears bit
zero. Thus a scoped query can observe false before a successful odd write
turns the actual owning flag true. A callback error keeps its explicit
mutation but skips the pending write and retains concrete-kind suppression.
Retry can commit the odd write without dispatching that callback again.
Symbolic errors/null, same/cross-kind nesting and LEA refresh retain their
existing order and error behavior.

## Evidence and boundaries

The new bridge exactly matches all 1,412 recorded cases, including every
one of the 1,201 frozen planning inputs. Recording preceded production
edits. The new reference differs from the frozen adapter only in relative
DLL location. No recording, normalization, output projection, tolerance or
known-difference waiver was changed to obtain these results.

Every Thumb field in the new bridge is an actual owning or scoped Rust
query. Callback visits and setter snapshots read `CallbackContext` directly.
There is no cached flag and no output projection. ADR-091's earlier trace
retains its cached-owning-observation boundary; it is not changed or used
as new callback-local evidence.

The source-aware gate passes 12/12. All four generated shadow modes replay
the full corpus with zero mismatches. Three verification Rust tests check
strict JSON/duplicate-key rules, committed flag changes before odd-PC retry,
and refresh-failure suppression. Twenty-four separate JSON traps compare
native/Rust with 240 repeated original comparisons, including overwritten
nonfinite tokens, excessive integer digits and overwritten deep nesting.
Stdlib JSON is called through existing verification-only PyO3; production
imports no Python, native observer or independent model.

The unchanged native matrix repeats 1,056 scenarios ten times: all 25,400
complete ordered rows and 212,984 row fields/pass match the independent
source-derived model. It covers both targets, unconfigured symbolic
dispatch, all five kinds, both duplicate-ID callback slots, initial/target
flags, repeated setters, throw/null, same/cross-kind nesting, odd/even PC
writes, retries, real LEA success/failure, representative physical state,
symbolic seeds, taint, modes, counters, AST and finite capture probes.

Eight binding-free Rust tests cover all five kinds plus mutable/immutable
memory facades, both targets, actual queries before/after repeated setters,
two PC callbacks with different target flags, odd/even pending PC writes,
committed errors/sticky retries, unconfigured and configured symbolic null,
nested visibility, capture/seed/AST/taint/mode retention and real LEA ordering.
These tests exercise the actual production core with no verification crate.

This unit adds no decoder/IT, exclusive Context API, active lifecycle or
donor CPU replacement support. It establishes no new full owner/destructor,
arbitrary symbolic replacement, disabled/array/aligned read, BasicBlock,
segment arithmetic, ARM execution/IR, solver or LLVM equivalence. Existing
borrow-conflict, invalid-metadata, allocation/ID-overflow, cyclic-graph and
unbounded-recursion boundaries remain. The whole-library migration is open.

## Validation, timing and preservation

See [validation.json](../callback-thumb-integration/validation.json),
[bench.json](../callback-thumb-integration/bench.json),
[the measured map](../callback-thumb-integration/PORT_MAP.md), and
[the preservation audit](../callback-thumb-integration/AUDIT.md).

All 48 retained adapters freshly match 84,754 native/Rust cases. The map
has 49 adapters/86,166 cases with unchanged recording source pins. Workspace
fmt, locked offline all-target checks, warnings-denied Clippy, 802 tests and
debug/release builds pass. Scenario timing: 199.787 us native versus 56.832 us Rust (3.52x),
with a ship verdict.

Scenario timing includes JSON parsing/serialization, fixture construction,
observations, malformed requests and bridge transport. It measures neither
direct Thumb-method cost nor decoder, ARM execution or application speed.

The initial 5,862-file boundary is preserved through 5,856 unchanged files
and six exact before-images. Cargo adds only the verification package;
existing dependency entries and production manifests retain their bytes.
Older verifiers retain their original boundaries and are not resealed.

## Reproduction

```powershell
$thumbPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$thumbPythonRoot;$env:PATH"
python rust/callback-thumb-unit/verify.py
```

Phases: workspace, retained, unit, bench, report. Run builds and DLL-loaded
checks in separate processes. The verifier reuses historical mechanics only
in memory with this checkpoint's own preservation boundary. Native observer
rebuild instructions remain in the frozen plan. No source activation or
next unit is part of this checkpoint. Load rust-anything on continuation.
