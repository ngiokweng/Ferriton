# ADR-093 preservation audit

[baseline.json](baseline.json) fingerprints all 5,862 files present at the
start of the approved implementation, including previous dirty work.
Six exact before-images preserve Cargo.toml, Cargo.lock, the production
Context source and MAP/HANDOFF/DECISIONS. All other 5,856 files remain in
place with their initial hashes. Frozen ADR-092 planning, prior recordings,
generated bindings and historical evidence are unchanged.

The production patch adds only two scoped Thumb delegates and concise
owning/scoped docs. [implementation.patch](implementation.patch) is computed
against these before-images, not against Git HEAD, which also precedes the
previous approved dirty work. CPU clear/write algorithms, callback traversal,
storage/suppression, engine owners and production manifests are unchanged.
Cargo membership and the lock add only ferriton-callback-thumb, using
existing dependencies; the verifier rejects changes to old lock entries.

[recording.json](recording.json) pins 1,412 cases, recorded-from metadata,
the original generated manifest, bindings and loader. All 1,201 frozen
planning observations appear exactly in those recordings. Recording was
completed before production edits. [recorded-manifest.json](recorded-manifest.json)
preserves the manifest before the explicit source-aware size_sources entry;
the verifier requires that this is the sole manifest change.
[generated.json](generated.json) pins the generated shadow, loader and
bindings. The new reference differs only in DLL location from the frozen
adapter. No source binding activation occurs.

The verifier checks all 39 source-lock entries and 55 researched native
files, the pinned clean checkout, the new and selected retained native
observers, triton/capstone DLLs and the existing source-aware gate tool hash.
The existing native build is used without changing its sources or binaries.
Historical verifiers retain their boundaries and are never resealed to
accept the new production source.

Every Thumb observation in the new native/Rust traces is an actual query.
The new unit uses no cached flag or output projection. ADR-091's historical
cached trace and unprojected native evidence remain as recorded. Finite
captures/seeds do not prove complete graph/registry/path/destructor lifetime.
All core methods remain binding-free; PyO3/stdlib JSON exists only in the
verification adapter.

Current checks and measured fixture timings are in
[validation.json](validation.json), [unit.json](unit.json),
[workspace.json](workspace.json), [retained.json](retained.json),
[gate.json](gate.json), [diff.json](diff.json) and [bench.json](bench.json).
The separate measured map uses copied manifests/references and retains
every recording source pin; originals and root historical PORT_MAP.md are
not relocated or rewritten.
