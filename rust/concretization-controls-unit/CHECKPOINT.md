# ADR-081 Context concretization controls checkpoint

The user approved the [ADR-080 plan](../concretization-controls-plan.md) with
"開始". Claim `codex-concretization-controls-2026-11-24` completes this single
unit. [Validation](../concretization-controls-integration/validation.json) |
[Preservation audit](../concretization-controls-integration/AUDIT.md) |
[Measured map](../concretization-controls-integration/PORT_MAP.md).

## Production changes

ArmContext and scoped CallbackContext now expose `concretize_all_registers`
and `concretize_all_memory`. They use the existing registry clears after the
native symbolic-engine check. Explicit `concretize_register` now uses that
same check, including for default/invalid metadata. Valid parent selection,
silent invalid/foreign-parent no-op and retained expression/AST ownership
remain unchanged.

All-memory drops the array owner and clears byte owners/aligned cache directly;
there is no physical read, byte loop, expression allocation or callback.
All-register clears the existing architecture-sized slots. Both preserve
physical state, the other symbolic domain, modes, taint, counters and active
callback suppression. An outer callback error retains the completed clear.
Registry algorithms and automatic register-write ordering are unchanged.

To observe real Context state in the approved native matrix, the same change
adds a direct `set_register_taint` delegate and scoped read-only `taint_engine`
and `is_mode_enabled` delegates. They reuse existing state and operations;
the verification adapter does not substitute expected taint/mode values.
Production dependencies remain unchanged. The new PyO3 package is verification
transport over the binding-free cores.

## Evidence and limits

- Exact diff: 2,448/2,448, including all 2,237 immutable planning inputs and
  211 generated edge cases. Source-aware gate: 12/12. Four shadow modes replay
  the entire corpus without mismatches, including checked original override.
- The retained native observer/model matches all 2,163 scenarios, with ten
  deterministic comparisons each, 25,203 complete derived rows and 246,966
  object fields per pass. Public ARM enum IDs reuse ADR-010 metadata. The
  Rust adapter matches every complete native trace exactly, including JSON
  field order, strict integer tokens and decoded duplicate-key behavior.
- Six new binding-free tests cover unconfigured errors, aliases/default/
  foreign selection, domain isolation, taint/modes, counters, absence of
  callbacks/allocation, repeated clears, scoped failure/retry, retained
  expressions/reference ASTs, post-release expiry and aligned-cache refresh.
  Two verification tests cover parser semantics and retained array lifetime.
- All 42 retained adapters freshly match 67,114 native/Rust cases after
  rebuild. The map contains 43 adapters and 69,562 cases with unchanged
  recording source pins. Workspace fmt, locked offline all-target checks,
  warnings-denied Clippy, 740 tests, debug and release builds pass.
- Bridge-inclusive fixture benchmark: 309.17 us native versus 108.00 us Rust,
  2.86x; the tool verdict is "Ship it". [Measurements](../concretization-controls-integration/bench.json)
  include fixture serialization and bridge costs, not ARM execution or
  application throughput.

Snapshots query actual public owners, physical state, taint and modes. The
sole possible aligned key is checked by querying a short-lived registry
copy and comparing the returned root with its recorded expression. The next
variable ID is read by allocating a disposable variable on that copy, which
changes only its own weak map/counter and never the shared AST. Probe owners
expire before every control/callback transition.

The new native matrix's automatic write witness uses a valid callback-enabled
r1 write and failure retry. It does not newly characterize disabled callbacks,
oversized input, CPU rejection or nested symbolization. Retention witnesses
do not newly measure instruction/path roots or variable-only owners; path
preservation is source-derived. Finite complete-row evidence does not prove
complete public API/application equivalence or distinguish equivalent owners
between observations. Existing Rust borrow errors and prior native allocation,
ID-wraparound, unsupported-metadata/private-state, invalidated-reference,
cyclic-graph and unbounded-recursion exclusions remain.

## Preservation and reproduction

The initial 4,757-file dirty boundary is preserved through 4,751 unchanged
files and six exact approved before-images. Frozen planning, recordings,
generated bindings, source locks and historical evidence retain their bytes.
Cargo adds only this verification package; existing dependency entries and
production dependency manifests remain unchanged. The verifier checks all
39 source-lock entries, 51 native source fingerprints, pinned checkout,
observer/dependency DLL identities and retained source-aware gate executable.
Historical reports are not resealed.

Use the retained isolated runtime and separate native builds from DLL loads:

```powershell
$controlsPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$controlsPythonRoot;$env:PATH"
python rust/concretization-controls-unit/verify.py
```

Phases: `workspace`, `retained`, `unit`, `bench`, `report`. Implementation
receipts may be refreshed; recordings, generated wrappers, frozen planning
and earlier evidence remain byte-checked. The workspace lock is validated
using locked offline commands. The gate's standalone-lock advisory refers
to the absent local unit lockfile.

Stop at this completed unit. No original source binding is activated and no
subsequent unit is started. Callback-list/mode/Context lifecycle mutation,
CPU-state replacement, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate.
