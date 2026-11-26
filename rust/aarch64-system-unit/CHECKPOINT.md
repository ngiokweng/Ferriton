# F4h: AArch64 system and authenticated control programs

Complete under ADR-123, 2026-11-25; claim `codex-f4h-2026-11-25` is done.

Existing binding-free owner/scoped instruction and block processing and prepared
semantics now execute all 21 native address/system/authentication handlers:
ADR/ADRP, MRS/MSR, DMB/DSB/ISB, BRK/SVC, PACIA/PACIB/PACIZA/PACIZB and eight
authenticated branch/call forms. Public programs access position-independent
data, transfer symbolic/tainted system registers, cross barriers, stop at a
breakpoint and run authenticated calls through RET to SVC.

The port preserves native resolved-address ASTs with live PC taint, independent
64-bit NZCV, PAC pointer passthrough and ignored branch modifiers. BRK publishes
PC before returning Breakpoint; SVC returns NoFault. The owner fault latch is
reset after pre-IR and can be replaced by callback reentry. Existing BR/BLR
publication, taint and path ordering is reused. No production crate, dependency
or unsafe code is added; ARM32 execution handlers are unchanged.

All 5,395 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 68 retained adapters
freshly match 261,914 native/Rust cases; all 11 affected execution/NOP
gates pass. The measured map has 69 adapters and
267,309 cases with unchanged recording source pins.
Fourteen public system/control tests and one transport test join
1,130 passing workspace tests. Workspace fmt, locked offline
all-target check, warnings-denied Clippy and debug/release builds pass.
Independent native word/integer/byte models pass 1,728 checks.
Characterization fixture timing is 797.523 us native versus
225.217 us Rust, 3.54x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed.

[Validation](../aarch64-system-integration/validation.json) |
[Gate](../aarch64-system-integration/gate.json) |
[Coverage](../aarch64-system-integration/coverage.json) |
[Independent native model](../aarch64-system-integration/native-contracts.json) |
[Retained replays](../aarch64-system-integration/retained.json) |
[Affected gates](../aarch64-system-integration/affected-gates.json) |
[Preservation](../aarch64-system-integration/preservation.json) |
[Measured map](../aarch64-system-integration/PORT_MAP.md) |
[Source contracts](../research/aarch64-system-contracts.md) |
[Public Rust tests](../arm-context-core/tests/aarch64_system.rs).

The corpus covers 108 input-only programs, 5,184 structured requests and 211
generated invalid requests; six public routes, eight mode combinations and
eleven callback configurations. All eight calibrated authenticated callers
execute the target block and RET across all six routes. Thirteen representative
system-register names include independent NZCV, TLS, counter and control state.
This does not claim every system-register encoding, arbitrary prepared operand
mutation, PAC cryptography, hardware privilege or concurrent barrier ordering.

The initial 4,771 cases were sealed before dispatch wiring. A native-only
supplement adds 624 cases with exact architectural ADR encodings after discovering
Keystone's displacement convention. Every initial input program, request and
expected result retains its bytes; the corpus remains an exact prefix. Both
seals and the supplemental receipt are retained and checked. Prepared block
routes compose the native per-instruction APIs. ADR-029 effect membership is
retained. No behavior difference, tolerance, source activation or gate waiver.

Reproduce using the retained Python/runtime environment from F4g:

```powershell
& $env:PYO3_PYTHON rust/aarch64-system-fixtures/native_contracts.py
& $env:PYO3_PYTHON rust/aarch64-system-fixtures/coverage.py
& $env:PYO3_PYTHON rust/aarch64-system-unit/verify.py
```

The verifier supports `--phase` and isolates DLL-loaded runs from builds.
Frozen programs replay without Keystone. Preserve historical recordings and
receipts; reproducible Cargo caches are excluded from entry-byte preservation.

F1-F3 and F4a-F4h are delivered. AArch64 remains the priority before further
ARM32/Thumb work. Remaining native AArch64 scope is SIMD, including LD3/LD4
structure loads, MOVI/FMOV/UMOV/XTN and vector forms of shared handlers.
Inventory decoder/oracle forms before claiming that capability. Native-unsupported
PAC/AUT aliases, PSTATE forms and LDAXP/STLXP remain explicit source/decoder
limits. Solver/LLVM, lifecycle aliases and new release targets retain their
existing decisions. Whole-library migration is incomplete.
