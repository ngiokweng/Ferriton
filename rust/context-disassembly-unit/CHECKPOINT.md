# Context single-instruction disassembly implementation checkpoint

ADR-099 implements the user-approved [ADR-098 plan](../context-disassembly-plan.md),
claim `codex-context-disassembly-2026-11-24`. This checkpoint covers one
in-place decoder unit. Frozen planning, historical evidence and the initial
dirty workspace retain their recorded boundaries.

## Production behavior and API

`ArmContext::disassemble(&mut self, instruction: &mut Instruction) -> Result<(), String>`
and the matching `CallbackContext` delegate decode with the actual current
CPU and its existing IT state. Shared std-only `DecodedHeader`,
`DecodedOperandValue`, `DecodedMemoryOperand` and `InstructionUpdate` values
carry incremental writes from the existing ARM32/AArch64 converters. Context
lowers those writes into the existing Instruction, OperandWrapper and
MemoryAccess types. Existing CPU JSON/snapshot APIs retain their outputs
through the same conversion algorithms.

Architecture validation precedes empty-opcode validation. Empty input
retains operands and dispatches no PC callback. Nonempty input clears only
operands before a zero address reads the current PC once through callbacks.
An effective PC of zero stays zero; an explicit address skips the read.
Callback failures retain committed CPU mutations and sticky suppression.

ARM32 captures its decoder selection before the PC callback, while the
instruction's Thumb metadata and postprocessing use the live mode afterward.
Headers and operands are applied before any later conversion error. Nested
IT errors retain partial metadata and pending decoder conditions. AArch64's
stored instruction Thumb, the physical opcode tail, positive sticky
branch/control flags and untouched effects/expressions/AST roots survive
instruction reuse.

Opcode size above the physical 16-byte buffer is rejected before slicing,
operand clearing or callbacks with
`Instruction::disassemble(): Opcode size exceeds the 16-byte buffer.`
Native out-of-bounds reads are excluded from characterization; no recorded
case is waived for this safe Rust boundary.

The Context API and shared events contain no JSON, Python or native observer.
The existing CPU converters still construct their legacy JSON outputs
alongside typed events. This unit adds no external production dependency,
unsafe code, execution/IR implementation or source activation.

## Evidence and proof boundaries

All 2,805 pre-edit recorded native/Rust cases match exactly, including every
one of the 2,594 frozen planning inputs. The reference differs from the
frozen adapter only in relative DLL location. No recordings, normalization,
float tolerance or known-difference waiver were changed to obtain matches.

Gate passes 12/12. Four generated shadow modes (old, shadow, new and the
unit-specific original override) replay all 2,805 cases without mismatches.
Twenty-four additional JSON transport traps also match, with ten native
repeat comparisons each. Existing verification-only PyO3 calls Python's
stdlib JSON to retain strict integer, duplicate-key, escaped-key and
overwritten nonfinite-value parsing. Ordered serde snapshot fields preserve
complete native output strings. Those dependencies stay outside production.
The gate's crate-local lockfile advisory coexists with the root Cargo.lock
and successful locked offline workspace checks.

The unchanged 2,500-scenario native matrix repeats ten times (25,000 exact
comparisons), retaining 27,426 complete ordered rows and checking 306,134
source-derived invariants per pass. The independent model covers sequencing,
PC mutation/suppression, address/size/buffer rules, retained effects and
early errors. Complete decoded IDs/text/operands, late-error partial metadata
and IT progression remain unprojected native regression observations. Exact
Rust diff compares all those fields; the model does not reimplement Capstone.

Two supplemental complete native error snapshots are separate from the
2,805-case generated corpus. `vmov.f32 s0, #1.000000e+00` fails after appending
one register (the pinned ARM32 metadata represents S0 as unknown, one bit);
`mcr p15, #0, r0, c7, c10, #5` fails before appending operands. The supplemental
executable reuses the unchanged frozen observer, repeats ten times (20
comparisons) and matches complete before/status/after strings in a Rust test.

Twelve binding-free tests exercise owner/scoped APIs and the CPU update
stream: guard ordering, oversized metadata, zero-PC single read, explicit
maximum/wrapping address, saved/live Thumb split, callback failure/retry,
partial operand errors, IT persistence, opcode tail, AArch64 Thumb and
retained roots/effects/sticky flags. Four adapter tests additionally cover
strict parsing, scoped sticky retry, seeded empty/invalid operands and the
two supplemental complete native snapshots.

The fixtures query actual CPU/instruction state, active and inactive operand
payloads, full scalar fields and physical opcode buffers. Seeded effects,
expressions and roots use explicit identity anchors. This finite evidence
does not establish arbitrary opcode/metadata coverage or unanchored graph
and destructor lifetimes. Capstone remains a partial dependency fit: Rust
5.0.6 versus oracle 5.0.7. Block/memory decoding, callback alias mutation of
the suspended instruction, active lifecycle/donor replacement, ARM
execution/IR, solver and LLVM remain separate. Whole-library migration is
incomplete.

## Validation, timing and preservation

[Validation](../context-disassembly-integration/validation.json) |
[Benchmark](../context-disassembly-integration/bench.json) |
[Measured map](../context-disassembly-integration/PORT_MAP.md) |
[Preservation audit](../context-disassembly-integration/AUDIT.md).

All 51 retained adapters freshly match 91,803 native/Rust cases. The measured
map contains 52 adapters and 94,608 recorded cases with unchanged recording
source pins. Workspace fmt, locked offline all-target check, warnings-denied
Clippy, 843 tests and debug/release builds pass. Production's normal
dependency tree contains no Python/PyO3 or verification observer/package.

The benchmark measures complete scenarios, including malformed JSON,
fixture setup, parsing/serialization, observations and bridge costs. Its
measurements and verdict are retained in bench.json. They establish no
direct disassemble-method, ARM execution or application speed claim.
Scenario timing is 329.147 us native versus 267.777 us Rust (1.23x), with a
ship verdict.

The initial 6,433 files retain their boundary through 6,423 unchanged files
in place and ten exact approved before-images. Cargo adds only the new
verification package; existing dependency entries and production manifests
retain their bytes. Historical verifiers are not resealed.

## Reproduction

```powershell
$disassemblyPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$disassemblyPythonRoot;$env:PATH"
python rust/context-disassembly-unit/verify.py
```

Phases: workspace, retained, unit, bench, report. Keep compilation and
DLL-loaded verification in separate processes. Historical mechanics are
reused only in memory under this checkpoint's boundaries. Native planning
builds remain as frozen evidence; if the supplemental executable needs
rebuilding, use `python rust/context-disassembly-integration/build_supplement.py`
with the same environment. A fresh executable fingerprint is an environment
change to audit, never a reason to overwrite the pinned observations.

Stop after this completed approved unit. No original-source activation or
next-unit work has started. Load rust-anything on continuation.
