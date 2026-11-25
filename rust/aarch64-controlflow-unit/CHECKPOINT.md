# F2: usable AArch64 conditional execution paths

Complete under ADR-114, 2026-11-25. Claim `codex-f2-2026-11-25` is done.
This is one capability delivery under [ADR-112](../delivery-plan.md).

## Public capability

The binding-free `ArmContext` processing/prepared semantics operations,
for both Instruction handles and BasicBlocks, now execute B/B.cond,
BL/BLR/BR/RET, CBZ/CBNZ, TBZ/TBNZ and TST. Existing callback-scoped
entry points execute the same handlers on the active owner. The new
`CallbackContext::set_register_taint` delegate supports taint changes
during execution callbacks.

Public Rust consumers can follow concrete PC through compare/test
diamonds, calls/returns and bounded loops, using F1's arithmetic and
memory operations. [Thirteen public tests](../arm-context-core/tests/aarch64_controlflow.rs)
include a complete compare/branch/call/return/store program with both
outcomes. Traversal is consumer/test code around the public APIs; no
second emulator or execution engine was added.

Handlers share existing AST/expression factories, PathManager, taint and
IR. Preserve exact PC/LR expression and write ordering, flag-read order,
path alternatives and thread IDs, returned simplification expressions,
callback reentry and partial failures. RET adds no path; unconditional B
leaves condition-taken unchanged; false conditional outcomes preserve an
existing true value. Equal target/fallthrough addresses retain both native
taken path records. TST clears carry/overflow taint and retains native
C/N/V/Z publication order. A branch before a block tail raises the native
guard after completing branch effects.

Production changes are in [execution.rs](../arm-context-core/src/execution.rs)
and [execution_controlflow.rs](../arm-context-core/src/execution_controlflow.rs).
One verification-only PyO3 adapter characterizes the whole capability.
The old data-flow test's unported-instruction witness changes from B to
still-unported EOR, preserving its assertions and purpose.

## Evidence

| Check | Fresh result |
| --- | --- |
| Input-only bytecode fixtures | 55 programs, including multi-block diamonds, call/return and countdown workloads |
| Native characterization | 6,600 valid requests plus 211 generated invalid-input cases; all 6,811 repeat identically before production changes |
| New differential corpus | 6,811 / 6,811 exact matches |
| New gate | 12 / 12 |
| Shadow old / shadow / new / original override | 6,811 cases per mode, zero mismatches |
| Retained native / Rust regression | All 59 previous adapters, 118,101 / 118,101 cases |
| Affected retained gates | F1 data-flow and NOP/common IR, both 12 / 12 |
| Measured adapter map | 60 adapters, 124,912 cases; unchanged recording source pins |
| New binding-free capability tests | 13 passed; includes all 16 condition encodings over all 16 flag combinations |
| New transport test | 1 passed |
| Context focused regression | 293 tests passed across 34 suites; warnings-denied all-target Clippy passed |
| Full workspace | fmt, locked offline all-target check, warnings-denied Clippy, 991 tests, debug/release builds passed |

[Validation](../aarch64-controlflow-integration/validation.json) |
[Gate](../aarch64-controlflow-integration/gate.json) |
[Retained regression](../aarch64-controlflow-integration/retained.json) |
[Affected gates](../aarch64-controlflow-integration/affected-gates.json) |
[Measured map](../aarch64-controlflow-integration/PORT_MAP.md) |
[Preservation](../aarch64-controlflow-integration/preservation.json).

The [isolated fixture benchmark](../aarch64-controlflow-integration/bench.json)
averages 684.274 us native versus 153.525 us Rust, **4.46x**, including
setup, JSON, bridge, block traversal and AST/effect/path observations.
This does not measure application or direct instruction-handler speed.

## Oracle and preservation boundary

Native fixtures invoke the pinned solver-free Triton Python bindings.
Prepared block semantics retain the source-derived IrBuilder loop around
real native single-instruction handlers because Python does not expose
the prepared-block overload. Native and Rust share input-only bytecodes
and observable serializers, not a generated expected-result model.
[Primary-source contracts](../research/aarch64-controlflow-contracts.md)
and independent Rust condition truth tables complement the finite corpus.

An initial preflight tried a condition-taken setter absent from the native
Python API. Its failed adapter/recording are retained under
`aarch64-controlflow-fixtures/preflight-unsupported-setter/`. It is excluded
from all final counts. The corrected adapter and exact final recording
were sealed before production edits and remain unchanged. A separate
[native repeated-execution probe](../aarch64-controlflow-fixtures/sticky-native.json)
reaches and checks sticky condition-taken through actual public operations.
No mismatch, expected result, tolerance or known difference was changed.

All 7,585 existing entry files are preserved as 7,575 unchanged in-place
files and ten exact approved before-images.
Original recordings, generated bindings and historical verifier receipts
retain bytes. Only the new verification package is added to Cargo.lock;
production dependencies remain unchanged and no unsafe code is added.
Affected historical gates run in isolated copies with identical Rust
sources, generated Python loaders and cases, rebased dependency paths and
copied bytecode fixtures, preserving their original receipts. Locked
workspace commands validate the root lockfile alongside unit gate warnings.

The current verifier regenerates shadow bindings into a fresh file and
compares their bytes with the canonical wrapper, so rerunning it preserves
the previous wrapper. Loaded-DLL and build phases run in separate processes.
The gate's error scan covers the catching verification adapter; recorded
partial-state observations and direct Rust tests additionally check core
failures.

## Limits and next capability

Supported decoded integer forms retain the existing explicit malformed-
operand, borrow and migration-domain errors. Finite workloads do not prove
all encodings, callback schedules or graph/destructor lifetimes. Pointer-
authenticated branches, conditional selects/comparisons, other remaining
handlers, general ARM32/Thumb execution, suspended aliases/active lifecycle,
solver/LLVM and new targets remain open. Two execution capabilities, F1
and F2, are complete; adapter count does not mean whole-library completion.

F3, ARM32/Thumb program execution, is next proposed and unclaimed.

## Reproduce

```powershell
$f2PythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f2PythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f2PythonRoot/python.exe"
& "$f2PythonRoot/python.exe" rust/aarch64-controlflow-unit/verify.py
```

Use focused affected tests/diffs during development and the full verifier
at the capability milestone. Individual `--phase` commands support diagnosis.
