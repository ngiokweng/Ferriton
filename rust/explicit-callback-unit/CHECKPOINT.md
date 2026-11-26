# Explicit concrete callbacks and lazy inputs checkpoint

Explicit concrete callbacks and lazy ARM inputs are complete under ADR-136
and `codex-explicit-callback-2026-11-26`. Owner/scoped Context APIs dispatch
memory and register GET events directly, allowing external trace and emulator
callers to populate inputs before execution. The binding-free example loads
input 37 and memory 5 on AArch64, ARM and Thumb and produces 42.

All 4,411 new native cases match; gate passes 12/12 and four
shadow modes have zero mismatches. All 81 retained native/Rust
corpora freshly match 327,859 cases. The same final build matches
332,270 cases across 82 adapters, with source,
recording and DLL hashes checked before and after replay. All
5 affected gates, workspace fmt/check,
warnings-denied Clippy, 1,313
tests and debug/release builds pass. 10 public tests
and three public execution workloads exercise the usable entry points;
420 native program observations and
20,988 independent guard/state/arithmetic checks
validate the characterization domain.

Complete-fixture timing is 383.949 us native versus
55.060 us Rust (6.97x), including setup,
callback dispatch, observations, JSON and the bridge. This does not measure
isolated APIs or application performance.

Explicit events use the Context's own callbacks, independently of a copied
CPU's donor callback routing. They do not perform a physical read or require
an architecture. Native global-defined guards, overload errors, memory LEA
refresh, reentry and sticky failure suppression retain their native behavior.

Earlier recordings, generated bindings, receipts and native source pins remain
intact. No production dependency, tolerance, known difference, source activation
or historical gate waiver is introduced. Whole-library migration remains
incomplete; existing instruction-form, lifecycle/alias, solver/LLVM,
DOT-equivalence and release-target boundaries remain. This capability claim
is complete; no capability is currently claimed. Continue with one coherent
capability under ADR-112.


[Plan](../explicit-callback-plan.md) |
[Native contracts](../research/explicit-callback-contracts.md) |
[Validation](../explicit-callback-integration/validation.json) |
[Gate](../explicit-callback-integration/gate.json) |
[Diff](../explicit-callback-integration/diff.json) |
[Coverage](../explicit-callback-integration/coverage.json) |
[Final replay](../explicit-callback-integration/final-rust-replay.json) |
[Affected gates](../explicit-callback-integration/affected-gates.json) |
[Shadows](../explicit-callback-integration/shadows.json) |
[Preservation](../explicit-callback-integration/preservation.json) |
[Measured map](../explicit-callback-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/explicit_callbacks.rs).

The frozen native mutation domain covers live append. Public Rust tests
additionally check removal and clear/re-registration after failure; arbitrary
active callback destruction and pointer-order behavior retain prior limits.
The characterization adapter translates both sealed Python observer and
callback fixture files; its size check counts those two sources. Callback
exception transport is documented in the linked native contracts.

Run the standalone Rust caller:

```powershell
cargo run -p ferriton-arm-context-core --example lazy_inputs --locked --offline
```

Reproduce the integration milestone:

```powershell
$callbackPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $callbackPython rust/explicit-callback-unit/verify.py
```

Use `--phase replays` to resume source-bound workers; changed source, recording
or DLL bytes invalidate prior receipts. Historical verifiers remain unchanged.
