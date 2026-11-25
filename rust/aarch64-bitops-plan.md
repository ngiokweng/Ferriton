# F4a: AArch64 bit manipulation programs

Claim: `codex-f4a-2026-11-25`, complete under ADR-116 following the user's continuation
from F3. Follow ADR-112's capability boundary and impact-based validation.

Deliver logical AND/ANDS, BIC/BICS, EOR/EON, ORR/ORN, MVN; scalar immediate
and variable ASR/LSL/LSR/ROR; EXTR; CLS/CLZ/RBIT/REV/REV16/REV32 through the
existing owner/scoped Instruction/BasicBlock processing and prepared APIs.
Forms are the pinned native scalar W/X handlers, including decoded aliases,
shifted logical operands, zero registers and modulo variable shift counts.
Vector/SIMD and general bitfields remain outside this capability.

Acceptance: public Rust consumers load symbolic/tainted words, mask/mix/rotate
and store them; follow a flag-dependent branch from a logical operation;
and run bounded bit scanning and byte permutation workloads. Observe complete
instruction ASTs/effects, registers/memory, taint, paths and callback order,
including nested execution, replacement roots and partial failures.

Related implementation: existing integer dispatch, common IR, decorated
operand readers, live expression factories, AST numeric/concat/extract
operations, taint and flag services. Keep one verification package, no new
production dependency or unsafe code. Preserve existing explicit malformed
operand, safe borrow and unported instruction errors.

Before production edits, characterize and repeat the pinned native programs,
then seal cases, input bytecodes, reference source and generated bindings.
Do not alter recordings to accommodate mismatches or introduce tolerances.
Preserve historical evidence and the dirty entry boundary in exact before-images.

Development impact: new bit manipulation tests plus existing AArch64 F1/F2,
common NOP and operand-read suites. Changes to shared AST/numeric/taint/CPU
helpers would additionally require both architecture consumers immediately.
The ARM32 execution dispatch itself is unchanged.

Integration milestone: all new cases, public program/error tests, build,
diff, bench, shadow and gate; retained F1/F2/F3/NOP affected gates; all native
and rebuilt Rust retained corpora; workspace fmt, locked offline all-target
check/Clippy/tests and debug/release builds; measured map and preservation
receipt. Completion applies to F4a only: remaining ARM32 instruction families,
other AArch64 handlers, SIMD, solver/LLVM, active lifecycle/suspended aliases
and new targets stay open.
