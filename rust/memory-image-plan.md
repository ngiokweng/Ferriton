# Sparse memory images and range invalidation

Complete under ADR-135; implemented by `codex-memory-image-2026-11-26` under ADR-112 and ADR-135.
One capability completes Context's address/length physical-memory facade with
owner/scoped range queries and clears, using the existing CPU implementations.

Acceptance: load an image longer than 64 bytes on AArch64, ARM and Thumb;
inspect defined zero bytes and holes; disassemble/execute input 37 + 5;
invalidate the image and reload a patched program producing 43. Verify empty,
nonstandard and wrapping ranges, symbolic/taint/exclusive retention, engine-less
CPUs and callback calls/failures with native recordings before implementation.

Impact: Context memory queries/clears and existing MemoryAccess callers;
physical area reads/writes, CPU sparse memory, callback access, memory-backed
disassembly and ARM execution. Run focused memory-image tests during development.
At integration run new/retained differential corpora, affected gates, four
shadow modes, workspace fmt/check/Clippy/tests/debug/release builds, measured
map, dependency audit and complete-fixture benchmark. Preserve old recordings,
generated bindings, native pins and receipts; bind validation to final hashes.

Native unordered-map iteration is observed as sorted address/value membership,
within the existing sparse-memory boundary. Arbitrary allocation failure,
infeasibly large ranges and active receiver destruction retain prior limits.
