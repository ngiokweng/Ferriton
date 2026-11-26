# F4j: ARM32/Thumb packet memory and exclusive updates complete

Complete under ADR-125 and `codex-f4j-2026-11-25`.

The existing binding-free owner/scoped Instruction and BasicBlock processing
and prepared-semantics APIs execute ten additional native handlers:
LDRB/LDRH/LDRSB/LDRSH, STRB/STRH, LDRD/STRD and LDREX/STREX. ARM and Thumb
programs decode signed packet fields, copy two symbolic words, and perform
successful/failed/repeated exclusive word updates with native-equivalent taint,
condition/IT state, live-base writeback, callbacks and partial failures.

The port preserves signed-load pre-index comments, fixed-address pair reads,
LDRD's old-first-register second state update, unconditional tag updates,
failed STREX memory publication/taint and separately observed status/tag order.
No production crate, dependency, unsafe code or new public entry point is added.

All 9,051 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 70 retained native/Rust
corpora freshly match 278,800 cases; the final rebuilt Rust replay
matches 287,851 cases across 71 adapters, bound to final source
and DLL hashes. All 13 retained execution/NOP gates pass.
Workspace fmt, locked offline all-target check, warnings-denied Clippy, all
1,160 tests and debug/release builds pass.
Twelve new public Rust tests and one transport test are included; the width
test independently checks 2,048 signed/unsigned results. Native-only byte and
integer models pass 1,392 checks.
The bridge-inclusive fixture benchmark measures 496.688 us native
versus 394.521 us Rust (1.26x). These numbers include setup,
JSON, AST observation and transport; they do not establish application speed.

[Validation](../arm32-memory-integration/validation.json) |
[Gate](../arm32-memory-integration/gate.json) |
[Coverage](../arm32-memory-integration/coverage.json) |
[Independent native models](../arm32-memory-integration/native-contracts.json) |
[ARM32 dispatch inventory](../arm32-memory-integration/arm32-dispatch-inventory.json) |
[Retained replays](../arm32-memory-integration/retained.json) |
[Final Rust replay](../arm32-memory-integration/final-rust-replay.json) |
[Affected gates](../arm32-memory-integration/affected-gates.json) |
[Preservation](../arm32-memory-integration/preservation.json) |
[Measured map](../arm32-memory-integration/PORT_MAP.md) |
[Source contracts](../research/arm32-memory-contracts.md) |
[Public Rust tests](../arm-context-core/tests/arm32_memory.rs).

The corpus contains 146 immutable input program entries, 8,840 structured requests and
211 generated invalid inputs. Six caller programs finish across all six public
routes; eight mode combinations and thirteen hook configurations are observed.
Every original recording, binding and historical receipt retains its entry
bytes or a shared-file before-image. No tolerance, known difference, source
activation or gate waiver is introduced. The initial 8,331 cases remain an exact
prefix; native-only STRH register post-index supplements add 720 cases. A recovered
setup attempt left three duplicate input aliases; their valid recordings and
the original aliases are all retained with procedural receipts, without rewriting
any expected output. Hardware atomicity, other exclusive
sizes and arbitrary prepared-operand mutations are outside this finite contract.

Reproduce with the retained CPython 3.14.6 runtime:

```powershell
$memoryPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $memoryPython rust/arm32-memory-fixtures/native_contracts.py
& $memoryPython rust/arm32-memory-fixtures/coverage.py
& $memoryPython rust/arm32-memory-fixtures/dispatch_inventory.py
& $memoryPython rust/arm32-memory-unit/verify.py
```

The verifier supports `--phase`; frozen replay requires no assembler.

AArch64 retains routes for all 175 native-dispatched IDs (ADR-124's finite
form limits still apply). ARM32 now routes 77 of 92 native-dispatched IDs.
F4j is complete; the 15 open ARM32 IDs are ADR, LDM/STM/STMIB/PUSH/POP,
TBB/TBH, PKHBT/PKHTB, SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. Inventory a
coherent stack/multi-register or packed-integer capability next. Whole-library
migration remains incomplete; no capability is currently claimed. Solver/LLVM,
lifecycle aliases and release-target decisions retain their existing boundaries.
