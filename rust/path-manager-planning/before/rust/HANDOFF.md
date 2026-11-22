# Handoff

ADR-029 and claim `codex-instruction-2026-11-21` complete the approved
Instruction/OperandWrapper implementation (2026-11-22). No claim remains active.
Stop at this one-unit checkpoint and await the user's next continuation.
Load the rust-anything skill and its whole-app.md next.

Read [MAP.md](MAP.md), ADR-029 in [DECISIONS.md](DECISIONS.md),
[the checkpoint](instruction-integration/README.md),
[validation](instruction-integration/validation.json),
[contract research](research/instruction-contracts.md) and [PORT_MAP.md](PORT_MAP.md).
The native [plan](instruction-plan.md) and [planning evidence](instruction-planning/README.md)
are unchanged historical prerequisites; implementation was explicitly approved.

The production model is the existing `ast-foundation-unit/src/port.rs`, also
compiled by the binding-free core. It now adds Instruction, OperandWrapper /
OperandType and EffectSet / EffectGroup / EffectEntry to the one shared graph.
The generated `instruction-unit` is a thin verification facade. No registry
dependency, second graph or original execution fallback was added to the core.
The new corpus also required completing the native array-expression SMT format
branch; no expected output or prior recording changed.

Evidence: 1,245/1,245 new cases and 13,201/13,201 retained cases; nine gates
12/12; 45 shadow mode runs with zero mismatches; locked workspace checks with
414 tests; standalone pure consumer with four tests and six 20,000-deep graph
release paths on a 256 KiB stack from an empty directory. Nine original methods
run twice against both backends with the documented replacement data fixture;
27 malformed transports reject identically. Native scenarios repeat ten times
and all 9,792 retained AST/path cases match the extended seam. Benchmark is
1.04x for bridge-inclusive observation throughput, not instruction execution.
The measured map has sixteen exact ports, none stale or unported; this only
counts observation adapters. The pinned original checkout remains clean.

Preserve the accepted API boundaries: first-key effect-group order is exact,
within-group native raw-pointer order is excluded and members are unordered.
Membership, first snapshots, null nodes, identity/dedup, real collisions and
coarse removal are exact. Native copied Thumb is indeterminate: safe clone
initializes false and native comparisons explicitly initialize it. Assignment
preserves destination Thumb; clear retains architecture/Thumb/undefined regs.
Inactive operand memory retains its LEA; copied containers own separate values
and shared AST/expression handles; expression writeback, sticky taint and live
symbolization follow native behavior. All ownership adds no AST parent edge.

`instruction-integration/before.zip` / baseline retain 915 prior artifacts.
Only documented shared source, one local facade workspace/lock entry, index
files and the tool-owned foundation diff history changed. Existing recordings,
generated bindings, native seams and historical reports remain exact. Use the
fingerprinted source-built `../rust-anything/target/debug/rust-anything.exe`,
which honors existing native size_sources; never waive or alter old gate inputs.
`python rust/instruction-integration/verify.py --checks all` reproduces the
checkpoint; default audits saved reports and repeats native/consumer checks.

The next separate planning unit is PathManager/symbolic state. Taint engines,
Context/callbacks, IR/ARM execution, solver/LLVM and unified-library cutover
remain open; do not imply completed ARM processing from this data/effect unit.
