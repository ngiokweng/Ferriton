# F4h: AArch64 system and authenticated control programs

Complete under ADR-123; claim `codex-f4h-2026-11-25` is done under ADR-112 and the user's continuation.
Deliver ADR/ADRP, MRS/MSR, DMB/DSB/ISB, BRK/SVC, PACIA/PACIB/PACIZA/PACIZB
and the eight native authenticated branch/call handlers together.

Acceptance: binding-free owner/scoped instruction and block processing and
prepared semantics run position-independent address generation, system-register
round trips, barriers, syscall/breakpoint boundaries and signed-pointer calls.
Compare concrete/symbolic state, effects, paths, taint, callback order and partial
failures against the pinned native library. Match its intentional PAC passthrough
and barrier model. Inventory decoder-supported system registers and PAC aliases;
do not invent semantics for native unsupported instructions.

Reuse the existing production Context, AST, CPU, taint and path engines. One
characterization adapter covers the whole capability. No production crate,
dependency, unsafe code or ARM32 execution change is planned.

Impact: AArch64 execution dispatch, fault values and the existing register-branch
helper. Focused development checks cover system programs and existing control
flow; the integration milestone runs all retained native/Rust corpora, affected
execution/NOP gates, four shadow modes, workspace fmt/check/Clippy/tests and
debug/release builds, measured map and bridge-inclusive benchmark. Preserve
historical source/recording/receipt bytes or exact shared-file before-images.

SIMD remains the next complete AArch64 capability; further ARM32 work stays
deferred. Solver/LLVM, lifecycle aliases and target decisions remain in force.
