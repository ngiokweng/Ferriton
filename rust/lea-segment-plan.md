# LEA segment arithmetic: proposed next Rust unit

ADR-094, claim `codex-lea-segment-plan-2026-11-24`, prepares one implementation
unit after completed ADR-093. The user's continuation starts this planning
checkpoint. Approval of the concrete implementation below is still required
by rust-anything's plan checkpoint. No production Rust or new bridge has
been changed by this plan.

[Primary-source contracts](research/lea-segment-contracts.md) |
[Native observations](lea-segment-planning/observations.jsonl) |
[Validation](lea-segment-planning/validation.json) |
[Measured retained map](lea-segment-planning/PORT_MAP.md).

## Proposed behavior

Extend the existing shared LEA builder in
`ast-foundation-unit/src/port.rs:1850` with the optional valid-segment stage
from pinned `symbolicEngine.cpp:1293-1299`. After base/index/scale/displacement
construction, add the current segment register AST to the working LEA,
sign-extended by the native unsigned-32-bit width difference. Reuse existing
register readers, bitvector factories and the SX implementation; add no
production dependency or unsafe code.

Segment validity must come from the current CPU's declared register IDs.
Both INVALID and real foreign-architecture segment IDs are skipped. Ordinary
ARM registers are accepted as segments when explicitly supplied. This does
not make ARM decoders emit segment operands. Supply an explicit validity
input to the shared reader-based builder, with its registry and Context
callers determining validity without dispatching a concrete read. Preserve
the existing base/index validity boundary rather than expanding this unit
to arbitrary foreign or mutated base/index metadata.

Preserve these observable rules:

- Construction stages read base, index, then segment; PC-relative input skips
  the base read. Reusing a register in multiple fields can read it repeatedly.
  Each read dispatches its existing callback before selecting the current
  physical/symbolic value and applying operand decoration.
- A wider segment sign-extends the working LEA. A narrower segment wraps the
  unsigned subtraction, and SX result-width addition wraps back to segment
  width. Preserve the large SX integer child, text and hash as well as the
  truncated value. Equal widths use the existing zero-count SX shortcut.
- Publish the replacement LEA only after every read and AST factory succeeds.
  Update the numeric address only when it is zero or engine `force=true`,
  using the final value's low 64 bits. Context continues to ignore its force
  argument and invokes the engine default `true`.
- Callback mutations remain committed on failure. A throwing register read
  retains register-kind suppression; refresh failure also retains active
  memory-read suppression. Retry must retain the existing dispatch rules.
  Automatic refresh still runs after each successful memory callback.
- One-to-seven-bit memory operands skip construction, reads and publication.
  Symbolic leaves can change retained old LEA evaluations without updating
  the operand's stored numeric address. Concretization affects rebuilt roots
  without silently rewriting retained old roots.

The two C++ arguments of the final `bvadd` do not create a portable guarantee
about private factory evaluation order. The recorded observable read stages
and errors are the required order. Implicit instruction input publication
has its separate segment/base/index sequence; leave that sequence intact.

## Characterization and dependency order

The native observer links to the unchanged Triton build at commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Its 2,232 scenarios repeat ten
times: 22,320 repeated comparisons and 23,340 complete observation rows per
pass. The independent source-derived numeric model checks 183,328 fields per
pass: all event/status rows and the first sixteen fields of each nineteen-
field state row. The last three state fields, SMT text/hash/depth, are exact
unprojected native regression observations; the model does not independently
reimplement their algorithms. Future Rust diff must compare every field.

Six valid JSON variants and 124 invalid requests freeze 2,362 future bridge
inputs. They retain duplicate/escaped keys, overwritten nonfinite tokens,
strict bool/int distinctions and malformed schema cases. No tolerance,
normalization or known-difference waiver is proposed.

The finite matrix covers both ARM targets, Context/engine force overloads,
one/two memory-read refresh hooks, equal/wider/narrower segment widths,
positive/negative working values, PC-relative/subtraction combinations,
zero/nonzero/max addresses, alias segments, INVALID/foreign segments, a
shifted segment and one valid extension that causes an addition-width error.
It includes concrete/symbolic roots, live variable updates, concretization,
failures at base/index/segment reads, committed mutations and sticky retry.
The observer explicitly retains one variable node, so its variable survives
register concretization. This finite fixture anchor is not a claim about
unanchored variables or complete engine/graph lifetime behavior.

