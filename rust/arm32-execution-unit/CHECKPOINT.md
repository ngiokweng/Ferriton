# F3: usable ARM32/Thumb program execution

Complete under ADR-115, 2026-11-25. Claim `codex-f3-2026-11-25` is done.
Follow [ADR-112's capability delivery policy](../delivery-plan.md).

## Public capability

The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute MOV/MOVW/MOVT, ADD/ADDW, SUB/SUBW, CMP/CMN,
word LDR/STR, B/BL/BLX/BX, CBZ/CBNZ, IT and decoded LSL/LSR forms. Existing
NOP/common IR remains shared. [Public Rust workloads](../arm-context-core/tests/arm32_execution.rs)
load, compute and store symbolic/tainted data; call and return across both
ARM/Thumb mode transitions; check all ARM condition truth tables and IT
flag suppression; preserve PC pipeline offsets, raw-PC links and partial
failures. Consumer code follows concrete PC around the public entry points.

Conditional instructions retain native old-value ITEs, eager reads and
expression publication even when false. Flags retain native order and
conditional taint; CBNZ preserves its inverted condition-taken quirk. BL
publishes LR then PC before taint and mode exchange. Source-PC values retain
the ordinary read callback/effect before their instruction-relative AST.
IT state stays in the existing decoder; its execution handler only advances
PC. Shift carry retains the native 65-bit AST and carry-read timing.

Production changes are in `arm-context-core/src/execution_arm32.rs`,
`execution_arm32_dataflow.rs` and the existing shared dispatch. The existing
AArch64 condition/path helpers gain only sibling visibility. No production
dependency or unsafe code is added. Malformed shift metadata and callbacks
that shrink prepared operands return safe errors; two regression tests
reproduce the previously possible Rust panics.

## Fresh evidence

All 13,663 new cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 60 retained adapters freshly match
124,912 cases. Affected F1/F2/NOP/ARM32 gates pass 12/12;
the measured map has 61 adapters/138,575 cases with unchanged recording
source pins. Fourteen public capability tests, two shift tests and one
transport test join 1,008 passing workspace tests; fmt/check/Clippy and
debug/release builds pass. Isolated fixture averages are 386.761 us
native versus 260.136 us Rust, 1.49x including setup, observations,
JSON, traversal and bridge. This is not an application-speed claim.

The input-only fixture set has 118 programs and 13,452 valid requests, plus
211 generated invalid-input cases. Every final native recording repeats
exactly. Public condition tests independently check 240 flag/condition
combinations; focused shift tests cover counts 0/1/31/32/33/255 and the
mandatory carry-read failure. Native cases and public tests are finite
regression evidence, not full ISA or graph/destructor equivalence.

[Validation](../arm32-execution-integration/validation.json) |
[Gate](../arm32-execution-integration/gate.json) |
[Retained corpora](../arm32-execution-integration/retained.json) |
[Affected gates](../arm32-execution-integration/affected-gates.json) |
[Measured map](../arm32-execution-integration/PORT_MAP.md) |
[Preservation](../arm32-execution-integration/preservation.json).

## Oracle and preservation boundary

Native fixtures invoke pinned solver-free Triton. Prepared block semantics
use the source-derived IrBuilder loop around native instruction handlers
because Python lacks that overload. Native and Rust share input-only
bytecodes and observable serializers; neither computes expected execution
results for the other. Source research is in
[data-flow contracts](../research/arm32-dataflow-contracts.md) and
[control-flow contracts](../research/arm32-controlflow-contracts.md).

An initial native repeat exposed allocator-dependent ordering of multiple
effect nodes with the same key. Its adapter/recording/source pin remain in
`arm32-execution-fixtures/preflight-pointer-order/`, excluded from final
counts. The final serializer applies ADR-029's accepted equivalent-key
membership rule, retaining all members and values in deterministic order.
Callback, expression, path and state-change order remain exact. The final
recording/generated bindings were sealed before wiring execution dispatch.
No expected mismatch was waived and no float tolerance or new normalization
contract was introduced.

Historical recordings, bindings, verifier receipts and the dirty entry
boundary retain bytes or exact approved before-images. Affected historical
gates run in isolated copies, using current production dependencies without
rewriting old receipts. Only the verification package is added to the
lockfile. Unit gate's error scan covers the catching transport; direct
public tests and partial-state observations additionally cover core errors.

## Remaining scope

Three execution capabilities are complete. F4, remaining ARM execution
coverage, is next proposed and unclaimed. Other native handlers, other
shifts, byte/halfword/multi-register/exclusive memory, SIMD, suspended
aliases/active lifecycle, solver/LLVM and additional targets remain open.
General entry points keep explicit errors for unported instructions and
malformed prepared operands. No source binding is activated.

## Reproduce

```powershell
$f3PythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f3PythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f3PythonRoot/python.exe"
& "$f3PythonRoot/python.exe" rust/arm32-execution-unit/verify.py
```

The verifier supports separate `--phase` commands for diagnosis. Preserve
historical receipts; use focused checks during development and the full
verifier at the capability integration milestone.
