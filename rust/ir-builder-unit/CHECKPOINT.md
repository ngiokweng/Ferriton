# Complete ARM IR-builder module checkpoint

The complete common ARM IR-builder module is delivered under ADR-138 and
`codex-ir-builder-2026-11-26`, within the existing typed ARM contract.
`IrBuilder` borrows the configured Context; owner/scoped APIs expose native
pre/post phases, prepared instruction/block construction and shared cleanup.
Existing ARM dispatch and engine ownership are reused. Custom symbolic
register/store effects compute 37 + 5 = 42, and ordinary execution consumes
that result to produce 43 on AArch64, ARM and Thumb.

All 4,963 new native cases match; gate passes 12/12 and four
shadow modes report zero mismatches. All 82
retained native/Rust corpora freshly match 332,270
cases. The same final build matches 337,233 cases across
83 adapters, with source, recording and DLL fingerprints
checked before and after replay. All 10 affected
gates, workspace fmt/check, warnings-denied Clippy, 1,325
tests and debug/release builds pass. 10 public tests,
three standalone ARM workloads, 696 native
consumer observations and 33,240 independent checks
cover the module's declared contract.

Complete-fixture timing is 418.629 us native versus
99.802 us Rust (4.19x), including setup,
custom effects, cleanup, callback observations, caller work, JSON and bridge.
This does not measure isolated APIs or application performance.

Direct pre clears effects before a zero-address PC callback and leaves LEAs,
undefined registers and sticky metadata unchanged. Ordinary builds still
initialize LEAs before pre. Post retains native mode precedence, expression
removal, taint and garbage collection. Borrowed views retain Context ownership;
null raw-pointer constructor inputs and injected allocation failure are outside
the typed facade. Prior instruction-form, active lifecycle/alias, solver/LLVM,
DOT and release-target boundaries remain; whole-library migration is incomplete.

Historical artifacts, native sources and previous recordings remain intact.
The new recording's callback fixture extraction preserves every expected byte
and is archived with its initial source/seal and gate diagnostic. No behavior
normalization, tolerance, known difference, gate waiver, production dependency
or source activation is introduced. This module claim is complete; no next
module is claimed. Continue with complete modules under ADR-137.


[Module inventory](../ir-builder-plan.md) |
[Native contracts](../research/ir-builder-contracts.md) |
[Validation](../ir-builder-integration/validation.json) |
[Diff](../ir-builder-integration/diff.json) |
[Gate](../ir-builder-integration/gate.json) |
[Affected gates](../ir-builder-integration/affected-gates.json) |
[Final replay](../ir-builder-integration/final-rust-replay.json) |
[Shadows](../ir-builder-integration/shadows.json) |
[Coverage](../ir-builder-integration/coverage.json) |
[Preservation](../ir-builder-integration/preservation.json) |
[Measured map](../ir-builder-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/ir_builder.rs).

Run the binding-free consumer:

```powershell
cargo run -p ferriton-arm-context-core --example custom_ir --locked --offline
```

Reproduce the complete module milestone:

```powershell
$builderPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
$env:PYO3_PYTHON = $builderPython
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$(Split-Path $builderPython);$env:PATH"
& $builderPython rust/ir-builder-unit/verify.py
```

`--phase replays` resumes only receipts for unchanged source, recordings and
build artifacts. The original source remains reference; no native fallback
is present in the production dependency closure.
