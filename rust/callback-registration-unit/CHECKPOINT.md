# Callback-scoped registration and live append dispatch

ADR-085 implements the user-approved [ADR-084 plan](../callback-registration-plan.md),
claim `codex-callback-registration-2026-11-24`. The user approved this one
concrete unit with "是".

## Production change

`CallbackContext` exposes six existing owning registration flavors:
`on_memory_read`, `on_memory_read_mut`, `on_register_read`, `on_memory_write`,
`on_register_write` and `on_symbolic_simplification`. These delegate to the
owning Context and retain its typed closures, caller-selected IDs, shared
memory-read list and closure lifetime requirements. Registration requires
no architecture and never resets suppression, engines or mode state.

The three existing dispatch loops now check the live length after each
callback. This matches native std::list appends: newly registered entries
join the active traversal after the existing tail. Each invocation retains
only its current Rc, allowing Vec reallocation during registration without
a borrowed entry. Equal IDs remain separate entries. There is no production
traversal cap or recursion limit; callbacks must terminate their own programs.

Preserve concrete same-kind suppression and committed failures, immediate
cross-kind nested visibility, guarded symbolic reentry, symbolic retry and
exact null-return errors. The separate memory-read path still refreshes LEA
after each callback before clearing suppression or advancing. Callback
removal/clear, Context lifecycle and production dependencies are unchanged.

## Behavior evidence

All 3,415 recorded cases match exactly, including all 2,993 frozen planning
inputs across `scenario` and `lea_scenario`. The source-aware gate passes
12/12 checks. Four generated shadow modes replay both exports without a
mismatch; the per-unit original override is explicitly checked.

The unchanged native matrix repeats 2,862 scenarios ten times, independently
checking all 51,870 complete event/snapshot rows and 224,202 row fields per
pass. Coverage includes both ARM targets, all five kinds, unconfigured
registration/symbolic dispatch, immediate same/cross-kind append, existing
tails, duplicate identities, finite chain depths zero through two, nested
dispatch, exceptions/null returns, committed appends and retry suppression.
Snapshots query actual retained AST identity/value, selected owner IDs,
physical/taint/mode state and expression/variable counters. Registry
observation copies die before the next callback boundary.

Six native/Rust scenarios actually edit the live memory operand, exercise
callback and LEA-refresh failures, and check retained LEA values/identity.
During a failing nested register callback, Rust consumes an actual operand
observation cloned immediately before refresh; it cannot borrow the active
mutable operand again. The clone is consumed before error propagation. This
transport detail does not change the production memory-read implementation
or establish a new weak-owner lifetime claim.

Twenty-four additional native/Rust transport cases, separate from the frozen
recording, cover overwritten nonstandard numbers, escaped duplicate keys,
integer-vs-float/bool flags, negative zero, a large overwritten integer,
excessive integer digits and deep ignored nesting. They undergo ten native
comparisons each. The verification adapter uses existing PyO3 and Python's
stdlib JSON parser for exact parsing rules; it never imports the original
adapter or observer. Production cores remain binding-free.

Seven new binding-free tests cover all six scoped registration methods,
live append/tail order, duplicate IDs, chained symbolic reentry, committed
throw/null failures, suppression and actual mutable-read/LEA failure paths.
Three verification tests cover exact JSON flags, symbolic null/retry chains
and appended mutable-read observations.

Full workspace fmt, locked offline all-target check, warnings-denied Clippy,
757 tests, debug and release builds pass. All 44 retained adapters rebuild
and freshly match 72,345 native/Rust cases. The measured map contains 45
adapters and 75,760 recorded cases, preserving every recording source pin.
The 24 additional transport cases are separate from that total.

See [validation](../callback-registration-integration/validation.json) and
the [measured map](../callback-registration-integration/PORT_MAP.md).

## Performance and limits

Fixture timings are recorded in
[bench.json](../callback-registration-integration/bench.json). Each includes
serialization, JSON parsing, seeding, observation and the bridge. They do
not measure direct registration methods or ARM instruction/application speed.

| Recorded export | Native per call | Rust per call | Speedup |
| --- | ---: | ---: | ---: |
| scenario | 181.839 us | 33.378 us | 5.45x |
| lea_scenario | 7.982 us | 3.508 us | 2.28x |

Both exports receive a ship verdict. The reported geometric mean is 3.52x;
these are recorded-fixture averages, including malformed-request cases.

No known-difference waiver or float tolerance change is introduced. Finite
traces establish the measured scenarios, not complete API/application
equivalence. Symbolic replacement nodes, appends from nested callbacks to
an ancestor's active kind, full registry/path/weak-owner lifetimes, disabled
read callbacks and array/aligned branches are not newly measured. Existing
Rust borrow-conflict boundaries and native allocation, ID-wraparound,
invalid-metadata/private-state, invalidated-reference, cyclic-graph and
unbounded-recursion exclusions remain.

Scoped removal/clear and Context reset/architecture replacement, CPU-state
replacement, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM remain separate. No original source binding is activated.

## Preservation and reproduction

The initial 5,115-file boundary is preserved through 5,109 unchanged files
and six exact approved before-images. Cargo adds only this verification
package; existing dependency entries and production manifests retain their
bytes. Frozen planning, earlier recordings, generated wrappers/shadows,
source locks and historical proofs remain unchanged. All 39 source-lock
entries, 52 researched native sources, pinned checkout, dependency/observer
DLLs and the retained source-aware gate executable are checked.

Use isolated Python 3.14.6 and separate build/DLL-loaded phases:

```powershell
$registrationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$registrationPythonRoot;$env:PATH"
python rust/callback-registration-unit/verify.py
```

Phases: `workspace`, `retained`, `unit`, `bench`, `report`. Current receipts
may be refreshed; original recordings, generated wrappers, frozen planning
and historical evidence are byte-checked. Historical verifiers retain
their original boundaries and are not resealed. The gate's local-lockfile
advisory refers to the absent unit lockfile; workspace checks use its
existing lock with `--locked --offline`.

Stop after this completed unit. Load rust-anything on continuation and
obtain approval of the next concrete unit before implementing it.
