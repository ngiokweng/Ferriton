# Engine copy/assignment implementation audit

This checkpoint implements the user-approved ADR-044 unit under ADR-045.
The [unit README](../symbolic-engine-copy-unit/README.md) describes the API and
[validation](../symbolic-engine-copy-unit/validation.json) records the result.

- `baseline.json` hashes all 1,573 files that existed before implementation.
- `before.zip` contains exact before-images of the ten existing files that
  this checkpoint may change, including earlier uncommitted work.
- `approved.diff` is generated from those before-images by the implementation
  verifier. All other 1,563 baseline files must retain their hashes.
- `recording.json` fingerprints the new bridge and 254-case recording made
  before production edits. The only subsequent bridge configuration change
  identifies both the Python and native observer as size sources, matching
  the project's existing source-built tool workflow.
- `capacity-evidence.json` records the corrected native global enum capacity,
  its 151 native observations and additional source hashes.

The source-built rust-anything executable must match the already recorded
fingerprint in `path-constraint-integration/tool.json`; no gate is waived.
The historical planning verifier intentionally checks a preimplementation
baseline. Leave that verifier and its frozen artifacts unchanged and use
`symbolic-engine-copy-unit/verify.py` for the current implementation.

No prior adapter, recording, generated wrapper or native planning artifact is
rewritten. The native source checkout and source-lock fingerprints remain
unchanged. Stop at this implementation checkpoint before another unit.
