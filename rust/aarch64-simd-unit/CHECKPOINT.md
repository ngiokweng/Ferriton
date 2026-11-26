# F4i: AArch64 native SIMD programs complete

Complete under ADR-124 and `codex-f4i-2026-11-25`.

Existing binding-free owner/scoped instruction and BasicBlock processing and
prepared-semantics APIs now execute the eight remaining dedicated native SIMD
handlers: FMOV, LD3/LD3R/LD4/LD4R, MOVI, UMOV and XTN. Shared MOV, ADD/SUB,
MUL/SMULL/UMULL/NEG, logical and bit-transform handlers accept the recorded
vector forms and scalar D forms. Public workloads deinterleave data, transform
and store a symbolic vector, replicate/narrow packed data and extract scalars.

Native packed arithmetic, fixed-32-bit multiply extension, source lane width
errors, AND/EOR/ORR short-arrangement truncation, dropped MSL decoration,
unlinked UMOV reads, nested XTN concat shape, repeated replicate reads,
expression-only structure-load taint and live post-index base reads are preserved.
No production crate, dependency, unsafe code or public entry point is added.

All 11,491 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 69 retained native
corpora freshly match 267,309 cases; the final rebuilt Rust replay matches
all 278,800 cases across 70 adapters, bound to final source and DLL hashes.
All 12 affected execution/NOP gates pass. The measured map has
70 adapters and 278,800 cases with unchanged source pins.
Sixteen public SIMD tests and one transport test join 1,147 passing
workspace tests. Fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Independent native models pass
3,306 byte/integer/IEEE checks.
Characterization fixtures average 1111.248 us native versus
515.814 us Rust, 2.15x including setup, observations,
JSON, traversal and bridge. This measures the fixtures, not application speed.

[Validation](../aarch64-simd-integration/validation.json) |
[Gate](../aarch64-simd-integration/gate.json) |
[Coverage](../aarch64-simd-integration/coverage.json) |
[Native models](../aarch64-simd-integration/native-contracts.json) |
[Native dispatch inventory](../aarch64-simd-integration/dispatch-inventory.json) |
[Retained native/Rust replays](../aarch64-simd-integration/retained.json) |
[Final Rust replay](../aarch64-simd-integration/final-rust-replay.json) |
[Affected gates](../aarch64-simd-integration/affected-gates.json) |
[Preservation](../aarch64-simd-integration/preservation.json) |
[Measured map](../aarch64-simd-integration/PORT_MAP.md) |
[Source contracts](../research/aarch64-simd-contracts.md) |
[Public Rust tests](../arm-context-core/tests/aarch64_simd.rs).

The corpus covers 201 immutable input programs, 11,280 structured requests and
211 generated invalid requests; six public routes, eight mode combinations and
fifteen hook configurations. Three complete caller programs finish across all
six routes. 180 programs have successful native executions; 21 intentionally
reach native errors. Static dispatch coverage is separate from this finite
behavioral evidence and does not claim a hardware NEON implementation.

The original 9,883 cases remain an exact byte prefix. A first native-only
supplement adds 768 actual parent-Q-register publication failure/live-base cases;
a second adds 840 widening/scalar-D/multiply-lane cases before widening routes
are wired. Every earlier program and expected observation retains its bytes or
an exact frozen copy. Sources, recordings, bindings and receipts retain entry
bytes or before-images; reproducible Cargo caches are excluded. No tolerance,
known difference, source activation or historical gate waiver is introduced.

Reproduce with the retained isolated Python/runtime:

```powershell
$simdPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$simdPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$simdPythonRoot/python.exe"
& $env:PYO3_PYTHON rust/aarch64-simd-fixtures/native_contracts.py
& $env:PYO3_PYTHON rust/aarch64-simd-fixtures/coverage.py
& $env:PYO3_PYTHON rust/aarch64-simd-fixtures/dispatch_inventory.py
& $env:PYO3_PYTHON rust/aarch64-simd-unit/verify.py
```

The verifier supports isolated `--phase` execution; frozen programs replay
without Keystone. Preserve historical evidence and stop before the next unit.

F1-F3 and F4a-F4i are delivered. Static source inventory finds Rust routes for
all 175 instruction IDs in the pinned native AArch64 dispatch. This is handler
routing coverage, not all-encoding or arbitrary prepared-operand conformance.
The recorded forms and explicit native errors remain the supported boundary.
Native-unsupported SIMD families (including LD1/LD2, DUP, XTN2 and floating
arithmetic), PAC/AUT aliases, PSTATE and LDAXP/STLXP remain source/decoder limits.
Remaining ARM32/Thumb families can be inventoried for the next capability;
solver/LLVM, lifecycle aliases and new release targets retain existing decisions.
Whole-library migration is incomplete. No capability is currently claimed.
