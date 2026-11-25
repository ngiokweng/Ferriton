# F4b: AArch64 arithmetic programs

Complete under ADR-117, 2026-11-25; claim `codex-f4b-2026-11-25` is done.

## Public capability

The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X ADC/ADCS, SBC/SBCS, NGC/NGCS,
MUL/MNEG, MADD/MSUB, SDIV/UDIV; SMADDL/SMSUBL/SMULL/SMNEGL and
UMADDL/UMSUBL/UMULL/UMNEGL; SMULH/UMULH. Public programs load,
multiply/accumulate/divide and store symbolic/tainted values, propagate
carries/borrows and branch on arithmetic flags. No new public API is required.

Carry inputs retain their register-read effects. Flags use the actual returned
destination expression and native C/N/V/Z order; SBC retains source-1 range
metadata. Division preserves the zero-divisor ITE and wrapping signed overflow.
Long/high multiplication retains signed/unsigned extension and accumulator-left
AST shapes. All source operands are read before constructing the operation;
taint is queried after publication callbacks. Partial errors preserve completed
state. Existing malformed operand, safe borrow and migration-domain errors
remain explicit. No unsafe or production dependency is added.

Production: `arm-context-core/src/execution_arithmetic.rs` and shared dispatch
in `execution.rs`; [public tests](../arm-context-core/tests/aarch64_arithmetic.rs).
The retained migration-gap test now uses still-unported CSEL instead of MUL;
its previous source and unchanged assertion are preserved in the before-image.

## Fresh evidence

All 15,091 new cases match; gate passes 12/12.
All four shadow modes have zero mismatches. All 62 retained
adapters freshly match 160,986 native/Rust cases; affected
F1/F2/F3/F4a/NOP gates pass. The measured map has 63
adapters/176,077 cases with unchanged recording source pins.
Thirteen public capability tests and one transport test join
1,036 passing workspace tests.
Fmt, locked offline all-target check, warnings-denied Clippy and debug/release
builds pass. Isolated fixtures average 853.967 us native
versus 225.614 us Rust, 3.79x including setup,
observations, JSON, traversal and bridge. This measures the characterization
fixture, not application speed.

[Validation](../aarch64-arithmetic-integration/validation.json) |
[Gate](../aarch64-arithmetic-integration/gate.json) |
[Retained corpora](../aarch64-arithmetic-integration/retained.json) |
[Affected gates](../aarch64-arithmetic-integration/affected-gates.json) |
[Coverage](../aarch64-arithmetic-integration/coverage.json) |
[Measured map](../aarch64-arithmetic-integration/PORT_MAP.md) |
[Preservation](../aarch64-arithmetic-integration/preservation.json).

## Oracle and finite coverage

The 124 input-only programs include 120 valid scalar programs and four retained
invalid carry encodings. There are 14,880 structured requests and 211 generated
invalid requests. Every final native observation repeated exactly before
production edits. The first preflight is archived byte-for-byte before adding
four correctly encoded carry chains. No expected output was hand-edited.
Ground truth is solver-free pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
Prepared block routes use the source-derived IrBuilder loop over real native
handlers because Python exposes no corresponding overload. Native and Rust
share bytecode inputs and observation serialization, not computed results.
ADR-029 preserves all equivalent-key effect members without pointer order.

Recordings cover complete ASTs/effects, flags, concrete/symbolic/taint/path
state, callbacks, nested execution, replacement roots and partial failures.
Public tests add independent widened-integer arithmetic, carry-only symbolic
inputs, failure at a flag publication and malformed/borrow boundaries.
Arbitrary callback metadata/graph edits, graph/destructor lifetimes and all
possible inputs are not established. The catching transport's error scan is
complemented by direct public error tests and recorded partial states.

Historical sources, observations, bindings and receipts retain entry bytes or
exact before-images. The preservation receipt explicitly records one changed
generated rlib in the old F4a Cargo cache; no source or observation is exempted.
No tolerance, known difference, gate waiver or source activation is introduced.
Research: [multiply contracts](../research/aarch64-arithmetic-multiply-contracts.md)
and [carry/division](../research/aarch64-arithmetic-carry-divide-contracts.md).

## Reproduce

```powershell
$f4bPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4bPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4bPythonRoot/python.exe"
& "$f4bPythonRoot/python.exe" rust/aarch64-arithmetic-unit/verify.py
```

Use `--phase` for individual phases. Keep compilation and DLL-loaded checks
in separate processes. Root locked offline checks cover the gate's warning
about no unit-local lockfile. Preserve historical verifier receipts.

## Remaining scope

F1-F3, F4a and F4b are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
selects, other memory handlers and SIMD. Solver/LLVM, active lifecycle/suspended
aliases and new targets remain open. Whole-library migration is incomplete.
Continue with one coherent workload capability under ADR-112 and rust-anything.
