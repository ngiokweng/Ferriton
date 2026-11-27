# Migration audit R04–R10

Authorized by the user's request to continue R4–R10 with rust-anything.
R05 is already complete under ADR-143. Existing R01–R03 changes and all
historical recordings remain intact. This is one authorized integration wave;
each implementation module receives its own native characterization and gate.

Implementation, individual module proofs and final integrated acceptance are
complete. The passed receipts are recorded in [checkpoint](migration-audit-r4-r10/CHECKPOINT.md)
and [validation](migration-audit-r4-r10/validation.json). No next module is started.

| Module | Contract | Acceptance |
| --- | --- | --- |
| R04 | Public AST parent operations, ancestor extraction, cached width, explicit collection and raw children editing | Native C++ observer, safe graph ownership tests, exact diff, source-aware gate and retained strict v5 checks |
| R06 | Align actual Capstone source to native 5.0.7 without changing the binding version | Source comparison, exhaustive Thumb16 plus arbitrary ARM/AArch64 decoder cases, retained decoder checks, strict gate |
| R07–R08 | Defined active callback exception/null behavior, cross-architecture populated-array assignment and explicit safe ownership policies | Isolated native subprocess probes, typed lifecycle/borrow tests, exact diff, source-aware gate and retained strict v5 checks |
| R09–R10 | Native value-container operations and lossless arbitrary-byte metadata through storage, copying, hashing and byte output APIs | Native byte observer and container tests, full-byte matrices, exact diff, strict R09 gate and source-aware R10 gate with retained strict v5 checks |

Existing UTF-8 APIs stay available. New byte accessors preserve invalid UTF-8
and embedded NUL. String-returning renderers report invalid UTF-8 rather than
silently returning replacement output; byte renderers preserve original output.
Legacy text-only getters expose a documented replacement view for new invalid
inputs. No existing valid UTF-8 behavior or recording is changed.

Native allocator pointer sequences, invalidated iterators, dangling aliases,
allocation failure and uninitialized copied Thumb fields need source-specific
dispositions; a passing finite corpus is not a claim of defined C++ behavior
for those states. Existing safe Rust policies are retained and tested.

The integration milestone runs workspace fmt/check/Clippy/tests/builds, new
module build/diff/bench/shadow/gate, affected historical evidence and source
preservation checks. Final receipts and remaining boundaries are recorded in
`migration-audit-r4-r10/` and MIGRATION_AUDIT.md.
