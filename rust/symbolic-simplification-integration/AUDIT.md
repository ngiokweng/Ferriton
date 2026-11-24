# Direct simplification implementation boundary

The user approved the concrete ADR-064 plan. Claim
`codex-symbolic-simplification-2026-11-23` implements that single unit under
ADR-065. The frozen plan, observers, model and expected native outputs remain
unchanged. This audit explains which earlier files may change and how to
reproduce the checks; final results are in the
[validation receipt](../symbolic-simplification-unit/validation.json).

`bootstrap.py` saved the hashes of 2,743 prior nonignored files before copying
the facade, scaffolding the bridge or editing production code. Eight intended
paths have exact before-images: the workspace manifest/lockfile, four migration
documents and the two existing production implementation files. The baseline
is never refreshed.

Adding the approved fifth `CallbackKind` also requires two exhaustive match
arms in the retained concrete-callback characterization helper. Its parser
still selects only the original four concrete kinds. That source was archived
against its original baseline hash before editing, and the ninth path is
documented separately in [boundary-extension.json](boundary-extension.json).
This is a compile compatibility change to the helper, not a changed recording.
Downstream Rust callers with exhaustive matches over `CallbackKind` must also
handle the new variant.

The preservation check verifies 2,734 prior files in place and nine exact
before-images. It includes the user's pre-existing dirty work and every
ADR-064 planning artifact. Changes to the production files and Cargo files
must match [implementation.patch](implementation.patch). New typed tests and
the new bridge implementation are separately hashed by the final receipt.
No older verifier is rewritten to accept this implementation.

`record.py` copied the frozen native facade, changing only the native-build
path, then analyzed, bridged and recorded it before production edits. The
[recording receipt](recording.json) checks all 765 cases, the recorded source
fingerprint and generated wrappers; every one of the 554 frozen observations
must occur in the new recording. No known-difference exception or floating
tolerance was introduced. Bindings remain generated and byte-matched.

The root manifest adds only this verification bridge. The lockfile adds one
package entry and retains all existing packages. Production dependency
manifests remain unchanged, and the normal ARM Context dependency tree must
contain neither PyO3 nor a native oracle. All 39 source-lock entries, the pinned
native checkout and source hashes, copied native libraries and observer hashes
are verified. The unrelated sibling Triton checkout remains unchanged.

The verifier reuses the existing audited gate executable and records its
fingerprint. Its scoped checks avoid treating generated wrappers and dependency
code as the new port; workspace format, Clippy, tests and builds independently
check the actual production sources. Cargo uses the shared root lockfile with
`--locked --offline`. The tool's per-crate lockfile notice refers to that
shared-workspace layout, not an absent dependency lock.

All retained native/Rust cases are freshly replayed after rebuilding the real
workspace. Retained gates run on a copied workspace with byte-matched current
production and test sources. Only copied reference paths/line endings and
manifest size-source paths are relocated. Historical files in the real
workspace are preserved. The final map uses these fresh gate/diff receipts,
including the updated concrete-only helper and the new direct simplifier.

Builds precede DLL loading; verification phases run in separate processes so
Windows does not keep modules locked during compilation. Run
`python rust/symbolic-simplification-unit/verify.py` with the isolated Python
3.14.6 PATH from the [checkpoint](../symbolic-simplification-unit/CHECKPOINT.md).
The phases are workspace, retained, unit, gates, bench and report.

The native fixture's 400 scenarios repeat ten times. The independent finite
model computes complete walk traces and selected invariants for other families;
33,678 reported checks include fields compared by modeled-trace equality.
The 7,414 non-printer rows include cache and edge fields that remain native
regression evidence; 1,014 printer rows preserve all three representations.
No arbitrary-graph equivalence or whole-application speedup is claimed.

The implementation provides direct simplify/dispatch only. Existing expression
allocation stays explicitly callback-free. Arbitrary callback-driven graph
edits beyond returned replacements, callback-list/lifecycle mutation during
dispatch, automatic allocation hooks, BasicBlock simplification, segment
arithmetic, ARM execution/IR, solver and LLVM remain separate. Native undefined
behavior and ADR-029's pointer-order boundary retain their existing exclusions.
No source activation or subsequent unit is performed at this checkpoint.
