# F1: AArch64 integer data-flow execution

Claim: codex-f1-2026-11-25, complete under ADR-113 after the user's
continuation authorizing F1. [Completed checkpoint](aarch64-dataflow-unit/CHECKPOINT.md)
records the usable capability and fresh milestone results.

Deliver processing and prepared semantics for live Instruction handles,
BasicBlocks and callback-scoped Contexts in the existing plain Context
crate. Preserve existing NOP APIs. Support integer MOV/MOVZ/MOVN/MOVK,
ADD/SUB including flag-setting forms and their CMP/CMN/NEG aliases,
LDR/STR and NOP. Include native operand decoration, W/X/ZR/SP rules,
load/store addressing and writeback, symbolic owners, taint, flags, common
IR, callbacks and partial failure order. Unported instruction types must
return an explicit migration error rather than a fabricated native fault.
Malformed prepared operands outside the decoder's domain return a safe
Rust error; C++ undefined indexing is not an equivalence target.

Acceptance: a binding-free consumer runs LDR; ADD; STR; NOP from memory
inputs to a stored output; flag-setting and constant-building blocks also
run. Concrete and symbolized/tainted inputs produce native-equivalent PC,
flags, memory, expression roots/metadata, effects and ordered callback
traces. Compare sequential and block entry points against their respective
native paths, including mid-block errors and scoped execution. A block is
decoded completely before execution, preserving native failure order.

Characterization uses the pinned native Python bindings, avoiding another
C++ observer/serializer. Prepared block semantics use the source-derived
IrBuilder loop over real native single-instruction handlers because the
Python API exposes no prepared-block overload. New inputs/results were
recorded before production edits. One adapter covers
the capability; existing oracle sources and corpora remain unchanged.

Affected development checks: Context execution/NOP, operand reads,
expression register/memory writes, callbacks, disassembly and BasicBlock
tests; shared expression refactoring also exercises the corresponding AST
and retained differential corpora. Both architectures' existing NOP tests
must remain green. No new production dependency is planned.

Milestone: full F1 differential corpus, meaningful binding-free consumer
tests, rust-anything build/diff/bench/shadow/gate, all retained differential
corpora, workspace fmt/check/Clippy/tests and debug/release builds, current
measured map. Record fresh counts and limits in one checkpoint and handoff.

Source contracts: [handlers](research/aarch64-dataflow-contracts.md) and
[entry points](research/aarch64-dataflow-entry-contracts.md).
