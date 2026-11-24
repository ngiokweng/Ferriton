# Callback-scoped removal and stable live traversal

ADR-087 implements the user-approved [ADR-086 plan](../callback-removal-plan.md),
claim `codex-callback-removal-2026-11-24`. The user approved this concrete
unit with "是". Frozen planning and earlier implementation evidence retain
their bytes.

## Production change

`CallbackContext::remove_callback(kind, id)` delegates to the owning Context.
Removal needs no architecture, erases the earliest matching registration
within its kind, preserves duplicate entries and returns the existing exact
missing-ID error. It changes no engines, modes, physical/taint/symbolic state
or suppression flags.

A small `next_callback` helper uses the invocation's existing current Rc
as the registration identity. Each of the three live dispatch loops advances
from that entry's current position after callback success. The normal case
checks the unchanged slot directly; preceding erasure triggers a position
search. Public IDs cannot serve as anchors because duplicates are valid.
Vec/Rc storage stays intact and only the current callback is retained.
Removed noncurrent closure captures are released promptly.

Memory reads locate the next entry after callback and LEA refresh succeed,
preserving the existing suppression-reset sequence. Register callbacks
inside refresh and nested callbacks which edit a suspended ancestor list
therefore cannot make a preceding removal skip the next surviving entry.
Removed upcoming entries stay skipped; appended entries join the traversal.

The approved safe Rust extension handles an erased active anchor by ending
that affected traversal after callback/LEA success. It returns the current
symbolic owner and performs normal suppression reset. Failures still propagate
at their original stage. Native ordinary-return active erasure invalidates
its iterator, so this extension has no native-equivalence claim. Active
erasure followed by an exception remains a separate lifetime question.
No new error, panic, dispatch registry, storage replacement, production
dependency, traversal cap or scoped clear facade is added.

## Behavior evidence

All 4,685 recorded cases match exactly, including all 4,263 frozen inputs
across `scenario` and `lea_scenario`. Source-aware gate passes 12/12.
Four generated shadow modes replay both exports without mismatch; the
original override is explicitly verified. No recording, known-difference
waiver or float tolerance is changed.

The unchanged native matrix repeats 4,104 scenarios ten times, checking
all 86,873 complete independently source-derived event/snapshot rows and
431,611 row fields per pass. It covers both ARM targets, all five kinds,
unconfigured symbolic dispatch, preceding/following/duplicate/same-active-ID
erasure, caught and propagated absence, remove then append, same-kind nested
suppression, guarded symbolic nesting, nonactive ancestor erasure, committed
throw/null outcomes, retries and owning clear/re-registration after unwind.
Forty-eight scenarios exercise actual mutable operands and removal from
memory callbacks or register callbacks during LEA refresh. Some failures
precede their planned erasure; the rows retain that distinction.

Weak probes observe each native/Rust callback's separate capture sentinel,
confirming immediate noncurrent capture expiration and surviving captures.
Snapshots query actual retained AST identity/value, physical values, mode
mask, selected symbolic owner IDs, taint and expression/variable counters.
Observation copies die before later callback boundaries. During register
callbacks, the Rust LEA fixture consumes an actual operand clone captured
immediately before refresh; the live mutable operand cannot be borrowed
again there. This is not a full AST/registry weak-lifetime witness.

Eight new binding-free tests exercise live erasure for all kinds, equal-ID
anchors, prompt capture release, nested ancestor relocation, errors/nulls,
LEA refresh and post-failure suppression. Three of those tests separately
exercise the safe Rust extension: self erasure, an anchor erased during
LEA refresh and an ancestor anchor erased by a nested callback. Three bridge
tests check strict parsing, same-active-ID erasure and refresh relocation.

Twenty-four separate native/Rust JSON traps undergo ten native comparisons
each. They cover overwritten NaN/Infinity and large integers, exact integer
flags, negative zero, escaped keys, excessive integer digits and ignored
deep nesting. These are additional evidence outside the frozen recording.
The parser uses Python stdlib JSON through the existing verification PyO3
dependency; production stays binding-free and never imports the oracle.

All 45 retained adapters freshly match 75,760 native/Rust cases. The measured
map contains 46 adapters and 80,445 recorded cases, preserving every recording
source pin. Workspace fmt, locked offline all-target check, warnings-denied
Clippy, 768 tests, debug and release builds pass.
[Validation](../callback-removal-integration/validation.json) |
[Measured map](../callback-removal-integration/PORT_MAP.md).

## Performance and limits

[Benchmark](../callback-removal-integration/bench.json) measures recorded
fixtures including JSON parsing/serialization, state setup, observations and
bridge calls. Malformed requests are part of those averages.

| Export | Native per call | Rust per call | Speedup |
| --- | ---: | ---: | ---: |
| scenario | 197.730 us | 44.414 us | 4.45x |
| lea_scenario | 35.492 us | 8.462 us | 4.19x |

Both exports receive a ship verdict; the geometric mean is 4.32x. These
are scenario/transport measurements, not direct removal-method or ARM
instruction/application speed measurements.

Finite witnesses establish the listed scenarios. They do not establish
complete API/application equivalence, arbitrary symbolic replacements,
destructor order/reentry, full registry/path/AST weak-owner lifetimes,
disabled reads or array/aligned branches. Existing caller-held Rust borrow
conflicts and native allocation, ID-wraparound, invalid metadata/private
state, invalidated reference, cyclic graph and unbounded-recursion boundaries
remain. Native active-entry erasure and scoped clear remain outside the
equivalence domain. Context lifecycle, CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM are
separate units. No original source binding is activated.

## Preservation and reproduction

The initial 5,302-file dirty boundary is preserved through 5,296 unchanged
files and six exact approved before-images. Cargo adds only this verification
package; existing dependency entries and production manifests retain their
bytes. Frozen plans, original recordings, generated wrappers/shadows and
historical evidence remain unchanged. All 39 source-lock entries, 52 native
source fingerprints, pinned checkout, observer/dependency DLLs and retained
source-aware gate executable are checked.
[Preservation audit](../callback-removal-integration/AUDIT.md).

Use isolated Python 3.14.6 and keep build and DLL-loaded phases separate:

```powershell
$removalPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$removalPythonRoot;$env:PATH"
python rust/callback-removal-unit/verify.py
```

Phases: `workspace`, `retained`, `unit`, `bench`, `report`. Current receipts
may be refreshed; frozen planning, recordings, generated files and historical
evidence are byte-checked. Historical verifiers retain their original
preservation boundaries and are not resealed. Gate's missing-unit-lockfile
advisory refers to the unit-local lockfile; workspace checks use the existing
workspace lock with `--locked --offline`.

Stop after this completed approved unit. Load rust-anything on continuation
and obtain approval of the next concrete unit before implementing it.
