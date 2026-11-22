# ARM TaintEngine preservation

The [baseline](baseline.json) hashes the workspace as it stood before the
approved taint implementation, including prior uncommitted work. The
[recording fingerprint](recording.json) captures the original 674 cases,
their source fingerprint and the generated bindings before production
edits. The [implementation verifier](../taint-engine-unit/verify.py)
checks these hashes, the pinned source and DLL, the prior corpora and
the shared Rust consumers.
