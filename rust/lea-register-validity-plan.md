# LEA base/index CPU validity: proposed next Rust unit

ADR-096, claim `codex-lea-register-validity-plan-2026-11-24`, prepares one
implementation unit after completed ADR-095. The user's continuation starts
this planning checkpoint. The rust-anything plan checkpoint requires approval
of the concrete implementation below before bridge, recording or production
edits. This checkpoint changes no production Rust or existing bridge.

[Primary-source contracts](research/lea-register-validity-contracts.md) |
[Native observations](lea-register-validity-planning/observations.jsonl) |
[Validation](lea-register-validity-planning/validation.json) |
[Measured retained map](lea-register-validity-planning/PORT_MAP.md).

## Proposed behavior and API

Correct the existing shared LEA builder's base/index validity decisions in
`ast-foundation-unit/src/port.rs:1852`. Native
`symbolicEngine.cpp:1269-1286` checks the current CPU's register IDs; Rust
currently checks only whether each ID differs from `INVALID`. A canonical
register from the other ARM target can consequently choose the wrong width
and enter a reader that native never calls.

Supply current-CPU base/index validity along with the existing segment
validity. Use a small documented `LeaRegisterValidity` value with named
`base`, `index` and `segment` fields, replacing the reader helper's single
`segment_valid` parameter. Both the plain-registry caller and owning Context
caller compute those fields with existing CPU metadata lookup, without
concrete reads. This avoids an eight-argument helper or a lint exception.
The existing shared-source core exports the type without a new dependency.
The helper's direct external callers must adapt to the new parameter;
ordinary registry/Context/scoped entry-point signatures remain unchanged.

Use base/index validity for both width selection and whether to read a
register. Preserve these observable rules:

- Width priority is CPU-valid base, CPU-valid index, displacement, then the
  native GPR fallback. A foreign ID contributes neither width nor a read.
- Nonzero PC-relative input replaces the base value but retains the width
  priority, including a valid base's stored width. Invalid fields contribute
  actual zero AST nodes through the existing factories.
- The invalid index's subtraction property still selects subtraction of
  zero. Preserve its AST structure, multiplication by scale and displacement
  addition; do not simplify these in glue.
- A default displacement is one bit wide. With both fields absent/foreign,
  default-displacement arithmetic uses that width. This canonical fixture
  does not measure the source's zero-width-displacement/GPR fallback.
- Valid reads retain base/index/segment stages, current symbolic ownership,
  decoration, error order and callback behavior. Foreign fields skip the
  entire decorated reader. Existing segment arithmetic and unsigned SX wrap
  remain intact after working-width selection.
- Publish only after successful construction. Preserve engine force=false,
  Context's ignored force argument, low-64-bit addresses, committed callback
  mutations, retained old symbolic roots and sticky failure/retry behavior.
- One-to-seven-bit memory operands still return without construction or
  reads. Automatic memory refresh retains its existing callback sequence.

Validity is an ID-membership rule, not validation of arbitrary mutated
register ranges, parents or decorations. This unit introduces no new
metadata validator, production dependency, unsafe code or lifecycle policy.

## Characterization and port order

The observer links to the unchanged native build at Triton commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Its 2,724 finite scenarios repeat
ten times, giving 27,240 deterministic comparisons. Each pass retains
25,054 complete ordered rows. A separate source-derived numeric model
checks 212,482 fields: every event/status row and the first sixteen fields
of each nineteen-field state row. SMT text/hash/depth remain complete,
unprojected native regression observations outside that independent model.
The eventual Rust diff must compare all fields.

Six valid JSON variants and 123 malformed requests freeze 2,853 future
bridge inputs. Cases include strict bool/int distinctions, duplicate and
escaped keys, overwritten nonfinite values and schema errors. No tolerance,
normalization or known-difference waiver is proposed.

| Shape | Canonical base/index fixture |
| --- | --- |
| 11 / 12 / 13 | Foreign base / foreign index / both foreign |
| 14 / 15 | Foreign base with absent index / absent base with foreign index |
| 16 | Both absent, default one-bit displacement |
| 17 / 18 | Foreign base with valid narrow index / valid narrow base with foreign index |
| 19 | Both foreign, one-to-seven-bit memory no-op |
| 20 / 21 / 22 | Foreign base / index / both, with a valid segment |
| 23 / 24 | Foreign base with optionally symbolic index / optionally symbolic base with foreign index |

