# ARM basic-block simplification capability

Complete under ADR-128 and `codex-block-simplification-2026-11-25`, following
ADR-112 and the user's continuation. [Checkpoint](block-simplification-unit/CHECKPOINT.md).
The capability delivers solver-free native dead-store elimination
as one usable capability: concrete CPU snapshots, execution of the copied
block, transitive expression liveness, effective-address dependencies,
sorted/rebased output, optional raw NOP padding, original Context concrete
callback routing and owner/scoped public APIs. Reuse existing production cores.

Acceptance: simplify overwritten register and memory writes and an effective-
address computation on AArch64/ARM32, preserving complete native output and
caller/input state; include Thumb-owner native decode behavior, default modes,
callbacks and their failures, faults, address zero/nonzero and repeated calls.
Run the simplified representative blocks and independently compare live state.
One verification adapter observes the complete capability.

Affected code: CPU snapshot methods, Context concrete callback dispatch and
new block simplification module; an AST reference accessor if needed. During
development run focused block tests/diffs plus affected callback/AST/execution
tests. At the integration milestone run all retained native/Rust corpora,
workspace fmt/check/Clippy/tests/debug and release builds, affected unit gates,
new build/diff/bench/shadow/gate and a final source/artifact-bound replay.
Preserve historical recordings, generated bindings and validation receipts.

Exact native behavior remains the contract, without tolerance, normalization,
known differences, native source changes or source activation. Existing
suspended-alias/active lifecycle and solver/LLVM policies still apply.
Primary-source risks: [contracts](research/block-simplification-contracts.md).
