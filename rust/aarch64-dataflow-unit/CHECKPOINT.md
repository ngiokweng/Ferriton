# F1: usable AArch64 integer data-flow execution

Complete under ADR-113, 2026-11-25. Claim
`codex-f1-2026-11-25` is done. This is one capability delivery under
[ADR-112](../delivery-plan.md), encompassing its handlers, entry points,
scoped execution and block integration.

## Public capability

`ferriton-arm-context-core` now provides:

- `ArmContext::processing(&InstructionHandle)` and
  `build_semantics(&InstructionHandle)`.
- `processing_block(&mut BasicBlock, address)` and
  `build_semantics_block(&mut BasicBlock)`.
- The same four operations on the actual `CallbackContext` owner.
- `ExecutionFault`, retaining native NO_FAULT=0 and FAULT_UD=3.

Supported AArch64 integer handlers are MOV, MOVZ, MOVN, MOVK, ADD/SUB
(including flag-setting forms), CMP, CMN, NEG/NEGS, LDR, STR and NOP.
They use existing decorated operands, symbolic expression/AST factories,
taint, LEA, modes and concrete callbacks. Existing NOP methods retain
their API and behavior while sharing IR and expression publication.

A binding-free consumer can execute `LDR; ADD; STR; NOP` with symbolic,
tainted inputs and inspect the stored result, PC, flags and instruction
effects. [Public Rust workloads](../arm-context-core/tests/aarch64_dataflow.rs)
exercise this capability directly, without the verification bridge.

Blocks decode completely before execution; prepared blocks retain their
metadata and addresses. Execute stored instructions in place without a
whole-Instruction or Context clone. Keep short instruction edits around
callbacks, native C/N/V/Z/PC publication order, W/X insertion and zero-
register aliases, memory access before base writeback, native fault
termination and partial changes on callback/decode errors. The existing
expression factories now support both shared handles and exclusive block
storage through one implementation.

## Evidence

| Check | Fresh result |
| --- | --- |
| Native repeat characterization | 5,168 identical paired comparisons before production changes |
| New recorded differential corpus | 5,206 / 5,206, covering 76 bytecode programs, six entry routes, numeric boundaries, modes and callback failures/nesting |
| New gate | 12 / 12 |
| Shadow old / shadow / new / original override | 5,206 cases per mode, zero mismatches |
| Retained native / Rust regression | All 58 previous adapters, 112,895 / 112,895 cases |
| Measured map | 59 adapters, 118,101 cases, unchanged recording source pins |
| Public binding-free capability tests | 14 passed |
| Verification transport workload test | 1 passed |
| Full workspace | fmt, locked offline all-target check, warnings-denied Clippy, 977 tests, debug and release builds passed |

[Validation](../aarch64-dataflow-integration/validation.json) |
[Gate](../aarch64-dataflow-integration/gate.json) |
[Retained regression](../aarch64-dataflow-integration/retained.json) |
[Measured map](../aarch64-dataflow-integration/PORT_MAP.md) |
[Benchmark](../aarch64-dataflow-integration/bench.json).

Isolated fixture timing across the recorded requests averages
713.045 us native versus 181.413 us Rust, **3.93x**, bridge included.
This includes setup, AST/effect observation and JSON serialization; it is
not an application or direct instruction-handler speed measurement.

## Oracle and preservation boundary

Use the pinned solver-free Triton Python bindings for public observations.
Python exposes native block processing but only single-instruction
prepared semantics; prepared block routes therefore use a source-derived
copy of the native IrBuilder loop around real native handlers. This
decomposition is explicitly part of the characterization seam, not an
independent full native block-API invocation. Native and Rust observations
include concrete state, expression roots/metadata, effects, taint and
ordered callbacks, not complete graph/destructor lifetime behavior.

The original 5,206-case recording was sealed before production changes.
After recording, caught callbacks and the prepared block loop were moved
to private adapter helpers and the export's source-line metadata refreshed.
The gate's textual raise scan had classified caught failures as uncaught
export errors. Re-recording after this organization-only change retained
the entire cases file byte for byte. The initial adapter and fingerprints
remain in [the fixture evidence](../aarch64-dataflow-fixtures/recording-refresh.json).
No mismatch, expected result, tolerance or known-difference exception was
changed to pass a check. The gate scans the catching transport; direct
Rust tests and recorded observations additionally check core failure state.

Historical sources, verification scripts, cases and generated bindings
retain their bytes. The existing numeric core becomes a direct Context
dependency; no new external production dependency or unsafe code is added.
One new PyO3 package is verification-only. Map staging hardlinks immutable
data and copies references needing source-pin line-ending recovery.
Root Cargo.lock is checked by locked workspace commands despite the
unit-local gate's existing missing-lockfile warning.

## Limits and next capability

General entry points reject unported instruction types with an explicit
migration-domain error before common IR mutation, after processing decode.
They do not fabricate native faults or successful execution. Prepared
malformed/non-integer operand shapes return a safe Rust error instead of
performing undefined native vector indexing. Existing safe handle-borrow
and processing-buffer boundaries remain. Suspended aliases and active
Context lifecycle replacement are not claimed by this capability.

SIMD, branches/calls/returns, other native load/store handlers (including
LDUR/STUR), remaining instruction families, general ARM32/Thumb execution,
solver/LLVM and new release targets remain open. The native fixture set is
selected coverage, not every ISA encoding or every Cartesian combination.
F2 is the next proposed capability: AArch64 conditional paths integrated
with these same entry points, comparisons, PC/path/taint state and complete
program workloads. Stop after F1; no F2 implementation is claimed.

## Reproduce

```powershell
$f1PythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f1PythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f1PythonRoot/python.exe"
& "$f1PythonRoot/python.exe" rust/aarch64-dataflow-unit/verify.py
```

The verifier runs workspace, retained, unit, bench and map in separate
processes before combining receipts. Individual `--phase` commands are
available for diagnosis. During development use affected tests/diffs;
the full sequence is an integration milestone, not a per-API loop.
