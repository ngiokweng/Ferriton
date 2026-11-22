# Memory-area implementation preservation audit

The user approved ADR-046 and its first implementation unit with "開始".
The implementation extends the existing registry, with one generated PyO3
characterization adapter. [Implementation checkpoint](../symbolic-memory-area-unit/README.md)
and [validation](../symbolic-memory-area-unit/validation.json) contain the final
results. The native [ADR-046 evidence](../symbolic-memory-area-planning/README.md)
is historical and remains frozen.

The [baseline](baseline.json) hashes all 1,612 preexisting visible repository
files, including prior uncommitted work. [before.zip](before.zip) contains the
exact before-images of eight authorized existing paths: workspace manifest
and lockfile, the shared AST/engine port, and the five migration documents
including PORT_MAP. [approved.diff](approved.diff) records their final delta.
All 1,604 other baseline files must keep their hashes. New files belong to
this unit's reference adapter, characterization crate, typed core test and
integration evidence.

[initial-recording.json](initial-recording.json) fingerprints the first 483
cases, native source recording, generated wrapper, Python package initializer
and build script before production edits. All 272 frozen planning inputs are
included. A final adapter review found that serde_json represents integer
`-0` as floating zero while Python treats that token as an integer. Ten
[supplemental inputs](numeric-boundary-inputs.jsonl), including floating-zero
rejections and escaped keys, were recorded before correcting that boundary.
[initial-cases.jsonl](initial-cases.jsonl) keeps every prior case, and
[recording.json](recording.json) fingerprints the 493-case superset; no prior
outcome changed. The [native supplemental observations](numeric-boundary-observations.jsonl)
and first [complete validation](initial-validation.json) remain available. The
adapter uses `size_sources` for its thin Python seam plus the exact C++ fixture
source; that accounts for native characterization code without adding it to
production dependencies. The original DLL and the 39-entry native source
lock remain pinned.

The implementation verifier checks source/artifact preservation, repeated
native contracts, all retained native/Rust cases, affected gates, shadow modes,
locked workspace checks and the bridge-inclusive benchmark. Individual diff
and gate JSON results plus workspace logs are stored here. The executable is
the previously fingerprinted source-built rust-anything 2.1.0 described by
[tool.json](../path-constraint-integration/tool.json); its `size_sources` support
is already required by retained native adapters.

Reproduce from the repository root:

```powershell
python rust/symbolic-memory-area-unit/verify.py
```

The older planning verifier checks a preimplementation baseline and will reject
the now-authorized production changes. Use this implementation verifier for
the current checkpoint; do not regenerate its frozen native observations.
