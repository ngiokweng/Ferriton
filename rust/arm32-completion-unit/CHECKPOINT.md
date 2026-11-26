# F4k: ARM32 stack, table dispatch and DSP programs complete

Complete under ADR-126 and `codex-f4k-2026-11-25`.

The existing binding-free owner/scoped Instruction and BasicBlock processing
and prepared-semantics APIs execute the fifteen remaining native ARM32 handlers:
ADR, LDM/STM/STMIB/PUSH/POP, TBB/TBH, PKHBT/PKHTB,
SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. ARM/Thumb caller programs save/restore
symbolic registers, compute signed packed products, copy register sets, return
through a loaded PC and execute byte/halfword table-selected target blocks.

Preserve native false-PUSH address stores, live stack/base observations,
multi-load PC/interworking behavior, packed AST widths, accumulator-taint
omissions and UMAAL's two separate destination addends. Reuse the shared paired
multiply path and existing engines. Add one verification adapter; no production
crate/dependency, unsafe code or public entry point is added.

All 5,883 recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 71 retained native/Rust
corpora freshly match 287,851 cases; final rebuilt Rust replay matches
293,734 cases across 72 adapters, bound to final source
and DLL hashes. All 14 retained execution/NOP gates pass.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
1,173 tests and debug/release builds pass.
Twelve new public Rust tests and one transport test are included. Public integer
models check 512 signed products, 64 UMAAL word results and 64 packed results;
native-only integer/byte models pass 2,412 checks.
The bridge-inclusive fixture benchmark measures 614.396 us native
versus 479.725 us Rust (1.28x), including setup,
JSON, AST observations and transport. This does not establish application speed.

[Validation](../arm32-completion-integration/validation.json) |
[Gate](../arm32-completion-integration/gate.json) |
[Coverage](../arm32-completion-integration/coverage.json) |
[Native models](../arm32-completion-integration/native-contracts.json) |
[ARM32 dispatch](../arm32-completion-integration/arm32-dispatch-inventory.json) |
[Retained replay](../arm32-completion-integration/retained.json) |
[Final Rust replay](../arm32-completion-integration/final-rust-replay.json) |
[Preservation](../arm32-completion-integration/preservation.json) |
[Measured map](../arm32-completion-integration/PORT_MAP.md) |
[Stack contracts](../research/arm32-completion-stack-contracts.md) |
[DSP contracts and native crash boundary](../research/arm32-completion-dsp-contracts.md) |
[Public Rust tests](../arm-context-core/tests/arm32_completion.rs).

The corpus covers 96 input programs, 5,672 structured requests and 211 generated
invalid requests, six public routes, eight mode combinations and thirteen hook
configurations. Ten complete callers finish on all six routes. The initial
5,019 cases and 84 programs remain unchanged; a native-only supplement appends
864 cases and twelve complete-return/table/IT/overlap/unaligned-PC programs.

Native-only probes identify access violations for optimized overlapping SMLA
forms when an AST collapses to a reference without children. Those combinations
are outside this finite corpus; overlapping forms in other modes and optimized
nonoverlapping forms remain covered. Rust reports malformed operands safely;
no native-crash equivalence or all-encoding/hardware conformance is claimed.
The initial failed DLL-runtime recording is retained separately as a failed
setup artifact. Initial native ground truth was repeated and sealed before
production wiring, with the supplemental corpus recorded separately.

All historical sources, recordings, bindings and receipts retain entry bytes
or exact shared-file before-images; reproducible Cargo caches are excluded.
No tolerance, known difference, source activation or historical gate waiver.

Reproduce using the retained CPython 3.14.6 runtime:

```powershell
$completionPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $completionPython rust/arm32-completion-fixtures/native_contracts.py
& $completionPython rust/arm32-completion-fixtures/coverage.py
& $completionPython rust/arm32-completion-fixtures/dispatch_inventory.py
& $completionPython rust/arm32-completion-unit/verify.py
```

The verifier supports `--phase`; replay requires no assembler.

AArch64 has Rust routes for all 175 native-dispatched instruction IDs and
ARM32/Thumb for all 92, subject to the finite recorded-form boundaries and
explicit native source/decoder limits. This completes native ARM instruction
handler routing, not the whole library. Solver/LLVM integration, lifecycle
aliases and release-target decisions retain their existing boundaries.
No capability is currently claimed; continue with one coherent capability
under ADR-112 after the next user continuation.
