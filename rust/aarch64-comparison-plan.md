# F4d: AArch64 conditional comparison programs

Claim: `codex-f4d-2026-11-25`, complete under ADR-119 following the user's rust-anything continuation
after F4c. Apply accepted ADR-112 capability delivery and test cadence.

Deliver scalar W/X CCMP and CCMN, register and five-bit immediate forms,
all native conditions and four-bit fallback NZCV, through existing
owner/scoped Instruction/BasicBlock processing and prepared semantics.
Include zero sources, overlap, sequential comparisons, select and branch
consumers, symbolic and tainted inputs, callbacks and partial failures.

Acceptance: public programs compare a pair of inputs conditionally, combine
comparisons without branches, select a result or follow a conditional path,
and store it. Preserve the native volatile operation, condition snapshot,
flag ASTs and C/N/V/Z publication, effects, taint and PC order.

Reuse condition predicates, expression factories, existing integer execution,
common IR, paths and taint. Add one characterization adapter and no production
dependency or unsafe code. Preserve existing borrow/malformed/migration errors.
Record and repeat pinned native observations before changing dispatch.

Development impact: new conditional-comparison module and AArch64 dispatch;
condition and arithmetic helpers are consumers, not rewrite targets. Run new
public tests and differential corpus, retaining F1/F2/F3/F4a/F4b/F4c/NOP at
integration. Run all retained native/Rust corpora, affected gates, four shadow
modes, workspace fmt/check/Clippy/tests and debug/release builds. Measure
bridge-inclusive benchmark, refresh the measured map and preservation receipt.

General bitfields, ARM32 remaining arithmetic/logical shifts, other memory,
SIMD, solver/LLVM, active lifecycle and new release targets remain open.
Stop after this one capability; whole-library migration remains incomplete.
