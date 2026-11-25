# F4f: ARM field parsing and packing programs

Complete under ADR-121, 2026-11-25; claim `codex-f4f-2026-11-25` is done.

## Public capability

Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute 31 additional native scalar handlers:
AArch64 BFI/BFXIL/SBFIZ/SBFX/UBFIZ/UBFX, SXTB/SXTH/SXTW/UXTB/UXTH;
ARM32 BFC/BFI/SBFX/UBFX, SXTB/SXTH/SXTB16/SXTAB/SXTAH/SXTAB16 and unsigned
counterparts, RBIT/REV/REV16/REVSH. ARM and Thumb recorded forms parse,
repack and store fields; public Rust workloads also load symbolic/tainted inputs.

Preserve native extract/concat/extension ASTs, metadata-only field immediates,
read/publication/PC ordering and callback replacement/partial failures.
AArch64 insertion unions destination taint; ARM32 BFI ignores retained destination
taint and BFC uses immediate taint. Paired adds wrap independently per halfword.
RBIT/REV16 snapshot the second condition before publication, and REV keeps its
special pipelined-PC and execution-mode behavior. Existing malformed-operand,
safe-borrow and migration-domain diagnostics remain explicit. No unsafe or
production dependency is added; no new public entry point is required.

Production: `arm-context-core/src/execution_fields.rs`,
`execution_arm32_fields.rs` and both architecture dispatch/validation paths.
[AArch64 public tests](../arm-context-core/tests/aarch64_fields.rs) |
[ARM32 public tests](../arm-context-core/tests/arm32_fields.rs).
The previous unported-instruction regression now uses YIELD because UXTB
has become supported; its entry version is preserved in an exact before-image.

## Fresh evidence

All 14,879 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 66 retained
adapters freshly match 236,474 native/Rust cases; all nine affected
execution/NOP gates pass. The measured map has 67 adapters and
251,353 cases with unchanged recording source pins.
Nineteen public field workload/model tests and one transport test join
1,098 passing workspace tests. Workspace fmt,
locked offline all-target check, warnings-denied Clippy and debug/release builds pass.
Independent concrete native models pass 2,534 checks.
Characterization fixture timing is 557.100 us native versus
176.306 us Rust, 3.16x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed.

[Validation](../arm-field-integration/validation.json) |
[Gate](../arm-field-integration/gate.json) |
[Retained corpora](../arm-field-integration/retained.json) |
[Affected gates](../arm-field-integration/affected-gates.json) |
[Coverage](../arm-field-integration/coverage.json) |
[Native contracts](../arm-field-integration/native-contracts.json) |
[Measured map](../arm-field-integration/PORT_MAP.md) |
[Preservation](../arm-field-integration/preservation.json).

## Oracle and finite evidence

All 193 input-only programs succeed against pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`; observations repeat exactly and
were sealed before dispatch wiring. There are 14,668 structured requests and
211 generated invalid requests. Six owner/scoped/instruction/block routes,
eight mode combinations and nine callback configurations exercise source overlap,
bit/sign boundaries, rotated ARM/Thumb extension sources, conditional ARM and
Thumb IT consumers, replacement roots, reentry and partial failures.

The full-state corpus compares instruction ASTs/effects, concrete/symbolic/taint/
path state, memory, modes and callback order. Prepared block routes compose the
actual native per-instruction API because its Python wrapper has no matching block
overload. ADR-029 retains equivalent-key effect membership without pointer ordering.
Independent concrete models use Python masks/sign arithmetic/lane wrapping,
not expected values from Rust or the original AST implementation.

Thumb simple extension/bitfield/permutation forms are recorded. Thumb DSP paired
and add-extension encodings are not in this corpus; their shared native handlers
are proved with ARM forms. Arbitrary prepared graph/operand edits, width-zero and
u32-wrapped bitfield metadata, PC edge forms and graph/destructor lifetimes remain
outside this finite equivalence claim. Prepared invalid-range errors have public
Rust regression tests checked against the primary source.

Historical sources, recordings, bindings and receipts retain entry bytes or exact
before-images. Reproducible Cargo build caches are excluded from preservation;
new build caches live under root `target/`. No behavior difference, tolerance,
gate waiver or source activation occurs. Primary sources:
[AArch64 contracts](../research/arm-field-aarch64-contracts.md) |
[ARM32 contracts](../research/arm-field-arm32-contracts.md).

## Reproduce

```powershell
$f4fPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4fPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4fPythonRoot/python.exe"
& "$f4fPythonRoot/python.exe" rust/arm-field-fixtures/native_contracts.py
& "$f4fPythonRoot/python.exe" rust/arm-field-fixtures/coverage.py
& "$f4fPythonRoot/python.exe" rust/arm-field-unit/verify.py
```

Verifier phases accept `--phase`. Use separate processes for DLL-loaded checks
and compilation. Preserve historical receipts. New fixture regeneration alone
uses Keystone under `target/f4f-tools`; recorded bytecodes need no assembler.

## Remaining scope

F1-F3 and F4a-F4f are delivered. Remaining memory handlers, further scalar/DSP
families and SIMD remain open, along with solver/LLVM, active lifecycle aliases
and new release targets. Whole-library migration is incomplete. Continue with
one coherent workload capability under ADR-112 and rust-anything.
