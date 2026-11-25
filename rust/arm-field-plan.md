# F4f: ARM field parsing and packing programs

Complete under ADR-121; claim `codex-f4f-2026-11-25` is done under ADR-112 and the user's continuation.
Deliver AArch64 bitfield insertion/extraction and scalar sign/zero extensions,
and ARM32/Thumb bitfield clear/insertion/extraction, scalar/paired extension
and extension-add plus bit/byte reversal in one capability. These handlers
share extract/concat/extend and live expression/taint infrastructure.

Acceptance: public owner/scoped instruction and block APIs parse signed and
unsigned packed fields, merge them into output words and store results;
ARM/Thumb programs also reorder bytes and extend/add fields. Preserve exact
native ASTs, immediate/read effects, conditional/IT state, taint, callback
replacement/reentry and partial failures. Existing validation and migration
domain errors remain explicit. No new production crate or dependency.

Record, repeat and seal pinned native observations before wiring dispatch.
Use one characterization export with architecture-specific input bytecodes.
Read primary-source research in `research/arm-field-*-contracts.md` first.
Related handlers and callers are internal steps, not separate checkpoints.

Impact: AArch64 and ARM32 dispatch/validation and new field modules. During
development run public field tests and the new differential corpus. At the
milestone run all retained corpora, nine retained execution/NOP gates, four
shadow modes, workspace fmt/check/Clippy/tests/debug/release, a bridge-inclusive
benchmark, source-pin map and historical preservation. SIMD, remaining memory
and scalar/DSP handlers, solver/LLVM, lifecycle aliases and new targets remain
open. Exact native decoded forms and coverage are measured before delivery.
