# ADR-097 preservation audit

[baseline.json](baseline.json) fingerprints all 6,242 files present before
this approved implementation, including preceding dirty work. Seven exact
before-images preserve Cargo.toml/Cargo.lock, shared AST source, owning
Context source and MAP/HANDOFF/DECISIONS. The remaining 6,235 files retain
their initial bytes. Frozen ADR-096 planning, older recordings/generated
files and historical evidence retain their original proof boundaries.

The production patch adds LeaRegisterValidity and uses its base/index flags
for LEA width and read decisions. Both existing callers compute the named
flags through metadata lookup without concrete callbacks. Segments, readers,
arithmetic factories, publication/force, symbolic ownership, callback
storage/traversal/suppression and lifecycle retain their algorithms.
[implementation.patch](implementation.patch) compares exact before-images
with current files; Git HEAD also precedes earlier approved dirty work.

Cargo adds only the ferriton-lea-register-validity verification package.
The verifier rejects changes to existing lockfile dependency entries or
production manifests. The production dependency tree remains free of PyO3,
Python, the observer and verification packages. No new unsafe code is used.

[recording.json](recording.json) pins 3,064 pre-edit cases, recorded-from
metadata, original generated manifest, bindings and loader. All 2,853 frozen
planning observations occur exactly in those cases. The only generated
manifest addition is the source-aware size_sources list; its original bytes
are retained in [recorded-manifest.json](recorded-manifest.json).
[generated.json](generated.json) pins bindings, loader and shadow. The new
reference differs from the frozen adapter only in relative DLL location.
Original source bindings are not activated.

The verifier checks all 39 source-lock entries, 55 researched native files,
the clean pinned checkout, current and selected retained observer DLLs,
triton/capstone DLLs and the source-aware gate executable. The original
native code, builds and historical verifiers retain their bytes; older
evidence is not resealed to accommodate this implementation.

Native/Rust diff includes every state field, querying actual node identity,
evaluation, width, symbolization, text, hash and depth. The independent
numeric model derives all event/status rows and sixteen of nineteen state
fields; SMT/hash/depth remain complete native regression observations.
Foreign physical snapshot zeros are explicit guarded fixture sentinels.
Both fixtures retain the finite variable-node anchor. Canonical default
displacement has one bit; zero-width-displacement/GPR fallback and full
metadata/graph/engine/lifecycle domains are outside this proof.

Measured results are in [validation.json](validation.json),
[unit.json](unit.json), [workspace.json](workspace.json),
[retained.json](retained.json), [gate.json](gate.json),
[diff.json](diff.json) and [bench.json](bench.json). The separate measured
map copies manifests/references while preserving all recording source pins
and the historical root PORT_MAP.md.
