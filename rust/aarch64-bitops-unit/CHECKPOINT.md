# F4a: AArch64 bit manipulation programs

Complete under ADR-116, 2026-11-25; claim `codex-f4a-2026-11-25` is done.

## Public capability

The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X AND/ANDS, BIC/BICS, EOR/EON, ORR/ORN,
MVN, ASR/LSL/LSR/ROR, EXTR, CLS/CLZ, RBIT, REV/REV16/REV32. Complete public
programs load, mix, rotate, mask and store symbolic/tainted data, branch on
logical flags and permute bytes. Both immediate and variable decoded shifts
are supported. REV32 is scalar X only; SIMD/REV64 and general bitfields
remain outside this capability. No new public entry point is required.

Logical flags use the actual returned destination expression and native
C/N/V/Z publication order. EXTR's offset is metadata without an immediate
read effect. ROR preserves the existing symbolic-index rotation mode, and
CLZ/CLS retain the native nested ASTs. Source/destination taint is queried
after publication callbacks; callback failures preserve completed stages.
Existing safe borrow, malformed prepared operand and migration-domain
errors remain explicit. No production dependency or unsafe code is added.

Production: `arm-context-core/src/execution_bitops.rs` and shared dispatch
in `execution.rs`. [Public workloads](../arm-context-core/tests/aarch64_bitops.rs)
also cover independently calculated integer results for both widths,
boundary counts, symbolic count policy, byte order, callback-scoped prepared
execution, replacement roots, callback-shrunk operands and partial failures.
The retained migration-gap test now uses still-unported MUL; its assertion
and exact previous source are preserved.

## Fresh evidence

All 22,411 new cases match; gate passes 12/12 and all four shadow
modes have zero mismatches. All 61 retained adapters freshly match
138,575 native/Rust cases; affected F1/F2/F3/NOP gates pass 12/12.
The measured map has 62 adapters/160,986 cases with unchanged recording
source pins. Thirteen public capability tests and one transport test join
1,022 passing workspace tests. Fmt, locked offline all-target check,
warnings-denied Clippy and debug/release builds pass. Isolated fixtures average
735.881 us native versus 201.196 us Rust,
3.66x including setup, observations, JSON, traversal and bridge.
This measures the characterization fixture, not application speed.

[Validation](../aarch64-bitops-integration/validation.json) |
[Gate](../aarch64-bitops-integration/gate.json) |
[Retained corpora](../aarch64-bitops-integration/retained.json) |
[Affected gates](../aarch64-bitops-integration/affected-gates.json) |
[Handler coverage](../aarch64-bitops-integration/coverage.json) |
[Measured map](../aarch64-bitops-integration/PORT_MAP.md) |
[Preservation](../aarch64-bitops-integration/preservation.json).

## Oracle and coverage limits

The 185 immutable input programs provide 22,200 valid native requests plus
211 generated invalid inputs. Every native recording repeated exactly
before production changes. Ground truth is the pinned solver-free Triton
revision `0ff0315021c416995e169334b25eb84f818caaeb`. Prepared block routes use
the source-derived IrBuilder loop over real native handlers because Python
does not expose that overload. Both sides share input bytecodes and observation
serialization, not computed execution results. ADR-029's accepted equivalent-key
membership rule retains every effect node/value without allocator pointer order.

The corpus checks full ASTs/effects, flags, register/memory state, taint,
paths and callback order, including failures and replacements. Symbolic
rotation policy is recorded with the mode enabled; the recording's count
register is concrete, while a public Rust test additionally checks a symbolized
count. Arbitrary callback metadata edits, full graph/destructor lifetimes,
all possible aliases and exhaustive input equivalence are not established.
The gate's error scan covers the catching transport; direct public error
tests and recorded partial states complement it.

Historical cases, generated bindings, receipts and the dirty entry boundary
retain bytes or exact approved before-images. No tolerance, known difference,
waiver, source activation or expected-result edit occurs. Research:
[logical contracts](../research/aarch64-bitops-logical-contracts.md) and
[transform contracts](../research/aarch64-bitops-transform-contracts.md).

## Reproduce

```powershell
$f4PythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4PythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4PythonRoot/python.exe"
& "$f4PythonRoot/python.exe" rust/aarch64-bitops-unit/verify.py
```

Standalone phases are available through `--phase`. Keep compilation and
DLL-loaded checks in separate processes and preserve historical receipts.
The unit gate's absent unit-local lockfile warning is covered by the root
locked offline workspace checks.

## Remaining scope

F1-F3 and F4a are delivered. F4's other ARM instruction families remain
open, including ARM32 logical/other shifts, arithmetic/multiply/divide,
general bitfields, conditional selects, additional memory handlers and SIMD.
Solver/LLVM, active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and load rust-anything.
