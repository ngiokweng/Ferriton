# ARM TaintEngine copy preservation

The [baseline](baseline.json) hashes 1,755 files as they stood before this
approved implementation, including prior uncommitted work. Only eight
existing paths are approved for changes: the root manifest and lockfile,
the existing shared AST/taint implementation, and five project documents.
The other 1,747 files retain their hashes. Exact before-images of the eight
approved paths are archived under `before/`.

The [recording fingerprint](recording.json) freezes all 416 original cases,
their source fingerprint and generated bindings before production edits.
All 205 ADR-050 inputs are included. The original planner, native observer,
recordings and previous adapters remain unchanged. All 39 source-lock
entries, the pinned Triton checkout and native DLLs are checked again.

The [implementation verifier](../taint-engine-copy-unit/verify.py) captures
command logs and JSON evidence here, and writes the complete result to
[validation.json](../taint-engine-copy-unit/validation.json). It uses the
existing pinned [gate tool fingerprint](../path-constraint-integration/tool.json).
The first 416/416 diff and twelve-check gate are also retained separately.
The final [preservation report](preservation.json) verifies the before-images,
recordings and scoped file inventory after documentation updates; the
[approved diff](approved.diff) compares all eight approved paths to their
archived originals.

Run from the Ferriton root:

```powershell
python rust/taint-engine-copy-unit/verify.py
```

The frozen ADR-050 verifier checks a historical preimplementation baseline.
It intentionally rejects ADR-051's approved changes; it is not the current
implementation verifier.
