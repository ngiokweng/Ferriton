# ADR-071 preservation and verification boundary

The user approved the concrete [ADR-070 plan](../register-symbolization-plan.md).
Claim `codex-register-symbolization-2026-11-23` implements that one unit.
The [baseline](baseline.json) fingerprints 3,766 pre-existing artifacts,
including dirty work and the frozen planning checkpoint. Seven exact
before-images permit changes only to the root Cargo manifest/lockfile,
Context source, shared AST/registry source and current map/handoff/decisions.
The other 3,759 artifacts remain byte-identical. Earlier verifiers retain
their original preservation boundaries.

The new reference copies the frozen adapter, changing only its DLL location.
`recording.json` pins that reference, all 1,659 cases, recording provenance
and generated bindings. All 1,448 frozen input/observation pairs remain in
the recording. The generated manifest is archived verbatim; its only added
metadata is `size_sources`, counting the unchanged Python facade and native
observer as the source of the verification port. No recording, wrapper,
expected result, known-difference waiver or float tolerance changes.

`preserve()` checks the native checkout pin and clean tracked source, all 39
source-lock entries, the plan's 49 researched-source fingerprints, frozen
fixture sources and native DLL identities. The original frozen observer is
unchanged; six focused owner-mutation witnesses live in a separate new DLL.
Their finite expectations are specified independently in `supplements()`.
The repeated native outputs and corresponding Rust tests check publication,
preservation-read owner replacement, final-write owner removal/replacement,
temporary-root lifetime and captured physical values. Unchecked native AST
traversal remains regression evidence.

The workspace adds one verification bridge package. Exact before/after Cargo
comparison confirms that every prior dependency package is unchanged.
Production dependencies are unchanged and the production dependency tree
contains no PyO3, native observer or new verification bridge. The Context
reuses its raw-write continuation and staged expression allocator. The shared
registry adds short variable-publication/value-update seams; callback-free
symbolization remains separate. A caller-held mutable variable borrow now
returns an explicit value-update error through that shared seam, rather than
panicking. This is a Rust ownership boundary, with no native reference-borrow
equivalence claim.

The unit's gate uses the existing fingerprinted source-aware rust-anything
executable and [tool patch](../context-lea-integration/tool.patch). This
preserves all checks and accounts for native observer source in the size
check; no gate check is waived. The root locked workspace checks verify its
lockfile because the generated unit is a workspace member. Full diagnostics
are in `logs/`; measured unit/gate/shadow/retained/workspace/benchmark results
are summarized in [validation.json](validation.json).

The isolated map copies manifests/sources and recovers historical line endings
from unchanged recording pins. It rewrites no original root or recording.
The final implementation patch, source/test/documentation fingerprints and
evidence hashes are recorded by the new verifier's `report` phase.

No source binding is activated and no subsequent unit is started. Native
allocation failure, ID wraparound, unsupported forged metadata outside the
stated fixtures, inconsistent private state, invalidated raw references,
cyclic graphs and unbounded callback recursion remain excluded. Finite
witnesses do not prove complete public API/application equivalence.
