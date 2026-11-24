# ADR-081 preservation audit

The [baseline](baseline.json) seals the 4,757 files present before this
approved implementation, including existing uncommitted work. Six files
have exact before-images under `before/`; the remaining 4,751 files must
match their original SHA-256 in place. These are separate from historical
planning/implementation audits, which retain their original hashes and
preservation boundaries.

## Approved changes

- `Cargo.toml`: add only `rust/concretization-controls-unit` as a workspace
  member. Parsed comparison after removing that member equals the baseline.
- `Cargo.lock`: add only `ferriton-concretization-controls`, depending on
  existing local cores and already locked registry crates. Removing that
  package restores every previous dependency entry.
- `rust/arm-context-core/src/lib.rs`: correct the explicit register-clear
  guard; add owning/scoped all-register/all-memory controls. Add three minimal
  existing-operation delegates for actual Context register-taint seeding and
  scoped taint/mode observation. Registry algorithms and automatic writes
  are unchanged. Production manifests/dependency closure are preserved.
- MAP, HANDOFF and DECISIONS: record approval, implementation, measured
  validation and this completed checkpoint.

New files are limited to the verification adapter/reference, recording and
generated bridge/shadow, six binding-free tests, verification runner,
checkpoint documentation and evidence in this integration directory.
The [implementation patch](implementation.patch) compares production/Cargo
changes against exact before-images, without attributing earlier dirty work
to this unit.

## Frozen and native identities

[recording.json](recording.json) seals all 2,448 recorded cases, their source
pins, Python reference and generated bindings before production changes.
The original generated manifest is archived as [recorded-manifest.json](recorded-manifest.json).
Its only later addition is the explicit `size_sources` list pointing to the
unchanged Python transport and native C++ observer; manifest comparison
checks this exact delta. No recording, known-difference file or tolerance
is changed.

The entire ADR-080 planning directory is part of the initial baseline,
including its 2,237 frozen inputs, 25,203 complete-row observations/model,
analysis, verifier and source inventory. All older references, recordings,
bindings, plans, research, source locks and reports must remain unchanged.
This checkpoint does not invoke an older verifier under its obsolete
preservation boundary; it reuses only in-memory replay/map mechanics with
new output roots and the current boundary.

The runner checks the pinned original commit and clean tracked checkout,
39 source-lock entries and 51 researched source fingerprints, native observer,
Triton/Capstone DLL copies and source-aware gate executable. Native compilation
and DLL-loaded checks run in separate processes.

## Measured state

[Validation](validation.json) seals exact 2,448/2,448 diff, gate 12/12, four
clean shadows, native/model replay, 42 retained adapters with 67,114 exact
native/Rust cases, all 740 workspace tests and locked offline check/Clippy/
debug/release results. [Measured map](PORT_MAP.md) covers 43 adapters and
69,562 cases with unchanged recording source pins. Fixture timing is
309.17 us native versus 108.00 us Rust, 2.86x including serialization/bridge.
This is not an ARM/application performance measurement.

Every snapshot reads actual public state. A short-lived registry copy probes
the sole possible aligned key and variable counter; it owns nothing across
controls or callback transitions. New native retention evidence covers
expression handles/reference ASTs, and automatic-write evidence covers a
valid enabled-callback write/failure retry. Other owner/write forms are not
newly measured. Finite witnesses do not establish complete API/application
equivalence. No source binding activation, new production dependency or next
unit is claimed.
