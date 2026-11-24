# ADR-075 preservation audit

The user approved the [ADR-074 plan](../memory-area-symbolization-plan.md).
Claim `codex-memory-area-symbolization-2026-11-24` implements this one unit.
[Validation](validation.json) | [Implementation](../memory-area-symbolization-unit/CHECKPOINT.md).

## Initial boundary

baseline.json hashes the 4,224 preexisting tracked/untracked nonignored
files at implementation start. It includes prior dirty work and the frozen
ADR-074 plan. Seven authorized files have exact copies under before/:

- Cargo.toml and Cargo.lock;
- rust/arm-context-core/src/lib.rs;
- rust/MAP.md, rust/HANDOFF.md, rust/DECISIONS.md and rust/GLOSSARY.md.

The other 4,217 initial artifacts remain byte-identical in place. The
verification script checks every initial hash, each approved before-image,
the native source pin, all 39 source-lock entries, 51 researched sources,
native/observer DLL identities and the pinned source-built gate executable.
Historical verifiers retain their original boundaries and are not rewritten
to accept the new production delta.

## Recording and production changes

The new reference copies the frozen Python facade with only its observer
DLL path adjusted. Before production edits, rust-anything recorded all
2,729 frozen inputs plus 211 generated edge cases: 2,940 total. recording.json
seals the cases, source fingerprint, generated lib.rs, package loader,
build.rs and the original manifest. recorded-manifest.json preserves that
manifest before adding the two explicit source-size paths; the verifier
accepts only that metadata delta. Original bindings and cases remain exact.

implementation.patch records the production/workspace delta relative to
the approved before-images. Cargo adds only ferriton-memory-area-symbolization
and its workspace membership. Existing dependencies are unchanged. The two
production methods reuse the current callback-aware direct operation.
The seven new integration tests use the binding-free public API; the new
verification fixture uses the existing Rust cores, never native observations
or Python as its implementation.

## Measured evidence

- New exact diff: 2,940/2,940, including all 2,729 frozen inputs.
- Source-aware gate: all 12 checks pass, including fmt, warnings-denied
  Clippy, tests, safe code, source-size accounting, errors, API and behavior.
- Four shadow modes: 2,940 cases each, zero mismatches; original override
  checks the generated selector explicitly.
- Frozen native matrix: 2,626 scenarios repeated ten times, 323,682 explicit
  independent assertions and 392,802 rows per pass; all new recorded cases
  freshly replayed natively.
- Frozen lifetime validator: 640 assertions across 192 existing scenarios.
- Retained adapters: 39, rebuilt and freshly matched against 51,270 native
  and Rust cases. Forty mapped adapters contain 54,210 cases.
- Workspace: fmt, locked offline all-target check, warnings-denied Clippy,
  712 tests, debug and release builds pass.
- Fixture benchmark: 668.48 us native, 464.89 us Rust, 1.44x including the
  bridge. No ARM execution or whole-application speed claim follows.

The map uses isolated copies of manifests, references and recording metadata;
line-ending recovery occurs only in those copies. Original roots and
recording pins stay unchanged. validation.json seals current documentation,
sources/tests and the measured receipts. Timing may vary on reproduction.

Only the finite model's explicit assertions are independent derivations;
unchecked fields remain exact native regression evidence. Later-byte physical
mutation has a Rust integration test but no additional native witness.
No behavior waiver, tolerance change, source activation, subsequent unit
or complete-application equivalence is claimed.
