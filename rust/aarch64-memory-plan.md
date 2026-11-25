# F4g: AArch64 memory programs

Complete under ADR-122; claim `codex-f4g-2026-11-25` is done under ADR-112 and the user's continuation.
Deliver the native scalar load/store families together: byte/halfword/signed,
unscaled/unprivileged/acquire/release, register pairs and exclusive sequences.
Include the shared SIMD register transfer forms of LDR/STR, LDUR/STUR and
LDP/STP/LDNP/STNP. Structure loads belong with the remaining SIMD capability.

Acceptance: binding-free owner/scoped instruction and block entry points load
packed signed data, copy pairs with base writeback, and run load-exclusive /
store-exclusive retry and failure programs. Compare actual memory, register,
symbolic expression, taint, callback, monitor and partial-error state with the
pinned native library. Preserve native operation order and ASTs exactly.

Dependencies: existing CPU byte tags, memory/register AST and expression
engines, taint assignment, decode/LEA and pre/post IR. Add no production crate,
unsafe or external dependency. One characterization seam and one checkpoint
cover related handlers, common helpers and caller programs.

Impact: AArch64 dispatch/validation, CPU exclusive-tag facade and new memory
helpers. ARM32 production handlers remain unchanged. Run focused public memory
tests and the new native differential corpus while developing; at integration
run all retained native/Rust corpora, affected execution/NOP gates, four shadow
modes, workspace fmt/check/Clippy/tests/debug/release, map source pins and the
bridge-inclusive benchmark. Historical evidence retains its original bytes.

The user's current priority is completion of AArch64 before further ARM32/Thumb
work. After this capability inventory the remaining native AArch64 dispatch,
then group system/control/authentication and SIMD into coherent capabilities.
Do not count W-register forms in AArch64 as ARM32 work. Solver/LLVM, lifecycle
aliases and new release targets retain their existing scope decisions.
