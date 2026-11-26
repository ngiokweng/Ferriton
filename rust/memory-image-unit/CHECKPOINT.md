# Sparse memory images and range invalidation checkpoint

Sparse memory images and range invalidation are complete under ADR-135 and
`codex-memory-image-2026-11-26`. Owner/scoped Context APIs query and clear raw
address/length ranges beyond MemoryAccess's size limit, sharing existing CPU
operations. The binding-free example loads a 96-byte image, executes input 37
to produce 42, invalidates it and reloads a patch producing 43 on AArch64, ARM
and Thumb. It executes instructions decoded from the loaded physical image.

All 2,731 new native cases match; gate passes 12/12 and four
shadow modes have zero mismatches. All 80 retained native/Rust
corpora freshly match 325,128 cases. The same final build matches
327,859 cases across 81 adapters, with source, recording
and DLL hashes checked before/after replay. All 10
affected gates, workspace fmt/check, warnings-denied Clippy,
1,301 tests and debug/release builds
pass. Six public tests include six image execution workloads; the native
supplement repeats those six independently checked workloads twice. The range
corpus adds 29,106 independent membership,
read, retained-state and partial-write checks.

Complete-fixture timing is 293.584 us native versus
103.823 us Rust (2.83x), including owner setup,
physical/symbolic memory, callbacks, range transactions, snapshots, JSON and
the bridge. It does not measure isolated APIs or application performance.

Empty ranges remain defined but require an architecture. Defined zero bytes,
holes and wrapping 64-bit addresses retain native behavior on both CPUs.
Physical clears preserve symbolic bindings, taint and exclusive tags and do
not dispatch concrete callbacks. Detached CPUs still support inspection and
invalidation. Failed reloads retain completed physical writes and native
callback suppression; missing symbolic engines fail after physical publication.

Earlier recordings, bindings, receipts and native source pins remain intact.
Callback fixtures were separated from exported observers after a gate coverage
diagnostic; the original reference/recording are archived, every expected byte
is unchanged and both native recordings were repeated twice. Callback failures
remain explicitly checked by differential cases and an independent partial-write
model. No production dependency, tolerance, known difference, source activation
or historical gate waiver is introduced.

Whole-library migration remains incomplete. Existing instruction-form,
lifecycle/alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. This capability claim is complete; no capability is currently claimed.
Continue with one coherent capability under ADR-112.


[Plan](../memory-image-plan.md) |
[Native contracts](../research/memory-image-contracts.md) |
[Validation](../memory-image-integration/validation.json) |
[Gate](../memory-image-integration/gate.json) |
[Diff](../memory-image-integration/diff.json) |
[Coverage](../memory-image-integration/coverage.json) |
[Native execution supplement](../memory-image-integration/native-supplement.json) |
[Final replay](../memory-image-integration/final-rust-replay.json) |
[Affected gates](../memory-image-integration/affected-gates.json) |
[Shadows](../memory-image-integration/shadows.json) |
[Preservation](../memory-image-integration/preservation.json) |
[Measured map](../memory-image-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/memory_image.rs).

Run the standalone Rust caller:

```powershell
cargo run -p ferriton-arm-context-core --example memory_image --locked --offline
```

Reproduce the integration milestone:

```powershell
$imagePython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $imagePython rust/memory-image-unit/verify.py
```

Use `--phase replays` to resume source-bound workers; changed source, recordings
or DLL bytes invalidate their earlier receipts. Historical verifiers remain
unchanged. Native hash-map ordering is compared as sorted sparse membership
under the existing contract; infeasible allocation/range sizes retain prior limits.
