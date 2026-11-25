# F4e: ARM32/Thumb integer programs

Claim: `codex-f4e-2026-11-25`, complete under ADR-120; authorized by the user's continuation with larger
migration units. Follow ADR-112 and rust-anything; internal handlers are steps
within this capability, not separate deliveries.

Deliver native-supported scalar logical operations and tests, ASR/ROR/RRX/CLZ,
carry/reverse arithmetic, multiply/accumulate, long multiply/accumulate and
signed/unsigned division through existing owner/scoped Instruction/BasicBlock
processing and prepared semantics. Retain existing LSL/LSR and ADD/SUB behavior.

Acceptance: ARM and Thumb programs load, mix/shift, propagate carry,
multiply/accumulate/divide and store symbolic/tainted inputs. Include conditional
execution and IT consumers, condition flags, PC rules, callbacks, replacement
roots and partial failures. Exact native handler inventory and decoded forms
are measured in the coverage receipt before delivery. No full ISA claim.

Reuse shared live factories, ARM conditional/flag helpers and numeric/AST
engines. One characterization adapter; no production crate or dependency.
Preserve malformed operand, safe borrowing and migration-domain diagnostics.
Record/repeat/seal pinned native behavior before changing production dispatch.

Impact: ARM32 validation/dispatch, dataflow helpers and a new integer module.
Run focused public tests and new differential corpus during development.
At integration run all retained native/Rust corpora; F1/F2/F3/F4a-d/NOP gates;
four shadow modes; workspace fmt/check/Clippy/tests and debug/release builds;
bridge-inclusive benchmark; measured map and exact historical preservation.

General bitfields, remaining memory handlers, SIMD, solver/LLVM, active lifecycle
and new release targets remain open. Deliver this complete capability only
after every required check passes; whole-library migration is incomplete.
