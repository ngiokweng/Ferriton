# F4k: ARM32 stack, table dispatch and DSP programs

Claimed by `codex-f4k-2026-11-25` under the user's continuation and ADR-112.
One capability completes the fifteen remaining native ARM32 dispatch handlers:
ADR, LDM/STM/STMIB/PUSH/POP, TBB/TBH, PKHBT/PKHTB,
SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. Reuse the existing production core.

Acceptance: execute ARM and Thumb caller programs that save registers, process
packed signed fields, accumulate products and restore registers; copy register
sets through memory; dispatch through byte/halfword tables. Exercise all six
owner/scoped instruction/block processing and prepared routes, predicates/IT,
symbolic state, taint, mode filtering, callbacks and partial failures.

Read the pinned native handlers and research in
`research/arm32-completion-stack-contracts.md` and
`research/arm32-completion-dsp-contracts.md`. Preserve native behavior, including
false-PUSH memory values, live stack/base reads, PC interworking, multiplication
widths and accumulator-taint omissions. Dispatch coverage is distinct from
arbitrary prepared operands, all encodings or hardware ISA conformance.

Record and repeat the native corpus before dispatch edits. Test affected ARM32
execution and the new public programs during development. At integration run
the new diff/gate/shadows/bridge benchmark, all retained native/Rust corpora,
execution/NOP gates, workspace fmt/check/Clippy/tests and debug/release builds.
Audit historical evidence and final source/artifact hashes; refresh the measured
map. Shared AST/CPU/callback services remain unchanged; existing AArch64
execution corpora cover their consumers at the milestone. Add one verification
adapter, no production crate/dependency, unsafe, tolerance, known difference or
source activation. Whole-library solver/LLVM, lifecycle aliases and release
target decisions retain their existing boundaries.
