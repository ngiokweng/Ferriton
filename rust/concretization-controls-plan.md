# Context register and all-state concretization controls

Claim `codex-concretization-controls-plan-2026-11-24` prepares ADR-080 after
the completed ADR-079 memory concretization unit. This is a concrete native
plan; bridge generation and production implementation require approval of
this single unit.

## Proposed unit and order

1. Correct `ArmContext::concretize_register` to check the symbolic engine
   before accessing configured state. Its existing scoped counterpart shares
   that behavior. Preserve valid-parent selection and invalid-parent no-op.
2. Expose `concretize_all_registers` and `concretize_all_memory` on ArmContext,
   returning `Result<(), String>`, with the same symbolic-engine check.
   Delegate to the existing callback-free registry operations.
3. Expose both methods on scoped CallbackContext by delegation. Preserve
   outer callback suppression, nested committed state and weak ownership.

No new production crate or dependency is required. The automatic register-write
tail already clears its parent only after a successful CPU write; preserve
its architecture-first check and current implementation. All-memory must
directly clear array, byte owners and aligned cache. Do not implement it
with a byte loop or the callback-aware per-byte concretizer.

The [rust-anything analysis](concretization-controls-planning/analysis.json)
has one package, `adapter`, with one wave-0 PyO3 unit,
`concretization_controls.py`, the sole `start_here` candidate. There are no
kept/blocked adapter units or missing/unknown dependency fits. This describes
the verification transport; ARM execution and the overall library lift remain
open. The production operations reuse already verified Rust cores.

Before implementation, read the [primary-source contracts](research/concretization-controls-contracts.md)
and analysis risk sites `adapter/concretization_controls.py:30,32,34,38,44`
inside the planning directory. The flagged string operations are tuple lookup
and selector-list slicing, not UTF-16 indexing. Compare decoded key sets
without key-order dependence; retain exact row order. Preserve escaped and
duplicate decoded keys with Python's last-value rule, strict integer flags
(reject booleans/floats), malformed JSON and exact transport rejection.
There are no regex/application-text patterns in the adapter.

## Frozen native evidence

The [native observer/model results](concretization-controls-planning/native-results.json)
cover 2,163 scenarios, each with a baseline and ten deterministic comparisons:
21,630 comparison calls. The independently derived finite model checks all
25,203 complete rows and 246,966 object fields per pass. Four valid JSON
variants and 70 malformed requests produce 2,237 frozen future bridge inputs.
Public ARM enum IDs reuse retained ADR-010 metadata.

Coverage includes both ARM targets; parent/alias, other-register and flag
selection; default-invalid and foreign parents; AArch64 vector alias and
immutable zero register; bitvector/aligned/array/combined storage; repeated
clears; symbolic-engine errors on all three unconfigured APIs; copied expression
handles and reference ASTs; retention release; expression/variable memberships;
physical state, modes, taint and counters; direct and GET/SET/symbolic callback
entry; errors after committed controls and sticky concrete suppression retries.
ARM32's `alias`, `vector` and `zero` fixture selectors deliberately resolve
ordinary r0/r1 controls, without claiming those AArch64 register forms exist
on ARM32. Foreign parents are valid metadata from the other real architecture.

The matrix's automatic write witness uses a valid r1 write with callbacks
enabled. Disabled callbacks, oversized input, CPU rejection and nested
symbolization are not newly measured here. Retention witnesses do not newly
measure instruction/path roots or variable-only owners. Paths are not sampled
by this fixture; their preservation is source-derived. Finite complete-row
witnesses do not establish complete public API/application equivalence or
distinguish equivalent owners in unobserved intervals.

## Implementation and proof after approval

1. Copy the frozen adapter into a new reference, changing only its DLL path.
   Analyze/bridge this one unit; record all 2,237 inputs before production
   edits. Preserve this observer, model, observations and source pins.
2. Add only the Context/scoped wrappers and explicit guard correction, with
   concise public docstrings. Leave registry algorithms and the concrete
   register-write sequence intact. No engine replacement or source activation.
3. Add binding-free tests for direct/scoped calls, unconfigured precedence,
   invalid/default/foreign parents, aliases, domain isolation, repeated clears,
   no callbacks/allocations, counters, retained references and error prefixes.
   Replay every frozen row through production APIs. If additional lifetime
   claims need instruction/path roots, add source-pinned native witnesses
   before making those claims. Do not expand the current finite claim silently.
4. Require exact build/diff, bridge-inclusive benchmark, four shadow modes
   and every source-aware gate check. Rebuild/replay all 42 retained adapters,
   run locked offline workspace checks and update the measured adapter map.
   Report timing as fixture/transport cost, without an application-speed claim.
5. Stop after this approved unit passes; obtain the next unit's go-ahead.

Callback-list/mode/Context lifecycle mutation, CPU-state replacement,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver
and LLVM remain separate. Prior native allocation, ID-wraparound, unsupported
metadata/private-state, invalidated-reference, cyclic-graph and unbounded
recursion exclusions remain. Rust borrow-conflict errors retain their existing
boundary. No behavior waiver or float tolerance change is proposed.

## Preservation and reproduction

The initial 4,682-file dirty boundary is archived: 4,679 files remain in place,
and MAP/HANDOFF/DECISIONS have exact before-images. Production Rust, Cargo,
frozen plans, recordings, generated bindings, source locks and historical
reports remain unchanged. All 39 source-lock entries, 51 researched native
source fingerprints, pinned checkout, dependency DLLs and the retained
source-aware gate executable are checked. New evidence rejects byte changes
on rerun; historical reports keep their original preservation boundaries.

Workspace fmt, locked offline all-target check, warnings-denied Clippy,
732 tests and release compilation pass. The [measured map](concretization-controls-planning/PORT_MAP.md)
contains 42 retained adapters and 67,114 cases with unchanged recording
source pins. Fresh retained native/Rust replay is recorded in
[retained-results.json](concretization-controls-planning/retained-results.json).
The final [validation receipt](concretization-controls-planning/validation.json)
seals the evidence and documentation. No new Rust diff/gate, benchmark,
bridge or source activation is claimed at this planning checkpoint.

Use separate processes for native compilation and DLL-loaded validation:

```powershell
python rust/concretization-controls-planning/build.py
$controlsPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$controlsPythonRoot;$env:PATH"
python rust/concretization-controls-planning/verify.py
```

Phases: `native`, `workspace`, `retained`, `map`, `report`. The verifier reuses
retained replay mechanics through an in-memory copy with this checkpoint's
output root and preservation boundary; no historical verifier is edited.
Stop for approval of this concrete unit before generating its bridge or
implementing production changes.
