# LEA segment implementation checkpoint

ADR-095 implements the user-approved [ADR-094 plan](../lea-segment-plan.md),
claim `codex-lea-segment-2026-11-24`. The user's "是" approved this one unit.
Frozen planning, earlier recordings/generated files, pinned native sources
and the initial dirty boundary retain their bytes.

## Production behavior

The shared `SymbolicRegistry::init_lea_ast_with_reader` now takes explicit
current-CPU segment validity. Its plain registry and owning Context callers
determine that flag through metadata lookup, without a concrete read. After
the existing base/index/scale/displacement computation, a valid segment is
read through the existing decorated register reader and added to an SX of
the working LEA. INVALID and foreign-architecture segments are skipped.
Manually supplied ordinary ARM registers can serve as segments; decoders
are unchanged. Base/index metadata-validity boundaries are unchanged.

The SX count uses `wrapping_sub`: narrower segments retain the native large
integer child and wrapped result width. Wider segments sign-extend; equal
widths use the existing zero-count shortcut. Numeric values, SMT, hash and
depth come from actual Rust AST nodes. No projected/synthesized node fields,
new numeric algorithms, production dependency or unsafe code is introduced.

Construction preserves base/index/segment callback stages, PC-relative base
skip, per-read current symbolic ownership, operand decoration, committed
callback mutations and sticky suppression after errors. A failed read or
factory leaves the previous LEA/address intact. Successful engine force=false
preserves nonzero addresses; Context's force argument remains ignored. The
numeric address uses the final evaluation's low 64 bits. All one-to-seven-bit
operands skip reads/publication. Existing memory callbacks refresh only when
the operand already has an LEA, after each successful callback.

## Evidence and boundaries

All 2,573 recorded cases match exactly, including all 2,362 frozen planning
inputs. Recording preceded production edits. The new reference differs from
the frozen adapter only in DLL location. No recording, tolerance, normalized
output or known-difference waiver was changed to obtain matches.

Gate passes 12/12; its lockfile advisory refers to the absent crate-local
lockfile, while this workspace uses the preserved root Cargo.lock and all
workspace checks require `--locked --offline`. Four generated shadow modes
replay the complete corpus with zero mismatches. Three bridge tests check
strict JSON/duplicate rules, actual wrapped SX structure and refresh failure
with committed mutation/sticky retry. Twenty-four additional JSON traps
match, including overwritten nonfinite tokens, excessive digits and nesting.

The unchanged native matrix repeats 2,232 scenarios ten times, checking
23,340 complete ordered rows/pass and 183,328 independently derived fields.
Every event/status row and the first sixteen fields of every nineteen-field
state row have an independent source-derived numeric model. The final three
fields, SMT/hash/depth, are frozen unprojected native regression evidence.
Exact Rust diff compares all fields, including those three. The original
proof boundary remains explicit.

Ten binding-free tests cover the direct registry and owning/scoped Context,
both ARM targets, explicit/default force, staged/PC-skipped reads, INVALID/
foreign skips, signed widening/wrapped narrowing, decoration-width error,
committed errors and sticky retries, one/two-callback automatic refresh,
all seven subbyte widths and retained symbolic graphs. They call the actual
production APIs without linking verification crates or Python.

Both fixtures retain a finite variable node across register concretization,
so live-variable update is defined after errors. The verification port uses
the existing concrete-register-variable setter to synchronize physical state
while preserving symbolic ownership, just as the native setter does. This
does not prove complete graph/engine/destructor lifetimes or unanchored
variable behavior. Broader metadata validity, arbitrary decoration/mode
combinations, lifecycle/donor replacement, BasicBlock simplification, ARM
execution/IR, solver and LLVM remain separate. Whole-library migration is open.

## Validation and timing

See [validation.json](../lea-segment-integration/validation.json),
[bench.json](../lea-segment-integration/bench.json),
[the measured map](../lea-segment-integration/PORT_MAP.md) and
[the preservation audit](../lea-segment-integration/AUDIT.md).

All 49 retained adapters freshly match 86,166 native/Rust cases. The measured
map contains 50 adapters/88,739 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
815 tests and debug/release builds pass. Scenario timing is 231.749 us native
versus 39.671 us Rust (5.84x), with a ship verdict.

Timing includes malformed JSON, parsing/serialization, fixture construction,
observations and bridge overhead. It establishes no direct LEA operation,
ARM execution or application speed claim.

The initial 6,049 files are preserved through 6,042 unchanged files and seven
exact approved before-images. Cargo adds only the verification package;
all existing dependency entries and production manifests retain their bytes.
Historical verifiers retain their boundaries and are not resealed.

The public reader-helper signature gains `segment_valid`; both workspace
callers are adapted. Existing public Context/registry entry-point signatures
remain intact. External direct users of the low-level reader helper must
supply current-CPU validity. The helper is not a new general metadata checker.

## Reproduction

```powershell
$segmentPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$segmentPythonRoot;$env:PATH"
python rust/lea-segment-unit/verify.py
```

Phases: workspace, retained, unit, bench, report. Keep compilation and
DLL-loaded phases separate. The verifier reuses historical mechanics only
in memory with this checkpoint's own preservation boundary. Stop after
this completed single unit. No original-source activation or next-unit work.
Load rust-anything on continuation.
