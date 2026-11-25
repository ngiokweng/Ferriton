# F4b: AArch64 arithmetic programs

Claim: `codex-f4b-2026-11-25`, complete under ADR-117 following the user's continuation
after F4a. ADR-112 authorizes capability-sized delivery and impact-based tests.

Deliver scalar W/X ADC/ADCS, SBC/SBCS, NGC/NGCS, SDIV/UDIV, MUL/MNEG,
MADD/MSUB; signed/unsigned long multiply, add/subtract and negate aliases;
and signed/unsigned high-half products. Native decoded aliases and zero
registers are included. SIMD, conditional selects and other bitfields or
memory families remain separate.

Acceptance: public binding-free programs load symbolic/tainted values,
multiply/accumulate/divide and store results; propagate carries/borrows
between words; and branch on arithmetic flags. Preserve full native ASTs,
effects, register/memory/taint/path state, callback ordering, replacement
roots, nested execution and partial failures. Division by zero returns
native zero through its original ITE, and signed overflow wraps.

Use existing owner/scoped Instruction/BasicBlock processing/prepared APIs,
live input/expression factories and arithmetic flag helpers. Add one
capability characterization adapter; no production dependency or unsafe.
Preserve existing safe borrow, malformed operand and migration-domain errors.
Research primary pinned handlers and seal repeated native recordings before
changing production. Do not edit expected observations to fix a mismatch.

Development impact: new arithmetic programs, F1 integer data flow, F2
control flow, F4a bit manipulation, common NOP and operand reads. Shared
numeric/AST/taint/callback changes would require both architectures at once.
Integration: new build/diff/bench/shadow/gate, affected F1/F2/F3/F4a/NOP
gates, all retained native/Rust corpora, workspace fmt/check/Clippy/tests,
debug/release builds, measured map and entry-preservation receipt. Stop
after this capability; whole-library migration remains incomplete.
