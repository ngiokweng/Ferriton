# F4c: AArch64 conditional selection programs

Complete under ADR-118, 2026-11-25; claim `codex-f4c-2026-11-25` is done.

## Public capability

The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X CSEL, CSINC, CSINV, CSNEG and decoded
CINC, CINV, CNEG, CSET, CSETM aliases. Public programs compare symbolic/tainted
values, select signed maxima and unsigned minima without branches, construct
condition masks and store results. No new public API is required.

All native conditions reuse the exact predicates and flag-read order. Sources
are read before flags, with two separate reads for CNEG. CINC/CSET/CSETM use
flag-only taint; CINV/CNEG retain existing destination taint; the four base
handlers combine both sources and ignore flag taint. These queries occur
after publication callbacks. Selection preserves conditionTaken and NZCV and
adds no path constraint. AL/default selects the first expression without flag
reads or an ITE. Partial failures retain completed stages. Existing malformed
operand, safe borrow and migration-domain errors remain explicit. No unsafe
or production dependency is added.

Production: `arm-context-core/src/execution_select.rs` and shared dispatch
in `execution.rs`; [public tests](../arm-context-core/tests/aarch64_select.rs).
The retained migration-gap test now uses unported UBFX instead of CSEL;
its previous source and unchanged assertion remain in the before-image.

## Fresh evidence

All 22,099 new cases match; gate passes 12/12.
All four shadow modes have zero mismatches. All 63 retained
adapters freshly match 176,077 native/Rust cases; affected
F1/F2/F3/F4a/F4b/NOP gates pass. The measured map has 64
adapters/198,176 cases with unchanged recording source pins.
Twelve public capability tests and one transport test join
1,049 passing workspace tests.
Fmt, locked offline all-target check, warnings-denied Clippy and debug/release
builds pass. Isolated fixtures average 783.521 us native
versus 155.503 us Rust, 5.04x including setup,
observations, JSON, traversal and bridge. This measures the characterization
fixture, not application speed.

[Validation](../aarch64-select-integration/validation.json) |
[Gate](../aarch64-select-integration/gate.json) |
[Retained corpora](../aarch64-select-integration/retained.json) |
[Affected gates](../aarch64-select-integration/affected-gates.json) |
[Coverage](../aarch64-select-integration/coverage.json) |
[Native edge contracts](../aarch64-select-integration/native-contracts.json) |
[Measured map](../aarch64-select-integration/PORT_MAP.md) |
[Preservation](../aarch64-select-integration/preservation.json).

## Oracle and finite coverage

All 228 input-only programs succeed in native observations. There are 21,888
structured requests and 211 generated invalid requests. All native observations
repeated exactly and were sealed before production dispatch edits. Ground truth
is solver-free pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
The four base handlers cover all 16 encoded conditions, all 16 flag combinations,
both widths, overlaps and zero-register forms. Aliases cover representative
inverse conditions and destination/source overlap. Six complete workloads
compose existing compare, memory and logical handlers around selection.

Prepared block routes use the source-derived IrBuilder loop over real native
handlers because Python exposes no corresponding overload. Native and Rust
share input bytecode and observation serialization, not computed results.
ADR-029 retains all equivalent-key effect members without pointer ordering.

The corpus compares complete AST/effects, NZCV, concrete/symbolic/taint/path
state, modes, callbacks, replacement roots, reentry and partial failures.
Supplemental native checks independently confirm 144 source/flag/destination
taint combinations and CNEG's duplicate read with mutation between reads.
Public Rust tests independently check truth tables, wrapping values, those
taint policies, duplicate reads, flag-only symbolization, usable workloads,
publication failures and prepared/borrow boundaries. Arbitrary graph edits,
manually decorated prepared shift/extension metadata, destructor lifetimes
and every possible input are not established.

Historical sources, observations, bindings and receipts retain entry bytes
or exact before-images. The preservation receipt separately records the
entry/current hashes of one regenerated historical Cargo cache rlib; no
source, observation or receipt is exempted. No expected output, tolerance, known difference,
gate waiver or source activation changes.
Research: [pinned contracts](../research/aarch64-select-contracts.md).

## Reproduce

```powershell
$f4cPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4cPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4cPythonRoot/python.exe"
& "$f4cPythonRoot/python.exe" rust/aarch64-select-fixtures/native_contracts.py
& "$f4cPythonRoot/python.exe" rust/aarch64-select-fixtures/coverage.py
& "$f4cPythonRoot/python.exe" rust/aarch64-select-unit/verify.py
```

Use `--phase` for individual phases. Keep compilation and DLL-loaded checks
in separate processes. Locked offline workspace checks cover the gate warning
about no unit-local lockfile. Preserve historical verifier receipts.

## Remaining scope

F1-F3 and F4a-F4c are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
comparisons, other memory handlers and SIMD. Solver/LLVM, active lifecycle/
suspended aliases and new targets remain open. Whole-library migration is
incomplete. Continue with one coherent workload capability under ADR-112
and rust-anything.
