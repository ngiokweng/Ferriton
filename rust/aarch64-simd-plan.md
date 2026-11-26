# F4i: Native AArch64 SIMD programs

Complete under ADR-124; claim `codex-f4i-2026-11-25` is done. The user authorized the next capability under
ADR-112 and AArch64-first ADR-122; F4h is the entry baseline.

Deliver the remaining eight native handlers FMOV, LD3, LD3R, LD4, LD4R,
MOVI, UMOV and XTN, together with decoded vector forms of shared MOV,
ADD/SUB/MUL/SMULL/UMULL/NEG, logical and bit-transform handlers. Inventory the pinned
decoder and native exceptions before implementation. Native behavior,
including packed rather than per-lane arithmetic and unsupported native
forms, is the contract. This does not implement a general hardware NEON model.

Acceptance: public owner/scoped instruction and BasicBlock processing and
prepared semantics deinterleave a byte packet with LD3, transform a vector,
store it and extract a scalar; a second workload replicates structure data,
narrows elements and stores the packed result. Symbolic inputs, taint,
128-bit parent state, callback order/reentry and partial failures must match.

Use existing binding-free context, AST, CPU, operand metadata, memory and
taint engines. Add one characterization adapter with six existing public
routes; no production crate, dependency, unsafe, activation or tolerance.

Impact: dispatch and SIMD implementation affect AArch64 execution and share
live factory/memory services with prior execution units. Run focused public
SIMD tests and the new native differential corpus during development. At
integration run all retained native/Rust corpora, affected execution/NOP gates,
workspace fmt/check/Clippy/tests and debug/release builds, four shadow modes,
bridge-inclusive benchmark and measured map. Retain original sources,
recordings, generated bindings and receipts byte-for-byte, using shared-file
entry before-images; reproducible Cargo caches remain excluded.

Native source: pinned `aarch64Semantics.cpp` dispatch at 269-452; FMOV 2355;
LD3/LD3R/LD4/LD4R 2379/2602/2846/3096; MOV/MOVI 4591/4619;
UMOV 6588; XTN 6767. Source risks are summarized in the capability research.

Further ARM32 work, solver/LLVM, active lifecycle aliases and release-target
decisions retain their existing boundaries. Whole-library migration remains
incomplete. A completed SIMD capability does not expand the pinned source's
instruction dispatch or promise every prepared operand mutation.
