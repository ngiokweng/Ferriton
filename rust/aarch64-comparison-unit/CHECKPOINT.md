# F4d: AArch64 conditional comparison programs

Complete under ADR-119, 2026-11-25; claim `codex-f4d-2026-11-25` is done.

## Public capability

Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute scalar W/X CCMP and CCMN, register and
five-bit immediate forms. Public programs chain comparisons, select values,
follow conditional paths and store results with symbolic/tainted inputs.

Preserve the native temporary expression before condition reads, a single
incoming-condition snapshot, nested flag ITEs and C/N/V/Z then PC publication.
Flags inherit temporary source taint even when fallback constants are selected;
condition-only taint is ignored. Comparison creates no path or conditionTaken
change. Actual returned expression roots, callback mutation/reentry and partial
errors retain their completed effects. Existing malformed operand, safe borrow
and migration-domain errors remain explicit. No unsafe or production dependency
is added.

Production: `arm-context-core/src/execution_comparison.rs` and shared dispatch
in `execution.rs`; [public tests](../arm-context-core/tests/aarch64_comparison.rs).
No new public API is required.

## Fresh evidence

All 21,139 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 64 retained
adapters freshly match 198,176 native/Rust cases; affected
F1/F2/F3/F4a/F4b/F4c/NOP gates pass. The measured map has
65 adapters/219,315 cases with unchanged recording source pins.
Twelve new public capability tests and one transport test join
1,062 passing workspace tests.
Workspace fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Isolated characterization fixtures average
947.257 us native versus 334.643 us Rust,
2.83x including setup, observations, JSON, traversal and bridge.
This measures the fixture, not application speed.

[Validation](../aarch64-comparison-integration/validation.json) |
[Gate](../aarch64-comparison-integration/gate.json) |
[Retained corpora](../aarch64-comparison-integration/retained.json) |
[Affected gates](../aarch64-comparison-integration/affected-gates.json) |
[Coverage](../aarch64-comparison-integration/coverage.json) |
[Native contracts](../aarch64-comparison-integration/native-contracts.json) |
[Measured map](../aarch64-comparison-integration/PORT_MAP.md) |
[Preservation](../aarch64-comparison-integration/preservation.json).

## Oracle and finite coverage

All 218 input-only programs succeed in pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`. The corpus contains 20,928
structured requests and 211 generated invalid requests. Native observations
repeat exactly and were sealed before changing production dispatch.
Register/immediate W/X forms cover all encoded conditions, all incoming flag
combinations and all fallback nibbles, with edge immediates and zero sources.
Six complete workloads compose comparisons with memory, selection and branches.

Supplemental independent native checks validate 32,768 condition/fallback
combinations, 28 arithmetic edge cases, 32 taint combinations and the incoming
HI snapshot trap with exact source/flag reads and C/N/V/Z/PC writes. Public
Rust tests independently exercise Boolean/arithmetic models, snapshot ASTs,
taint, symbolic flags, callback edits, replaced temporary roots, partial write
failure, public workloads, scoped execution and malformed/borrow boundaries.

The full-state corpus compares ASTs, effects, concrete/symbolic/taint/path
state, callbacks, modes, replacement roots and reentry/failures. Prepared
block routes use the source-derived IrBuilder loop around actual native
handlers because Python exposes no corresponding overload. Native and Rust
share input bytecode and serializers, not computed expected results.
ADR-029 preserves equivalent-key effect membership without pointer ordering.
Arbitrary decorated prepared operands, graph/destructor lifetimes and every
possible input are outside this finite evidence.

Historical sources, observations, bindings and receipts retain entry bytes
or exact before-images. Regenerated historical caches are restored from saved
entry bytes; no historical source/receipt exception is needed. No known
difference, float tolerance, gate waiver or source activation is introduced.
[Primary-source contracts](../research/aarch64-comparison-contracts.md).

## Reproduce

```powershell
$f4dPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4dPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4dPythonRoot/python.exe"
& "$f4dPythonRoot/python.exe" rust/aarch64-comparison-fixtures/native_contracts.py
& "$f4dPythonRoot/python.exe" rust/aarch64-comparison-fixtures/coverage.py
& "$f4dPythonRoot/python.exe" rust/aarch64-comparison-unit/verify.py
```

Individual phases accept `--phase`. Keep compilation and DLL-loaded checks
in separate processes. Locked offline workspace checks cover the unit-local
lockfile warning. Preserve historical verifier receipts.

## Remaining scope

F1-F3 and F4a-F4d are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, other memory
handlers and SIMD. Solver/LLVM, active lifecycle/suspended aliases and new
targets remain open. Whole-library migration is incomplete. Continue with one
coherent workload capability under ADR-112 and rust-anything.
