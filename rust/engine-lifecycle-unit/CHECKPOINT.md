# Context engine lifecycle and reusable analysis sessions

Context engine lifecycle and reusable analysis sessions are complete under ADR-134
and `codex-engine-lifecycle-2026-11-26`. Owner/scoped APIs remove and reinitialize
analysis engines independently of the selected CPU, control AST representation
and reset reusable sessions. The binding-free example runs two fresh symbolic
analyses on AArch64, ARM and Thumb, preserving input 37 and producing 42 each time.

All 1,939 new native cases match; gate passes 12/12 and four shadow
modes have zero mismatches. All 79 retained native/Rust corpora freshly
match 323,189 cases. The same final build matches 325,128 cases
across 80 adapters, with source, recording and DLL hashes checked before
and after replay. All 12 affected gates, workspace fmt/check,
warnings-denied Clippy, 1,293 tests and debug/release
builds pass. Eleven public lifecycle tests include nine independently checked
execution iterations; native corpus checks add 8,208
arithmetic and lifecycle assertions. A separate repeated native supplement
checks displaced engine ownership, variable-width collisions, LEA suppression,
unconfigured guards and active Thumb IT state.

The complete fixture measures 358.021 us native versus
124.919 us Rust (2.87x), including setup, retained
graphs, rendering/lifting, callbacks, repeated analysis, observations, JSON and
the bridge. This is not an isolated API or application speed measurement.

Removing engines retains physical CPU state, Thumb decoder state, modes and
callbacks while replacing AST context. Physical writes and concrete-state
transplants commit before the missing-symbolic-engine error. Empty area writes
remain successful. Direct initialization retains the current AST and displaced
engine-owned graphs, restarting IDs with native variable-pool collisions.
Displaced Rust owners are retained until the Context drops; native leaked-owner
lifetime after Context destruction is outside the existing alias boundary.
Four unconfigured symbolic facade guards now preserve native NO_SYMBOLIC errors.

Prior artifacts, recordings, generated bindings and native source pins match
their preserved seals. During integration, one historical corpus record failed
its seal and native replay. Its anomalous bytes were archived; three independent
backups agreed byte for byte with the original seal. The shared file and its
hardlink aliases were restored from those exact bytes, with the cause still
undetermined. Preservation and native/Rust replay then passed without changing
expected behavior or verification criteria. See the integrity-repair receipt.
No production dependency, tolerance, known difference, source activation
or historical gate waiver is added. Whole-library migration remains incomplete:
instruction-form coverage, arbitrary active lifecycle/destructor aliases,
solver/LLVM inclusion, DOT equivalence and release targets retain their existing
boundaries. Native processing after engine removal dereferences null IR; this
undefined path is excluded from parity, and Rust returns its existing IR error.
This capability claim is complete; no capability is currently claimed.
Continue with one coherent capability under ADR-112.

Implementation: [engine_lifecycle.rs](../arm-context-core/src/engine_lifecycle.rs)
and the shared Context facade separate selected CPU ownership from live engines.
Metadata, concrete access, disassembly and concrete-state transplant use either
the live or detached CPU. Analysis guards continue to require actual engines.
No production Python bindings or original-runtime dependency is introduced.
The existing callback-free registry helpers retain their historical Rust-only
unconfigured architecture guard; native-equivalent symbolic facade calls use
the symbolic guard. Native lifecycle methods omitted by Python are observed by
a separately built C++ extension calling the pinned public implementation.

The finite corpus covers all 1,728 declared combinations: unconfigured,
AArch64, ARM and Thumb, six lifecycle transactions, four initial representation
values (including the native invalid-mode error), three physical inputs, direct
or callback entry and three memory modes, plus generated invalid requests.
Reset runs directly where deleting active native callback state is outside the
established alias boundary. Each native recording was repeated twice before
the Rust implementation. The initial Python missing-clear-method recording is
retained as bootstrap evidence; the complete observer replaced that method
before rerecording and sealing the authoritative corpus. Expected outputs were
never manually edited. No new enum-invalid, OOM, null-IR crash or full destructor
lifetime equivalence is claimed.

[Plan](../engine-lifecycle-plan.md) |
[Contracts](../research/engine-lifecycle-contracts.md) |
[Validation](../engine-lifecycle-integration/validation.json) |
[Gate](../engine-lifecycle-integration/gate.json) |
[Diff](../engine-lifecycle-integration/diff.json) |
[Coverage](../engine-lifecycle-integration/coverage.json) |
[Native supplement](../engine-lifecycle-integration/native-supplement.json) |
[Final replay](../engine-lifecycle-integration/final-rust-replay.json) |
[Affected gates](../engine-lifecycle-integration/affected-gates.json) |
[Shadows](../engine-lifecycle-integration/shadows.json) |
[Preservation](../engine-lifecycle-integration/preservation.json) |
[Integrity repair](../engine-lifecycle-integration/integrity-repair.json) |
[Measured map](../engine-lifecycle-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/engine_lifecycle.rs).

Run the binding-free caller:

```powershell
cargo run -p ferriton-arm-context-core --example reusable_sessions --locked --offline
```

Reproduce the milestone:

```powershell
$lifecyclePython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $lifecyclePython rust/engine-lifecycle-unit/verify.py
```

Use `--phase replays` to resume source-bound corpus workers. Source, recording
or DLL changes invalidate their earlier receipts. Historical verification
scripts and receipts remain unchanged.
