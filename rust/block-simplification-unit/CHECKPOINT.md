# ARM basic-block simplification

Complete under `codex-block-simplification-2026-11-25` and ADR-128, following
ADR-112 and the user's continuation with capability-sized units. The final
rebuilt Rust replay matches all 298,256 cases across 74 adapters, bound to
final source and DLL hashes. The combined validation receipt passes.

One capability supplies native solver-free dead-store elimination through
`ArmContext::simplify_block` and `CallbackContext::simplify_block`. It includes
physical CPU snapshots, fresh temporary engines/modes, original Context
concrete callbacks, transitive symbolic liveness, load/store value and effective-
address dependencies, sorted/rebased output and optional raw NOP padding.
Production changes stay in the existing binding-free cores, with one new
verification package and no new registry package, unsafe code or source activation.

The public example reduces three overwritten AArch64 writes to `mov x0, #3`.
Twelve public integration tests include scoped nested calls, persistent callback
suppression after errors, copied memory/register values, exclusive monitor
preservation and 64 independent optimized-program integer checks. Two transport
tests cover invalid requests, negative-zero integers and duplicate decoded keys.

All 1,748 recorded cases match; gate passes 12/12 and four shadow modes have
zero mismatches. The finite corpus contains 36 complete programs, both padding
choices, three initial PC/value states, seven callback modes, repeated calls,
native faults and decode/branch/callback errors, and 25 supplemental transport
requests. The first 1,723 cases remain an exact byte prefix. An observer-only
helper extraction retained all expected bytes and re-recorded source provenance;
native callback failures are returned as JSON and separately audited in coverage.
Both native recordings were repeated twice. No expected output, tolerance,
normalization, known difference or historical gate waiver was introduced.

All 73 retained native/Rust corpora freshly match 296,508 cases. All 16 affected
CPU/AST/callback/execution gates pass. Workspace fmt, locked offline all-target
check, warnings-denied Clippy, 1,223 tests and debug/release builds pass.
The measured map has 74 verification adapters and 298,256 cases with unchanged
recording source pins; these are adapter counts, not whole-library completeness.

The complete characterization fixture measures 3,717.994 us native versus
534.395 us Rust (6.96x), including setup, two simplifications, result/AST
observation, JSON and the verification bridge. This does not establish isolated
optimizer or application speed.

Native behavior is retained: ARM32 CPU assignment omits Thumb/IT, so even a
Thumb owner simplifies using a fresh ARM decoder. Concrete callbacks receive
and mutate the donor Context while execution reads copied CPU values. Memory
callbacks refresh LEA through the donor exactly once per successful callback.
Returned faults leave partial results available; exceptions propagate and
callback suppression persists after a failure. UDF (native ARM ID 232) now
returns the native undefined-instruction fault through common IR instead of a
migration-range error, as exposed by this capability's native recordings.

The algorithm rebases decoding to zero, may replace a zero address with copied
PC, keeps the first duplicate address, sorts surviving addresses and compresses
output gaps unless padding is requested. Padding uses undecoded NOP values and
adds no trailing padding. It preserves native liveness quirks; arbitrary
PC-relative relocation equivalence is not claimed. Existing supported instruction
forms, safe false copied-Thumb policy, suspended-alias/lifecycle boundaries,
solver/LLVM exclusions and release-target decisions remain in force. DOT
equivalence and whole-library completion remain open.

[Plan](../block-simplification-plan.md) |
[Validation](../block-simplification-integration/validation.json) |
[Final Rust replay](../block-simplification-integration/final-rust-replay.json) |
[Contracts](../research/block-simplification-contracts.md) |
[Diff](../block-simplification-integration/diff.json) |
[Gate](../block-simplification-integration/gate.json) |
[Coverage](../block-simplification-integration/coverage.json) |
[Retained regression](../block-simplification-integration/retained.json) |
[Affected gates](../block-simplification-integration/affected-gates.json) |
[Shadows](../block-simplification-integration/shadows.json) |
[Preservation](../block-simplification-integration/preservation.json) |
[Measured map](../block-simplification-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/block_simplification.rs) |
[Public example](../arm-context-core/examples/simplify_block.rs).

Run the public example without Python or the native oracle:

```powershell
cargo run -p ferriton-arm-context-core --example simplify_block --locked --offline
```

Reproduce the complete verification milestone using the retained CPython 3.14.6:

```powershell
$blockPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $blockPython rust/block-simplification-unit/verify.py
```

The verifier supports isolated `--phase` runs. Recording scripts refuse to
overwrite existing seals; earlier recordings and receipts remain unchanged.
