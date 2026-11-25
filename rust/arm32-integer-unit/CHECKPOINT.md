# F4e: ARM32/Thumb integer programs

Complete under ADR-120, 2026-11-25; claim `codex-f4e-2026-11-25` is done.

## Public capability

Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute ARM32/Thumb scalar AND/BIC/EOR/ORR/ORN/MVN,
TST/TEQ, ASR/ROR/RRX/CLZ, ADC/SBC/RSB/RSC, MUL/MLA/MLS,
SMULL/UMULL/SMLAL/UMLAL and SDIV/UDIV. Existing LSL/LSR and ADD/SUB remain
integrated. Public ARM and Thumb programs load symbolic/tainted values,
mix/shift, multiply/divide and store results without Python.

Preserve native conditional ITEs, flag order, callback staging and completed
partial effects. MLA/MLS omit accumulator taint; long products publish low
then high before spreading taint. Native raw-PC readers, ORN's condition
snapshot, RRX carry-taint rule, zero-divisor ITEs, 96-bit multiplication trees
and expression comments remain exact. Existing safe-borrow, malformed-operand
and migration-domain diagnostics remain explicit. No production dependency
or unsafe code is added. No new public entry point is needed.

Production: `arm-context-core/src/execution_arm32_logical.rs`,
`execution_arm32_multiply.rs`, ARM32 dispatch/validation and existing arithmetic
helpers. [Public tests](../arm-context-core/tests/arm32_integer.rs).

## Fresh evidence

All 17,159 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 65 retained
adapters freshly match 219,315 native/Rust cases; all eight affected
F1/F2/F3/F4a-d/NOP gates pass. The measured map has
66 adapters/236,474 cases with unchanged recording source pins.
Eight new public workload tests, seven logical/shift tests and one transport
test join 1,078 passing workspace tests.
Workspace fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Isolated characterization fixtures average
359.994 us native versus 228.240 us Rust,
1.58x including setup, observations, JSON, traversal and bridge.
This measures the fixture, not application speed.

[Validation](../arm32-integer-integration/validation.json) |
[Gate](../arm32-integer-integration/gate.json) |
[Retained corpora](../arm32-integer-integration/retained.json) |
[Affected gates](../arm32-integer-integration/affected-gates.json) |
[Coverage](../arm32-integer-integration/coverage.json) |
[Native contracts](../arm32-integer-integration/native-contracts.json) |
[Measured map](../arm32-integer-integration/PORT_MAP.md) |
[Preservation](../arm32-integer-integration/preservation.json).

## Oracle and finite coverage

All 223 input-only programs succeed in pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`. Native observations repeat exactly
and are sealed before production dispatch wiring. The corpus has 16,948
structured requests and 211 generated invalid requests, covering 25 new native
handler IDs. ARM register/decorated/modified-immediate/S forms, conditional
execution, compact and wide Thumb forms, IT consumers, overlapping operands,
edge shift counts and divisors compose into caller programs. Only forms
decoded to the declared native scalar handlers are included.

Independent native models check 512 carry/reverse arithmetic cases,
576 multiply/long-accumulate/divide cases and 144 shift boundaries.
Public Rust tests independently model arithmetic and run symbolized/tainted
load/mix/multiply/divide/store programs in ARM and Thumb. They also cover
scoped prepared blocks, paired-write failures, flag-write failures, source
overlap and distinct accumulator/carry taint.

The full-state corpus compares ASTs, effects, concrete/symbolic/taint/path
state, callbacks, modes, replacement roots and reentry/failures. Prepared
block routes use the source-derived IrBuilder loop around actual native
handlers because Python exposes no corresponding overload. Native and Rust
share input bytecode and serializers, not computed expected results.
ADR-029 preserves equivalent-key effect membership without pointer ordering.
Arbitrary prepared graph edits, unsupported packed/DSP forms, graph/destructor
lifetimes and every possible input are outside this finite evidence.

Historical sources, observations, bindings and receipts retain entry bytes
or exact before-images. Regenerated historical caches are restored from saved
entry bytes. No known difference, tolerance, gate waiver or activation occurs.
Primary sources: [logical/shift contracts](../research/arm32-integer-logical-contracts.md)
and [arithmetic/multiply contracts](../research/arm32-integer-arithmetic-contracts.md).

## Reproduce

```powershell
$f4ePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4ePythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4ePythonRoot/python.exe"
& "$f4ePythonRoot/python.exe" rust/arm32-integer-fixtures/native_contracts.py
& "$f4ePythonRoot/python.exe" rust/arm32-integer-fixtures/coverage.py
& "$f4ePythonRoot/python.exe" rust/arm32-integer-unit/verify.py
```

Individual verifier phases accept `--phase`. Keep compilation and DLL-loaded
checks in separate processes. Locked offline workspace checks cover the
unit-local lockfile warning. Preserve historical verifier receipts.

## Remaining scope

F1-F3 and F4a-F4e are delivered. General bitfields, further ARM32 scalar/DSP
handlers, remaining memory handlers and SIMD remain open. Solver/LLVM,
active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and rust-anything, keeping related handlers together.
