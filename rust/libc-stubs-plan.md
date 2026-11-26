# Complete ARM libc-stubs module (ADR-139)

Complete under ADR-139 and ADR-137; claim `codex-libc-stubs-2026-11-26`.

| Original contract | Work and acceptance |
| --- | --- |
| `stubs/aarch64-libc.cpp`: complete `code` vector | Preserve every byte, including internal tables, zero-filled data and trailing bytes. Compare the entire image in native-recorded chunks. |
| Same file: complete `symbols` map | Preserve every name and u64 offset, including internal entry points; iterate in native `std::map` name order. Verify every entry and unknown/Unicode/NUL names. |
| `includes/triton/stubs.hpp`: ARM namespace | Expose AArch64 libc data from the existing binding-free library. There is no ARM32 stub in the source. x86 remains excluded under ADR-001. |
| Owned code/symbol containers | Provide independent owned snapshots for callers needing patches, retaining defaults and other snapshots. Original public containers are mutable; static defaults do not need process-global mutation. |
| Memory-image and execution callers | Resolve image-base plus symbol offset using u64 wrapping address arithmetic; load through existing Context memory APIs; run representative native stub routines, compare results and output memory, and supply a binding-free example. |

The native module is executable data, not host implementations of libc.
Do not replace functions with Rust host libc or rewrite their guest instructions.
Original source/build pins remain reference only; production embeds the exact
licensed guest image and symbols with provenance. No additional dependency is
needed. Existing ARM execution-form and solver/LLVM/release boundaries remain.

Characterize the pinned original twice before production edits. Record full
image/catalog, boundaries, offset relocation at ordinary/wrapping bases, private
patches, and real calls. Keep exact recording bytes. During development run the
new tests and focused native comparisons. At the single module milestone run
all retained native/Rust corpora, new and affected gates, four shadow modes,
workspace fmt/check/Clippy/tests/debug/release builds, measured port map and
bridge-inclusive benchmarks. Module completion requires every inventory row.

Every inventory row is complete. [Checkpoint](libc-stubs-unit/CHECKPOINT.md) records passing source-bound evidence and the benchmark limitation.
