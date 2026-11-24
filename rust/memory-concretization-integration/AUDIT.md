# ADR-079 preservation and measurement audit

The initial dirty workspace is frozen in `baseline.json`. Seven approved
files have exact before-images under `before/`: Cargo.toml, Cargo.lock, MAP,
HANDOFF, DECISIONS, Context source and shared AST/registry source. All other
4,567 pre-existing files retain their bytes, including previous uncommitted
work, planning observers, recordings, generated bindings, source locks,
historical evidence and verifiers. Existing validation hashes are preserved
as historical receipts; none is updated to disguise a changed boundary.

`recording.json` pins all 7,461 cases and the original generated files before
production edits. It includes the generated manifest before the documented
`size_sources` addition, archived as `recorded-manifest.json`. That field
counts both the original Python transport and the native observation source
for the source-aware gate. It does not change exports or recordings. The
reference changes only the frozen adapter's DLL location.

Cargo adds one verification package without changing prior dependency entries.
Production remains binding-free. `implementation.patch` compares the four
approved code/manifest files with their before-images. Tests, docs, source
pins, native DLLs, fixture source fingerprints, generated files and all
receipts are checked and sealed by `validation.json`.

`unit.json` records the exact diff, 12 gate checks, complete native replay,
four shadow modes and focused lifetime results. `lifetime/` preserves its
own independent complete-row expectations and provenance. `retained.json`
contains fresh native/Rust comparisons for 41 prior adapters and 59,653 cases.
`workspace.json` records locked offline checks, 732 tests, debug/release builds
and a production dependency-tree check. `bench.json` reports calls including
serialization and the bridge; it does not measure instruction execution or
application speed.

The measured map uses relocated copies of manifests, references, recordings
and port sources under ignored `native-build/`. Only copies recover historical
LF/CRLF distinctions. No original root or recording fingerprint is rewritten.
All 42 adapters and 67,114 cases retain their recorded source pins. The map
describes verification adapters, not complete Triton API/application coverage.

Reproduce using `../memory-concretization-unit/verify.py` and the isolated
Python 3.14.6 PATH in its checkpoint. Keep native build and DLL-loading phases
in separate processes. Planning, recordings and lifetime observations remain
immutable on subsequent runs; implementation receipts can be refreshed.
