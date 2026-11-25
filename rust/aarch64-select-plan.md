# F4c: AArch64 conditional selection programs

Claim: `codex-f4c-2026-11-25`, complete under ADR-118 following the user's continuation
after F4b. Apply ADR-112 capability delivery and impact-based validation.

Deliver scalar W/X CSEL, CSINC, CSINV, CSNEG and decoded CINC, CINV, CNEG,
CSET and CSETM aliases through existing owner/scoped Instruction/BasicBlock
processing and prepared semantics. Include all native condition codes,
destination/source aliases and zero registers. Conditional comparisons,
bitfields, SIMD and further memory forms remain separate.

Acceptance: public programs compare symbolic/tainted inputs, select signed
and unsigned extrema without branches, build condition masks and store results.
Retain native ASTs, effects, condition metadata, taint quirks, callback order,
replacement roots, nested execution and partial failure state. Conditional
selection must not fabricate branch paths or conditionTaken changes.

Reuse existing condition predicates, operand/expression factories, taint,
common IR and PC services. Add one characterization adapter, with no unsafe
or production dependency. Preserve malformed-operand, borrow and migration
boundaries. Repeated pinned native observations are sealed before dispatch edits.

Development impact: new selection handlers and shared AArch64 dispatch;
F1 data flow, F2 condition predicates, F4a/F4b, F3 and NOP remain consumers.
Do not alter shared AST/taint/CPU behavior to accommodate native quirks.
At integration, run new build/diff/bench/shadow/gate, all retained native/Rust
corpora, affected execution gates, workspace fmt/check/Clippy/tests and
debug/release builds. Refresh the measured map and preservation receipt.
Stop after delivering this capability; whole-library migration remains open.
