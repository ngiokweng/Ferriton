# F4g: AArch64 memory programs

Complete under ADR-122, 2026-11-25; claim `codex-f4g-2026-11-25` is done.

## Public capability

Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute 62 additional AArch64 memory handlers.
Together with the existing LDR/STR, all 64 native non-structure memory handlers
are covered: byte/halfword/signed loads, unscaled/unprivileged/acquire/release,
register pairs and exclusive load/store sequences. Single and pair transfers
include the decoded B/H/S/D/Q forms of LDR/STR, LDUR/STUR and LDNP/LDP/STNP/STP.
Public programs parse signed packets, transform/copy pairs with writeback,
copy symbolic Q-register pairs and run exclusive increment/retry sequences.

Native literal LDRSW keeps its eight-byte access and discarded-byte taint;
pair loads publish both destinations before applying whole-access taint.
Exclusive stores snapshot the existing byte monitor before source callbacks,
read sources on failure, publish status before optional memory, and clear only
the requested range before PC. Partial failures retain completed effects and
monitor state. Shared writeback preserves live base/LEA/callback staging.
CallbackContext now forwards set_memory_taint to the actual owner. CPU monitor
storage is reused; no new production dependency or unsafe code is added.
ARM32 production execution is unchanged.

Production: `arm-context-core/src/execution_memory.rs`,
`execution_memory_load.rs`, `execution_memory_store.rs`, AArch64 dispatch,
CPU monitor forwarding and scoped memory-taint forwarding.
[Public memory workloads](../arm-context-core/tests/aarch64_memory.rs) |
[Exclusive/partial-failure contracts](../arm-context-core/tests/aarch64_memory_exclusive.rs).

## Fresh evidence

All 10,561 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 67 retained
adapters freshly match 251,353 native/Rust cases; all 10 affected
execution/NOP gates pass. The measured map has 68 adapters and
261,914 cases with unchanged recording source pins.
Sixteen public memory/monitor tests and one transport test join
1,115 passing workspace tests. Workspace fmt,
locked offline all-target check, warnings-denied Clippy and debug/release builds pass.
Independent native models pass 2,904 checks;
the public width test additionally checks 114 independent Rust results.
Characterization fixture timing is 1036.992 us native versus
375.055 us Rust, 2.76x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed.

[Validation](../aarch64-memory-integration/validation.json) |
[Gate](../aarch64-memory-integration/gate.json) |
[Retained corpora](../aarch64-memory-integration/retained.json) |
[Affected gates](../aarch64-memory-integration/affected-gates.json) |
[Coverage](../aarch64-memory-integration/coverage.json) |
[Independent native models](../aarch64-memory-integration/native-contracts.json) |
[Measured map](../aarch64-memory-integration/PORT_MAP.md) |
[Preservation](../aarch64-memory-integration/preservation.json).

## Oracle and finite evidence

All 207 input-only programs succeed against pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`; all observations repeat exactly and
were sealed before dispatch wiring. There are 10,350 structured
requests and 211 generated invalid requests. Six public routes,
eight mode combinations and twelve callback configurations cover boundary
values, symbolic memory/registers, taint, replacement roots, reentry, base
mutation and partial failures. The corpus observes memory bytes, memory taint,
symbolic memory expressions, register/path state, instruction AST/effects and
callback order. Independent Python byte/mask/sign/monitor models cover every
program; public tests cover high Q-register bits and literal discarded-byte taint.

Prepared block routes compose native per-instruction APIs because the Python
wrapper has no matching prepared-block overload. ADR-029 retains all equivalent
effect members without allocator pointer order. LD3/LD4/replicate structure
loads and non-memory vector handlers remain for the SIMD capability. These
fixtures do not claim all SP/zero/overlapping-register encodings, arbitrary
prepared operand/graph mutations, all aligned/array memory mode combinations,
or unsupported LDAXP/STLXP. Existing shared memory-mode suites are retained
regressions. No concurrency/real hardware memory-order model is invented.

Historical sources, recordings, bindings and receipts retain entry bytes or
exact before-images. Reproducible Cargo caches are excluded. No behavior
difference, tolerance, gate waiver or source activation occurs.
[Load source contracts](../research/aarch64-memory-load-contracts.md) |
[Store/monitor source contracts](../research/aarch64-memory-store-contracts.md).

## Reproduce

```powershell
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$memoryPythonRoot/python.exe"
& "$memoryPythonRoot/python.exe" rust/aarch64-memory-fixtures/native_contracts.py
& "$memoryPythonRoot/python.exe" rust/aarch64-memory-fixtures/coverage.py
& "$memoryPythonRoot/python.exe" rust/aarch64-memory-unit/verify.py
```

Verifier phases accept `--phase`. Use separate processes for DLL-loaded checks
and compilation. The only assembler requirement is fixture regeneration;
sealed bytecodes replay without Keystone. Preserve prior milestone receipts.

## Remaining scope

F1-F3 and F4a-F4g are delivered. The current priority is completion of
AArch64 before further ARM32/Thumb porting, using capability-sized units.
Remaining AArch64 groups include ADR/ADRP, system/barrier/fault behavior,
authentication/control forms and SIMD (including LD3/LD4 structure loads and
vector forms of shared handlers). Source and oracle/decoder support must be
inventoried before claiming each group. LDAXP/STLXP have enum values but no
native dispatch. Solver/LLVM, active lifecycle aliases and new release targets
retain their existing scope decisions. Whole-library migration is incomplete.