Both targets exercise Context and engine force overloads, zero/nonzero/max
stored addresses, signed-looking/wrapping values, PC-relative input, index
subtraction, failures at applicable valid read stages and one/two memory
callback refreshes. AArch64 narrow controls use real W registers; ARM32
uses its ordinary register width. Selected segment cases cover a changed
working width and a symbolic segment. Symbolic cases retain an explicit
variable-node anchor; later variable updates and retained LEA evaluations
do not establish unanchored or complete engine/graph lifetime behavior.
Snapshot reads are guarded by CPU validity; an invalid field's physical
snapshot is the fixture's explicit zero sentinel, never a foreign CPU read.

`rust-anything analyze` selects `lea_register_validity.py` as `start_here`:
one adapter package, wave 0, ready/readiness 87, PyO3. It has no keep/blocked
unit or external dependency with none/unknown fit. This describes the
verification seam rather than analyzing the entire C++ library. Its risks
at adapter lines 26, 29, 31 and 32 have been inspected: set use is schema
membership, `.index` selects a fixed architecture tuple, and exact integer
checks reject bool/float before unsigned conversion. There is no regex or
text-offset conversion. Use existing verification-only PyO3 and stdlib JSON;
production remains binding-free and must never call this adapter or model.

## Implementation after approval

1. Create a new reference from the frozen adapter, changing only its relative
   DLL location. Analyze/bridge this one unit and record all 2,853 frozen
   inputs plus generated edge cases before production edits. Require exact
   equality to every frozen complete observation. Capture original tests if
   any are added; this adapter currently has no original test suite.
2. Add the documented validity value, update the shared builder and both
   existing callers, and adjust concise public docs. Reuse CPU metadata
   lookup, register readers and AST factories. Preserve existing callbacks,
   segments, force, symbolic ownership, publication and production manifests.
3. Implement the verification adapter only in generated `src/port.rs`;
   refresh bindings after signature changes. Query actual Rust ASTs, values,
   identities, text/hash/depth and state. Never synthesize skipped-field ASTs
   or change the recordings to accommodate a mismatch.
4. Add binding-free registry, owning and scoped tests for foreign/absent
   fields, narrow index/base width priority, PC-relative reads, default
   displacement, subtraction structure, segments, symbolic roots, force,
   all seven subbyte widths and callback failure/retry/refresh order. Keep
   existing valid metadata and decorated-width error behavior covered.
5. Build, require exact diff, benchmark with scenario and bridge costs
   stated, replay four shadow modes and pass the source-aware gate. Rebuild
   and replay all 50 retained adapters and run locked offline workspace
   checks. Produce a separate measured map and preservation receipt, then
   stop after this single implementation checkpoint. No source activation
   is proposed.

Donor CPU routing and active reset/reselection still require their separate
ownership designs. BasicBlock simplification also needs execution semantics.
Arbitrary metadata, all decoration/mode combinations, zero-width displacement,
ARM instruction execution/IR, solver and LLVM remain separate. The whole
library migration remains incomplete.

## Preservation and reproduction

All 6,159 initial files retain their boundary: 6,156 stay in place and three
documentation files have exact before-images. Production Rust, Cargo,
recordings, generated files, source locks, prior planning/implementation
evidence and historical verifiers retain their bytes and proof boundaries.
Selected native/dependency DLLs and the source-aware gate tool are checked.
Historical verifiers are not resealed.

All 50 retained adapters freshly match 88,739 native/Rust cases, with
unchanged recording source pins. Workspace fmt, locked offline all-target
check, warnings-denied Clippy, 815 tests and debug/release builds pass.
This is native planning; no new Rust bridge, diff, gate, benchmark, shadow
or activation is claimed.

```powershell
$validityPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$validityPythonRoot;$env:PATH"
python rust/lea-register-validity-planning/build.py
python rust/lea-register-validity-planning/verify.py
```

Phases: native, workspace, retained, map, report. Keep compilation separate
from DLL-loaded replay. Stop for approval of this concrete single-unit plan
before bridge generation, recording or production edits. Load rust-anything
on continuation.
