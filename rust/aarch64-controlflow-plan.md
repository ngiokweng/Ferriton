# F2: AArch64 conditional execution paths

Claim: `codex-f2-2026-11-25`, complete under ADR-114 after the user's continuation
from the proposed F2 capability in ADR-113. Follow ADR-112's capability
delivery boundary; related handlers, entry points and tests form one unit.

Implement B with all decoded conditions, BL/BLR/BR/RET, CBZ/CBNZ,
TBZ/TBNZ and the TST operation needed by test-based programs. Reuse F1's
processing/prepared, Instruction/BasicBlock and scoped entry points, shared
IR, symbolic AST/expression registry, taint, callbacks and PathManager.
Retain native LR/PC allocation/write/taint/path ordering, instruction
condition-taken behavior, native branch-before-block-tail errors and
completed partial state. Do not introduce a second execution engine or
change the explicit errors for unported instructions/malformed operands.

Acceptance: public binding-free Rust consumers follow concrete PC through
bounded multi-block compare/test diamonds, a call/return program and a
countdown loop. Compare both branch outcomes, symbolic/tainted conditions,
path alternatives/predicates/thread IDs, LR/PC, memory, effects and ordered
callbacks against the pinned original. Test single and block processing,
prepared semantics and callback-scoped execution, including decode errors,
mid-call failures and nested branch execution. Program traversal is test
driver logic around public APIs, not an added emulator API.

Before production changes, freeze input-only bytecodes and native results
in one capability adapter. Python's prepared-block route retains the
documented source-derived IrBuilder loop around real native handlers;
other entry routes invoke their actual native APIs. Historical source,
recordings, generated bindings and verification receipts retain bytes.

Affected development checks: execution/NOP and F1 workloads; path-manager,
expression factory, operand AST, taint and callback tests/corpora. Shared
flag and expression ordering affects retained consumers, including ARM32
NOP. No production dependencies are planned.

Milestone: native repeat characterization, complete F2 recorded diff,
public integration tests, rust-anything build/diff/bench/shadow/gate, all
retained native/Rust corpora, workspace fmt/check/Clippy/tests and debug/
release builds, refreshed measured map and preservation receipt. Only
then mark the capability done. Finite cases do not establish full ISA or
graph/destructor equivalence. Pointer authentication, remaining handlers,
general ARM32/Thumb execution, solver/LLVM and new targets remain open.

[Completed capability and fresh evidence](aarch64-controlflow-unit/CHECKPOINT.md).

Primary-source research: [control-flow contracts](research/aarch64-controlflow-contracts.md).
