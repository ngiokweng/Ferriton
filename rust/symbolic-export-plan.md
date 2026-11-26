# Symbolic program export capability

Complete under ADR-127 and `codex-symbolic-export-2026-11-25`, following
ADR-112 and the user's continuation. [Checkpoint](symbolic-export-unit/CHECKPOINT.md).

Deliver Python and SMT-LIB export of a retained symbolic result from ARM32,
Thumb and AArch64 programs. Move sorted SSA slicing, transitive variables,
array declarations, helper definitions, comments/disassembly, conjunct assertion
output and public Context callers together, using the existing binding-free
AST and execution cores. One verification adapter covers the capability.

Acceptance: execute a symbolic arithmetic caller on each ARM route, export its
result and complete dependencies with exact native bytes; execute valid emitted
Python with concrete inputs and independently compare the result. Characterize
all three starting representations, repeated exports, both comment/assertion
flags, dead expressions, forward references, arrays, Unicode/NUL text, numeric
width boundaries and native assertion errors before production changes.

Affected code: AST expression/render/search/slice APIs and ArmContext callers.
Run focused export/AST tests during implementation. At the integration milestone,
run the locked offline workspace checks, Clippy, tests and debug/release builds,
all retained native/Rust corpus replays, exact new diff, benchmark, four shadow
modes and gate. Preserve earlier recordings, generated bindings and receipts;
keep before-images for approved shared-file edits.

No new registry dependency or source activation. Solver/LLVM remain separate
decisions. DOT contains native pointer addresses and persistent lifter state;
its cross-runtime equivalence rule remains unresolved and outside this claim.
No normalization, known difference or numeric tolerance is introduced.

Primary-source risks: [contracts](research/symbolic-trace-export-contracts.md).
Native exporters restore representation only on success; assertion mode removes
the greatest SSA ID, not necessarily the requested root. Preserve both rules.
