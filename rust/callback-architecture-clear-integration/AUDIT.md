# ADR-091 preservation boundary

The user approved ADR-090's one scoped physical-clear delegate with "是".
The [baseline](baseline.json) fingerprints 5,671 initial files, including
all preexisting dirty planning work. Six authorized paths have exact
before-images under `before/`: root Cargo manifest/lock, owning Context
source and MAP/HANDOFF/DECISIONS. All other 5,665 files retain their bytes.

Production adds the scoped delegate and owning/scoped docstrings only. The
existing CPU clear implementation, callback loops, cursor, storage, modes,
engines and production manifests are unchanged. Cargo changes add only the
new verification package. New direct tests and verification files are outside
the initial baseline; they are included in the completed validation receipt.

[recording.json](recording.json) preserves all 809 preimplementation cases,
their source provenance, the original generated manifest and bindings.
`recorded-manifest.json` archives the exact manifest before its native
`size_sources` annotation. [generated.json](generated.json) pins the generated
shadow. No recorded expected output, known difference or tolerance changed.

The new reference applies only the approved native-only `exclusive` output
projection, before recording, plus DLL relocation. All 598 frozen inputs are
included and checked against the same projection of frozen observations.
Unprojected native observations/model/source inventory retain their original
hashes. The Context bridge emits no synthetic tag query. Scoped Thumb trace
fields cache the last real owning observation; actual owning observations
and direct typed tests separately check Thumb after dispatch. Standalone
CPU tests query real exclusive tags without claiming private Context access.

The implementation verifier checks all 39 source locks, 52 native source
fingerprints, the pinned clean checkout, original/dependency DLLs, selected
prior callback observer DLLs and the source-aware gate executable. Older
verifiers are imported only for reusable mechanics under in-memory globals;
their source bytes and historical preservation boundaries are not modified.
The patch and measured receipts are kept here, separate from frozen planning
and all previous integration evidence.
