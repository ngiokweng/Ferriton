# LEA base/index CPU-validity implementation checkpoint

ADR-097 implements the user-approved [ADR-096 plan](../lea-register-validity-plan.md),
claim `codex-lea-register-validity-2026-11-24`. The user's approval covers this
one unit. Frozen planning, earlier recordings/generated files, native sources
and the initial dirty boundary retain their bytes.

## Production behavior and API

The shared LEA builder now uses current-CPU membership for base/index width
selection and reads. Canonical foreign IDs and INVALID supply zero nodes
through the existing factories, without a concrete read or decoration.
Width priority is valid base, valid index, displacement, then the existing
GPR fallback. Nonzero PC-relative input skips the base read while preserving
that width priority. Invalid index subtraction still produces the existing
subtraction-of-zero AST; scale and displacement nodes remain real nodes.

The documented `LeaRegisterValidity` type has named base/index/segment fields.
It replaces the low-level reader helper's single segment-validity boolean.
Both workspace callers use existing CPU metadata lookup before entering the
shared builder; this lookup dispatches no concrete callback. External direct
users of `init_lea_ast_with_reader` must pass the new validity value. Ordinary
registry/Context/scoped entry-point signatures remain intact.

Segments retain their existing stage, unsigned SX wrap and node structure.
Valid reads retain staged callbacks, current symbolic ownership and operand
decoration. Construction failures retain the previous LEA/address and commit
earlier callback mutations. Register/memory suppression and retries keep
their existing rules. Context still ignores its force argument; engine
force=false preserves a nonzero address after publishing the rebuilt node.
Subbyte memory operands still skip construction and reads.

No new production dependency, unsafe code, metadata validator, callback
policy, lifecycle design or source-language activation is introduced.

## Evidence and proof boundaries

All 3,064 recorded native/Rust cases match exactly, including every one of
the 2,853 frozen planning inputs. Recording and fingerprinting preceded
production edits. The reference differs from the frozen adapter only in
relative DLL location. No recording, normalization, tolerance or known-diff
waiver was changed to obtain matches.

Gate passes 12/12, and all four generated shadow modes replay the corpus
without mismatches. The original-override verifier uses this unit's exact
generated environment-variable name. The gate's crate-local lockfile advisory
coexists with the preserved root Cargo.lock and locked offline workspace
checks. Three bridge tests cover strict JSON/duplicate rules, a foreign base
with a valid narrow index and failed automatic refresh/sticky retry. Twenty-four
additional JSON traps also match; stdlib JSON is called only through existing
verification-only PyO3, outside the production dependency closure.

The unchanged native matrix repeats 2,724 scenarios ten times, retaining
25,054 complete ordered rows/pass and independently checking 212,482 fields.
The source-derived numeric model covers all event/status rows and the first
sixteen fields of nineteen-field state rows. SMT text/hash/depth are complete
unprojected native regression fields outside that model. Exact Rust diff
compares every field, including those three.

Nine binding-free tests call actual registry, owning and scoped APIs. They
cover both CPU targets; foreign/absent reads; narrow width and PC-relative
priority; zero/nonzero addresses and force; default displacement and actual
subtraction structure; selected segments; callback mutation/failure/sticky
retry; one/two memory refresh hooks; live and concretized symbolic index
roots; all seven subbyte widths; and retained valid width-mismatch errors.

Default Immediate displacement is one bit wide, so canonical absent-register
fallback uses one-bit arithmetic. The source's zero-width-displacement/GPR
fallback remains unmeasured. Foreign physical snapshots are explicitly
guarded zero sentinels, rather than foreign CPU reads. Symbolic scenarios
retain a finite variable-node anchor across concretization; this establishes
neither unanchored-variable nor complete engine/graph/destructor lifetimes.
Arbitrary metadata, all decoration/mode combinations, lifecycle/donor routing,
BasicBlock simplification, ARM execution/IR, solver and LLVM remain separate.
The whole-library migration remains incomplete.

## Validation, timing and preservation

[Validation](../lea-register-validity-integration/validation.json) |
[Benchmark](../lea-register-validity-integration/bench.json) |
[Measured map](../lea-register-validity-integration/PORT_MAP.md) |
[Preservation audit](../lea-register-validity-integration/AUDIT.md).

All 50 retained adapters freshly match 88,739 native/Rust cases. The measured
map contains 51 adapters/91,803 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
827 tests and debug/release builds pass. The benchmark measures complete
scenarios, including malformed JSON, parsing/serialization, setup,
observations and bridge costs. It establishes no direct metadata/LEA-method,
ARM execution or application speed claim; the measured numbers and verdict
are retained in bench.json. Scenario timing is 346.775 us native versus 38.467 us Rust (9.01x), with a ship verdict.

The initial 6,242 files retain their boundary through 6,235 unchanged files
and seven exact approved before-images. Cargo adds only the new verification
package; existing dependency entries and production manifests retain their
bytes. Historical verifiers retain their boundaries and are not resealed.

## Reproduction

```powershell
$validityPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$validityPythonRoot;$env:PATH"
python rust/lea-register-validity-unit/verify.py
```

Phases: workspace, retained, unit, bench, report. Keep compilation and
DLL-loaded phases separate. Historical mechanics are reused only in memory
under this checkpoint's preservation boundary. Stop after this completed
approved unit. No source activation or next unit has started. Load
rust-anything on continuation.