`rust-anything analyze` selects `lea_segment.py` as `start_here`: one adapter
package, wave 0, PyO3 bridge, ready with readiness 87. Implement that single
unit first, then integrate its shared-builder behavior into the already
existing plain-registry/owning/scoped paths. The adapter has no keep/blocked
units and no external dependency with `none` or `unknown` crate fit. This
analysis describes the verification seam, not the whole C++ library.

Analyzer risks at `adapter/lea_segment.py:26,29,31,32` were inspected. Its set
is used only for schema membership; `.index` resolves a fixed architecture
tuple rather than a string offset; exact Python int checks exclude bool and
float before unsigned conversion. No regex or text indexing is involved.
Use existing verification-only PyO3/stdlib JSON transport. Production must
remain binding-free and must not call the observer, adapter or numeric model.

Donor CPU copying needs a distinct callback-routing/ownership design. Active
reset/reselection still needs its explicit suspended-owner policy. BasicBlock
simplification executes instructions and uses donor CPU copying; it is not
an independent next leaf. Solver/LLVM capability choices remain deferred.
UI/unrelated original tooling stay outside the accepted ARM library slice.

## Implementation after approval

1. Create a new reference from the frozen adapter, changing only the relative
   DLL location. Analyze/bridge one unit and record all 2,362 frozen inputs
   plus generated edge cases before production edits. Require exact agreement
   with every frozen complete native observation. Capture test calls if tests
   have since been added; the current adapter has no original test suite.
2. Add the valid-segment stage and explicit validity input to the shared
   builder, adapt its existing callers, and update concise public API docs.
   Use `wrapping_sub` and the existing SX factory. Keep no-segment algorithms,
   callback storage/traversal/suppression, lifecycle and dependencies intact.
3. Write the verification implementation in generated `src/port.rs` only;
   refresh bindings if signatures change. Query actual Rust node/state values,
   representation/hash/depth and identities. Do not synthesize AST fields
   from fixture parameters or change recordings to fit a mismatch.
4. Add binding-free tests for direct registry, owning and scoped calls,
   callback-enabled automatic refresh, foreign/INVALID skips, unsigned wrap,
   signed widening, the decorated-width error, all no-op widths and retained
   symbolic roots. Check errors, committed mutations and retry order. Broader
   metadata validity, mode/decoration combinations and lifecycle are separate.
5. Build, require exact diff, benchmark with scenario/transport costs stated,
   generate/replay four shadow modes, and pass the source-aware gate. Rebuild
   and replay all 49 retained adapters and run locked offline workspace checks.
   Produce a separate measured map and preservation receipt, then stop after
   this one implementation checkpoint. Source activation is not proposed.

## Preservation and reproduction

The initial dirty boundary contains 5,967 files. Its exact three documentation
before-images are archived; the other 5,964 files must retain their bytes.
Production Rust, Cargo manifests/lockfile, all prior recordings/generated
files and historical evidence remain unchanged. Older verifiers retain
their own boundaries and are not resealed. The observer builds separately
against the pinned native library; its source/DLL hashes are recorded.

The retained map contains 49 adapters/86,166 cases. The checkpoint verifier
requires fresh native/Rust replay of those cases, workspace fmt, locked
offline all-target check, warnings-denied Clippy, 802 tests and release
build. This planning checkpoint claims no new Rust diff/gate/benchmark,
bridge, shadow or activation. Whole-library migration remains incomplete.

```powershell
$segmentPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$segmentPythonRoot;$env:PATH"
python rust/lea-segment-planning/build.py
python rust/lea-segment-planning/verify.py
```

Phases: native, workspace, retained, map, report. Keep compilation and
DLL-loaded replay in separate processes. Stop for approval of this concrete
single unit before bridge generation, recording or production edits.
Load rust-anything next.
