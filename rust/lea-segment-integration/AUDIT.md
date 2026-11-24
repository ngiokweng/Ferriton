# ADR-095 preservation audit

[baseline.json](baseline.json) fingerprints the 6,049 files present before
this approved implementation, including all preceding dirty work. Seven
exact before-images preserve Cargo.toml/Cargo.lock, the shared AST source,
the owning Context source and MAP/HANDOFF/DECISIONS. The other 6,042 files
retain their initial bytes. Frozen ADR-094 planning, earlier recordings,
generated bindings and historical evidence remain unchanged.

The production patch adds CPU-valid optional segment arithmetic to the
existing reader-based LEA builder and adapts its two callers. It preserves
no-segment algorithms, callback storage/traversal/suppression and lifecycle.
The new boolean is determined using CPU metadata lookup without a concrete
read. SX uses the existing factory and an unsigned wrapping difference.
No production manifest/dependency, registry crate or unsafe code is added.
[implementation.patch](implementation.patch) compares the exact before-images
with the new files; Git HEAD also precedes previous approved dirty work.

Cargo adds only the ferriton-lea-segment verification package. The verifier
rejects modifications to existing lockfile dependency entries or production
manifests. The core dependency closure remains free of PyO3, verification
packages, Python and the original runtime. Test and verification dependencies
remain outside that production closure.

[recording.json](recording.json) pins 2,573 cases, recorded-from metadata,
the original generated manifest, bindings and loader. Every one of the 2,362
frozen planning observations appears exactly in that recording. Recording
and fingerprinting preceded production edits. The sole generated-manifest
addition is the explicit source-aware `size_sources` list; the original is
retained in [recorded-manifest.json](recorded-manifest.json).
[generated.json](generated.json) pins the generated bindings, loader and
shadow. The new reference differs from the frozen adapter only in relative
DLL location. No source-language binding is activated.

The verifier checks all 39 source-lock entries, 55 researched native files,
the pinned clean checkout, selected retained observer DLLs, the unchanged
segment observer, triton/capstone DLLs and the source-aware gate executable.
The original/native source, builds and historical verifiers retain their
bytes and original proof boundaries; older evidence is not resealed.

Native/Rust diff includes every state field, including actual node identity,
evaluation, width, symbolization, SMT representation, hash and depth. The
unchanged independent numeric model derives all event/status rows and the
first sixteen of nineteen fields in state rows. Its unmodeled SMT/hash/depth
remain exact native regression observations. The finite variable anchor is
retained in both fixtures; no unanchored/full-owner lifetime claim follows.
Existing Python stdlib JSON is called only through verification-only PyO3;
production never calls the native observer, reference adapter or model.

Measured checks and scenario timings live in [validation.json](validation.json),
[unit.json](unit.json), [workspace.json](workspace.json),
[retained.json](retained.json), [gate.json](gate.json),
[diff.json](diff.json) and [bench.json](bench.json).
The separate measured map copies manifests/references, preserving original
recording source pins and the historical root PORT_MAP.md.
