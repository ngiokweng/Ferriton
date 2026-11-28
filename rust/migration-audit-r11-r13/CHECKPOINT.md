# Migration audit R11–R13

R12 continued optimization and its complete integration milestone are now
finished. The first milestone remains preserved in [the initial archive](rounds/initial/preservation.json)
and [supporting receipts](rounds/initial-support/preservation.json). The final
receipts are sealed under [rounds/final](rounds/final/preservation.json), and
the new source-bound acceptance is [validation.json](validation.json).

The unchanged 592-case libc execution workload measures native 8.459949 ms and
Rust 8.125408 ms per case (1.041x) using the explicitly pinned candidate DLL.
The unchanged 426-case AST-lowlevel workload measures 1.361x native in the
complete bridge suite. All 11 measurement rows are at least native speed.

Continued AST-lowlevel work now passes its unchanged 426-case exact corpus and
measures 1.443x native speed (59.71 vs 41.39 microseconds per case) with bridge
included. The candidate replaces shared-node destructor-stack allocation,
uses fixed-limb uint512 rotation/scaling for AST hashes, builds unary child
storage directly and avoids a duplicate child snapshot during initialization.
Focused proof includes 52 foundation tests, 21,504 arithmetic reference
assertions, Clippy with warnings denied, a release build and formatting checks.
See the [source-bound measurement](r12-continued/performance-continued-ast-fused-unary-hash-ast-lowlevel-release.json).

Full libc profiling on an immutable first-round SDK snapshot found substantial
decode, AST-initialization, operand-build and repeated image-load costs; these
are diagnostic stage timings, not current-source or final performance claims.
The production libc workload is now covered by the completed candidate and full integration receipt.

The user authorized the three audit items and explicitly selected a Rust
package/source SDK for R13. The [contracts](CONTRACTS.md) distinguish executed
symbols, measured performance and installable Rust source from whole-library
or original-language replacement claims.

R11 adds a source-signature-aware guest caller for every one of the 79 AArch64
libc entry points. The original 79,935-byte image and symbol offsets are
unchanged. All 381 domain scenarios, containing 393 real calls, return within
the declared bound; with generated input guards, 592/592 cases match. Two
native repeats agree. The new gate passes 14/14, and all four shadow modes have
zero differences; both comparing modes load Rust and perform 592 comparisons.
See the [module checkpoint](../libc-stubs-execution-unit/CHECKPOINT.md).

R12 removes a second Z3 context and cross-context AST translation from simplify,
builds fresh AArch64 memory maps in bulk, reads ordered ranges in one traversal,
and borrows the non-array symbolic registry once per memory synchronization.
Public ordered memory, wrapping addresses, sparse/defined bytes, overlap,
array-mode behavior and query/model contexts retain their previous contracts.
New direct consumers exercise boundary conditions, retained Z3 terms and
same-name variables owned by different graphs. The performance runner checks
the complete original corpora before alternating repeated release measurements.
Its final results are in
[PERFORMANCE-r12-optimized-candidate.md](PERFORMANCE-r12-optimized-candidate.md) and
[performance acceptance](performance-validation-r12-optimized-candidate.json). The separate warmed
direct Rust SDK benchmark is not substituted for the bridge workloads.

R13 provides the unified [ferriton crate](../ferriton/README.md), exposing all
thirteen production cores with identical core types and default-off backend
features. Internal path dependencies now have versions, and both CPU cores
directly use the aligned Capstone path so external applications need no patch.
The SDK exporter physically materializes the eight shared implementations
inside their package directories, preserves assets and licenses, and locks a
production-only graph without changing registry pins. Development source
sharing and original characterization recordings remain intact.

The [installation acceptance](sdk-installation.json) extracts the ZIP outside
the checkout, verifies all 471 inventoried file hashes, checks local dependency
containment, and executes AArch64, ARM32 and Thumb symbolic/memory consumers
with no Python/Triton runtime lookup. The shipped example works with `--locked`;
all optional backends also pass extracted-source metadata and compilation
checks. Cargo downloads normal dependencies when needed; the native optional
SDKs are configured separately. `target/distribution/ferriton-0.1.0-sdk.zip`
is the source distribution. This is a path-dependency SDK, not a crates.io
publication or original Python/C++ interface package.

The complete [workspace acceptance](workspace/acceptance.json) passes fmt,
all-target check/Clippy with warnings denied, 1,448 tests and Debug/Release
builds. The [feature matrix](environment/feature-matrix.json) passes all eight
combinations, enabling Context backends through the facade's feature forwarding,
plus 16 public Solver consumer tests. Eleven
[affected historical gates](affected-gates/validation.json) pass 154 checks over
20,145 unchanged cases. Their strict receipts remain: AArch64 has a size-only
heuristic failure, resolved using the actual fingerprinted C++ sources and the
same 3x+50 threshold; Solver's two caught raise sites are covered by live traces
of unchanged recorded inputs with exact outputs. Every other check passes.

This machine rebuilds references from clean `D:/Github/Triton` at
`0ff0315021c416995e169334b25eb84f818caaeb`. Its version-matched Capstone 5.0.7,
Z3 4.13.3, Bitwuzla 0.11.0 and LLVM 20.1.8 setup is documented under
[environment](environment/README.md). The old source pin lacks the separately
accepted R01 MOV correction, which remains in Rust. Neither the previous
computer's binaries nor the entire historical 395,820-case acceptance are
represented as rerun here. Historical recordings, receipts and all 65 registry
version/checksum pins remain unchanged.

The [joint verifier](verify.py) checks the actual receipts, source and binary
hashes, repeated-native and shadow comparison counts, unchanged recordings,
dependency pins and extracted archive. Its final
[acceptance](validation.json) joins these independent proofs. No source
activation, native runtime fallback, expected-result edit, tolerance or
known-difference waiver is introduced. Existing safe ownership/ISA boundaries
and Windows x64 MSVC platform scope remain. R14/R15 are separate work.

Reproduce the local build and installation checks:

```powershell
. .\rust\migration-audit-r11-r13\environment\dev-env.ps1 -Llvm
python rust/migration-audit-r11-r13/check_workspace.py
python rust/migration-audit-r11-r13/environment/feature_matrix.py
python rust/libc-stubs-execution-unit/verify.py
python rust/migration-audit-r11-r13/verify_affected.py
python rust/distribution/build_sdk.py --offline
python rust/distribution/verify_sdk.py --all-features
```

Run the final performance suite after other builds stop; retained measurement
filenames require a fresh label for another run. See the performance runner
and report for that sequence. Then run `python rust/migration-audit-r11-r13/verify.py`.
