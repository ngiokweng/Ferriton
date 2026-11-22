# Instruction / OperandWrapper implementation checkpoint

ADR-029 implements the approved ADR-028 plan in the single shared
`../ast-foundation-unit/src/port.rs`, also compiled by the existing binding-free
`ferriton-ast-foundation-core`. The generated `../instruction-unit` bridge is
a thin verification facade. No new registry dependency, second graph or
instruction execution engine is introduced.

`Instruction` provides scalar metadata accessors, 16-byte `opcode_buffer`,
independent full-u32 `size`, native formatting, operands/expressions, five
effect sets, undefined registers, queries, copy/assignment and clear. Short
opcode replacement retains its physical tail; next address wraps u64.
`OperandWrapper` retains an `OperandType` and all three architecture payloads,
with selected-tag queries/comparisons/formatting and tag-preserving setters.
Inactive memory payloads keep their LEA owners. Borrowed value getters and
explicit mutable getters/vector access provide the approved collection edits;
ordered effect keys cannot be mutated through the read-only entry views.

`EffectSet<T>` preserves native first-key ordering in `groups()`.
`EffectGroup<T>::members()` is an **unordered** collection of `EffectEntry<T>`:
the user accepted excluding native raw-pointer tie iteration from equivalence.
Membership, cardinality, null ASTs, first-inserted value snapshots, same-node
deduplication, native hash collisions and coarse removal remain exact. Groups
contain no extra operand representative that could retain a removed LEA owner.
The verification seam projects tied members using the frozen native seam's
label representation; only that verification feature uses stdlib Python repr.
The production core has no Python or JSON dependency.

Instruction copy owns independent containers and shares graph/expression
identity. Native copy's omitted Thumb is indeterminate: safe Rust `clone`
initializes it false, and the native fixture explicitly sets Thumb before any
comparison. `assign_from` and `clone_from` preserve destination Thumb. `clear`
retains architecture, Thumb and undefined registers. Strong ownership adds no
AST parent. Expression append writes instruction address/formatted disassembly
into the shared expression, accepts duplicate non-null handles, and rejects a
null handle atomically. Expression taint recomputation is sticky OR; explicit
false clears it. Symbolization queries current shared expression roots.

The new immutable corpus also covers expressions rooted in ARRAY/STORE. It
required completing the existing shared expression SMT formatter's native
array declaration/definition branch (`symbolicExpression.cpp:145-167`).
Expected outputs and all prior recordings remain unchanged.

## Verification

All nine gates pass **12/12**. The new unit matches **1,245/1,245** recordings;
the eight retained units match **13,201/13,201**, giving **14,446** exact cases.
The retained units are foundation, bitvector, transform, predicate, statement,
array, PathConstraint and numeric. The six new focused model tests cover
native quirks/errors, collision/removal behavior, inactive ownership,
expression writeback/taint, overlap queries and final-owner release.
Locked workspace tests pass **414** tests. All nine shadows pass
default/old/shadow/new/kill-switch, **45** mode runs with zero mismatches.

The bridge-inclusive observation benchmark measured **163,314.54 ns** per
native adapter call and **157,416.22 ns** per Rust call, **1.04x** (unrounded
values in `bench.json`). This is recorded observation throughput, not direct
native-getter timing or ARM instruction-execution speed.

Native recordings precede Rust changes. All 1,003 planned scenarios cover
22,568 operations/run, all 512 widths, all 55 AST kinds in three representations
and the two reachable Instruction throw sites. Four absent-root expression
getter errors are also observed. Nine invalid-tag throw sites are unreachable
through valid public construction; no tags are forged. The bridge sees native
per-operation exceptions as data, so its Python-source error scanner reports
no raises; the separate native audit checks the exact errors and atomicity.
Nine unchanged original `test_instruction.py` method bodies use the explicitly
substituted data fixture; x86 `setUp`, processing and full-suite execution are
not claimed. The original checkout and native DLL/source/header fingerprints
remain pinned. Existing source/configuration, wrapper, recording and historical
evidence preservation is audited against `baseline.json` / `before.zip`.

`validation.json` records the final workspace, shadow, original-method and
standalone consumer results. The consumer is a separate workspace using the
pure typed cores. Four tests cover buffer/metadata/errors, all 512 widths and
shared roots, expression writeback/taint/queries, inactive LEA and retained
getter ownership. Its release executable runs from an empty directory and
releases six independently constructed 20,000-deep mixed arithmetic/reference
graphs on a 256 KiB thread stack: effect drop, clear, assignment, inactive
operand drop, expression-vector drop and final retained-expression drop.
It drains only unowned native context depth anchors through `garbage`.

## Reproduction

Build the pinned native oracle as documented in
`../instruction-planning/README.md`, then run from the Ferriton root:

```powershell
python rust/instruction-integration/verify.py --checks all
```

`--checks new`, `--checks retained` and `--checks cargo` select those phases;
`--checks-only` postpones the final audit. The default command audits saved
reports, repeats the native corpus, checks retained native cases and runs the
empty-directory release consumer. The fingerprinted source-built sibling
`rust-anything/target/debug/rust-anything.exe` honors existing `size_sources`;
earlier source configurations are unchanged and every gate is required.
The new facade's native inventory includes Instruction and OperandWrapper.
The foundation gate measures the actual shared implementation; the small
facade gates measure their delegation functions. Gates print their package
lockfile advisory; root `Cargo.lock` is authoritative, retains all existing
package records and is exercised by locked workspace checks.

The pre-implementation archive retains **915** artifacts; `production.diff`
shows the shared-source changes. No tolerance or known-diff waiver is used.
The accepted finite, acyclic, native-defined domain and Windows target remain
in force, including the explicitly accepted copy/tie-order boundaries.
PathManager/symbolic state, taint engines, Context/callbacks, IR/ARM execution,
solver/LLVM and unified library cutover remain subsequent units. Stop at this
one-unit implementation checkpoint.
