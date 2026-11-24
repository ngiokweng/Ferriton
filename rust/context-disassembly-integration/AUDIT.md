# ADR-099 preservation audit

[baseline.json](baseline.json) fingerprints all 6,433 files present before
this approved implementation, including preceding dirty work. Ten exact
before-images preserve Cargo.toml/Cargo.lock, MAP/HANDOFF/DECISIONS, shared
architecture-value source, both CPU converter sources and Context's owner
and CPU adapter sources. The remaining 6,423 files retain their initial
bytes in place. Frozen ADR-098 planning, older recordings/generated files
and historical evidence retain their original proof boundaries.

The production patch adds std-only typed incremental decoder updates,
exposes them through the existing CPU conversion loops and applies them to
the current shared instruction through owning/scoped Context APIs. PC
callbacks, selected/live ARM32 mode, decoder IT state, error-time mutations,
opcode tails, sticky flags and retained effects/roots keep their native
ordering. [implementation.patch](implementation.patch) compares exact
approved before-images with current source; Git HEAD also precedes earlier
approved dirty work. Binding-free tests and the new verification adapter
are fingerprinted separately in validation.json.

Cargo adds only the ferriton-context-disassembly verification package. The
verifier rejects changes to existing lockfile dependency entries or
production manifests. Context's normal dependency tree remains free of
Python/PyO3, native observers and verification packages. No new unsafe code
is used. Existing CPU converters retain their legacy JSON output path
alongside typed updates; the Context API itself does not use JSON.

[recording.json](recording.json) pins 2,805 cases and recorded-from metadata
created before production edits. All 2,594 frozen planning observations are
included exactly. [recorded-manifest.json](recorded-manifest.json) retains
the original generated manifest; the only addition is the source-aware
size_sources list naming the reference and unchanged native observer.
The reference differs from the frozen adapter only in relative DLL location.
No cases or known-difference waivers are edited. Source bindings are not
activated.

[generated.json](generated.json) pins bindings, build script, generated
README, Python loader and shadow. [generated-initial.json](generated-initial.json)
retains the initial receipt, which also included mutable .rust-anything
runtime-cache files. Only those tool-managed cache entries were removed
from the immutable binding receipt; the tool regenerates its driver during
normal verification. All original binding hashes remain identical, and the
subsequently generated shadow has its own retained fingerprint.

The verifier checks 39 source-lock entries, 57 researched native files, the
clean source checkout at `0ff0315021c416995e169334b25eb84f818caaeb`, current
and selected retained observer DLLs, Triton/Capstone DLLs and the pinned
source-aware gate executable. Frozen native files and historical verifiers
retain their bytes. Earlier evidence is not resealed for this implementation.

Native/Rust comparisons retain complete ordered outputs, querying actual
instruction scalars/buffers, active/inactive operand values, callbacks and
anchored effects/expression/root identities. The 306,134 source-derived
checks/pass do not independently derive all decoded metadata, late-error
state or IT progression; those remain unprojected complete native regression
evidence. The two supplemental error snapshots, source and executable pins
are recorded separately in [supplement.json](supplement.json), with 20
native repeat comparisons and a complete Rust string comparison. They are
not counted in the 2,805-case diff/gate or the recorded-case map.

Native opcode reads beyond the allocated buffer are excluded, while the
safe Rust API rejects sizes above 16 before slicing or mutation. No recorded
case is waived. Finite opcodes/metadata and explicit identity anchors do not
prove full graph/destructor lifetimes, same-instruction callback alias
mutation, active lifecycle replacement or execution/IR behavior. Capstone's
5.0.6/5.0.7 version difference retains its previously documented partial fit.

Measured results are in [validation.json](validation.json),
[unit.json](unit.json), [workspace.json](workspace.json),
[retained.json](retained.json), [gate.json](gate.json),
[diff.json](diff.json) and [bench.json](bench.json). The separate measured
map copies manifests/references while preserving recording source pins
and the historical root PORT_MAP.md. Benchmark timings include scenario,
JSON/setup/observation and bridge costs; they do not establish direct-method
or application speed.
