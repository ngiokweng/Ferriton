# Context and callback-scoped mode controls

ADR-083 implements the user-approved [ADR-082 plan](../callback-mode-plan.md),
claim `codex-callback-mode-2026-11-24` (2026-11-24).
The user approved this one unit with "是".

## Production change

`ArmContext::clear_modes` clears the existing shared Modes set, including
the constructor-default PC_TRACKING_SYMBOLIC flag. Scoped CallbackContext
now exposes `set_mode` and `clear_modes` as owner delegates. All three
methods require no architecture or symbolic engine. They retain the existing
mode owner, AST contexts, engines and callback suppression flags.

Retained AST contexts immediately observe mode edits in subsequent factory
calls; existing nodes keep their graph. Earlier mode changes survive a
later callback error. A failed concrete callback keeps that kind suppressed
on retry, while symbolic callbacks still retry. No production dependency,
mode consumer, storage algorithm, callback-list or lifecycle implementation
changes. The exact production patch contains only these three methods.

## Behavior evidence

The [validation receipt](../callback-mode-integration/validation.json)
records 2,783/2,783 matching recorded cases, including all 2,572 frozen
planning inputs. Source-aware gate passes every check, 12/12. The generated
shadow replays all cases in old, shadow, new and original-override modes,
with no mismatches and an explicitly checked per-unit override.

The unchanged native observer repeats 2,500 scenarios ten times, checking
all 26,700 complete source-derived rows and 227,000 object fields per pass.
Both ARM targets, all twelve declared modes, direct controls, five callback
kinds, ordered callbacks, committed failures, retries and unconfigured
direct/symbolic dispatch match. Snapshots query real flags, retained-AST BVOR
factory kind/owner behavior, old-node kind/value, selected seed owner IDs,
physical state, taint and expression/variable counters. Observation copies
are destroyed before every callback/control boundary.

Enclosing MEMORY_ARRAY writes may allocate ARRAY/STORE after the mode edit.
Those counters are independently modeled as effects of the enclosing write;
the mode controls themselves allocate no symbolic IDs.

Twelve additive native/Rust JSON cases cover overwritten NaN/Infinity,
escaped duplicate keys, an oversized ignored integer and a deeply nested
ignored value. They have 120 deterministic native comparisons and are
stored separately in [transport-observations.jsonl](../callback-mode-integration/transport-observations.jsonl).
The initial recording and frozen plan retain their bytes. The verification
adapter uses Python's stdlib JSON parser through its existing PyO3 dependency
to preserve those parsing rules. It does not import or call the original
adapter/observer from Rust. Production cores remain binding-free.

Five new binding-free integration tests cover shared/default modes, actual
seed state, ordered callbacks, committed concrete failures and unconfigured
symbolic retries. Two verification tests cover strict integer/duplicate-key
semantics and the distinction between failed-write and retry allocations.
Full workspace fmt, locked offline all-target check, warnings-denied Clippy,
747 tests, debug and release builds pass.

All 43 retained adapters rebuild and freshly match 69,562 native/Rust cases.
The [measured map](../callback-mode-integration/PORT_MAP.md) contains 44
adapters and 72,345 recorded cases, with every recording source pin unchanged.
The twelve additive JSON cases are separate from that recorded-case total.

## Measured fixture cost and limits

The bridge-inclusive benchmark measures 213.302 us native versus 71.440 us
Rust per scenario, 2.99x, with a ship verdict. It includes JSON parsing,
serialization, transport, seeding and observation; it does not measure
the three direct mode methods or ARM instruction/application performance.

No known-difference waiver or float tolerance is introduced. These finite
traces do not establish full API/application equivalence, full registry/path
or weak-owner lifetime behavior, nested callback dispatch, symbolic null-return
failures or array/aligned read branches. Existing caller-held Rust borrow
conflicts and prior allocation, ID-wraparound, invalid-metadata/private-state,
invalidated-reference, cyclic-graph and unbounded-recursion exclusions remain.

Callback-list/Context lifecycle mutation, CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. CPU-state copying still needs the donor callback-owner/routing
design documented in [primary-source research](../research/concrete-state-contracts.md).

## Preservation and reproduction

The initial 4,933-file dirty boundary is preserved through 4,927 unchanged
files and six exact approved before-images. Cargo adds only this verification
package. Existing dependency entries and all production dependency manifests
retain their bytes. Frozen planning, prior recordings, generated wrappers,
source locks and historical evidence remain unchanged.
The [preservation audit](../callback-mode-integration/AUDIT.md) describes the
boundary; the receipt checks all 39 source-lock entries, 51 researched native
sources, pinned checkout, observer/dependency DLLs and the retained gate tool.

Use isolated Python 3.14.6 and separate build/DLL-loaded processes:

```powershell
$modePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$modePythonRoot;$env:PATH"
python rust/callback-mode-unit/verify.py
```

Phases: `workspace`, `retained`, `unit`, `bench`, `report`. Current receipts
may be refreshed; recordings, generated wrappers, frozen planning and
historical evidence remain byte-checked. Historical verifiers retain their
original preservation boundaries. The gate's standalone-lock advisory refers
to the absent local unit lockfile; workspace checks use the workspace
lock with `--locked --offline`.

Stop at this completed unit. No original source binding is activated and no
next unit has started. Load rust-anything on continuation.
