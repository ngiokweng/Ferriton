# F3: ARM32/Thumb program execution

Claim: `codex-f3-2026-11-25`, complete under ADR-115 after the user's continuation
from F2. Follow ADR-112's capability boundary and validation cadence.

Extend existing owner/scoped instruction and BasicBlock processing and
prepared semantics with MOV/MOVW/MOVT, ADD/ADDW, SUB/SUBW, CMP/CMN,
word LDR/STR, B/BL/BLX/BX, CBZ/CBNZ, IT and decoded LSL/LSR forms.
Reuse NOP, the existing
Thumb/IT decoder, shared live factories, AST, symbolic, taint, path and
callback services. A capability-level Python bridge verifies the plain
Rust implementation; production dependencies stay unchanged.

Acceptance: execute load/compute/store, compare diamonds, countdown loops
and ARM-to-Thumb and Thumb-to-ARM call/return workloads through the public
Rust API. Observe concrete/symbolic registers, memory, taint, effects,
ordered callbacks, paths, condition-taken and final Thumb state. Exercise
both condition outcomes, old-value conditional ITEs, IT flag suppression,
PC operands, writeback, partial callback errors and scoped execution.
Program traversal remains consumer logic around the public entry points.

Read [data-flow contracts](research/arm32-dataflow-contracts.md) and
[control-flow contracts](research/arm32-controlflow-contracts.md) first.
Preserve native quirks including CBNZ's inverted taken flag, raw-PC BL
links, eager false-condition reads/writes and taint, and mode exchange
after expression publication. Existing safe Rust borrow, malformed
prepared operand and unsupported-domain boundaries remain explicit.

Record and repeat the pinned native inputs before production edits, then
seal the adapter, cases and generated bindings. Never change expected
results to accommodate a mismatch. Preserve historical files through exact
entry before-images; keep the pre-existing dirty work intact.

Affected development checks: common execution/NOP, both AArch64 capability
workloads, ARM32 decoder/IT/Thumb, Context input/expression/memory factories,
taint, paths and callbacks. ARM32 additions must leave AArch64 dispatch
unchanged. Cross-architecture shared helpers require retained coverage.

Integration milestone: exact full capability diff; public Rust program and
failure tests; rust-anything build/diff/bench/shadow/gate; affected retained
gates, all retained native/Rust corpora; workspace fmt, locked offline
check/Clippy/tests and debug/release builds; refreshed measured map and
preservation receipt. Deliver only after every required check passes.

Remaining handlers, byte/halfword and multi-register/exclusive memory,
other shift handlers, SIMD, suspended aliases/active lifecycle, solver/LLVM
and additional release targets remain open. Finite corpora establish
regression evidence rather than full ISA or lifetime equivalence.
