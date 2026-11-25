# NOP execution and common IR lifecycle checkpoint

ADR-111 completes the approved ADR-110 NOP/common IR unit (2026-11-25),
claim `codex-ir-nop-2026-11-25` (done).

[Approved plan](../ir-nop-plan.md) |
[Primary-source research](../research/ir-nop-contracts.md) |
[Validation](../ir-nop-integration/validation.json) |
[Preservation](../ir-nop-integration/AUDIT.md) |
[Measured map](../ir-nop-integration/PORT_MAP.md).

The binding-free owning ArmContext now exposes process_nop and
build_nop_semantics over the live InstructionHandle, returning NopFault
NoFault=0 or UndefinedInstruction=3. Processing decodes with the actual CPU;
prepared execution uses its existing metadata. Architecture dispatch uses
the active CPU, accepting ARM32/Thumb NOP type 42, AArch64 NOP type 458
and explicit invalid type 0. The two unconfigured guards remain distinct.

Known non-NOP types return the approved diagnostic
`Context::build_nop_semantics(): Instruction type is outside the NOP migration unit.`
before common IR mutations, retaining earlier processing decode updates.
Fallible short InstructionHandle borrows use
`Instruction is already borrowed during NOP semantics.`; processing retains
the prior 16-byte opcode-buffer guard. These are the approved Rust migration
boundaries. HINT, scoped/block/nested execution and suspended alias mutation
are separate units.

Memory LEAs initialize with force=true before old instruction effects clear.
Each completed address/LEA publishes in order; a failure retains prior
operand work and old effects. Only a MemoryAccess working value is cloned,
with no whole Instruction or Context copy and no guard across callbacks.
Pre-IR clears expressions and five effect sets, then fills a zero label by
callback-enabled physical PC read. Other metadata and sticky taint survive.

NOP creates the canonical-width wrapping next-PC bitvector through the real
instruction-aware symbolic register factory. This retains simplification,
ID consumption, register ownership, physical writes, callbacks and expression
attachment, including the actual callback-created returned tail. PC taint
and that returned expression's taint clear. ARM32 physical writes mask and
clear bit 0 while an odd symbolic PC can remain odd; live Thumb transitions
affect subsequent decoding. There is no condition-flag read or path push.

Post-IR ORs expression taint into existing instruction taint, then applies
ONLY_ON_SYMBOLIZED before ONLY_ON_TAINTED. EffectSet::retain_nodes filters
each effect's own node while preserving key groups, identities and owners.
Expression roots are filtered independently through registry removal and
concretization; a symbolic replacement root can survive its concrete write
effect. Finish with existing AST garbage collection. Type-0 faults still
postprocess. Errors retain completed state and callback suppression without
rollback or unconditional later cleanup.

All 3,087 recorded cases match, including all 2,876 frozen planning inputs.
Gate passes 12/12; old/shadow/new/original-override each match all cases with
zero mismatches. Twenty-one binding-free tests, three bridge tests and 24
additional transport traps pass. The unchanged native matrix rechecks 2,780
complete source-derived compositions and ten further repeats (27,800 exact
comparisons), retaining 86,974 complete ordered rows and 113,372 explicit
Python assertions per pass.

Both native paths share decode, LEA, symbolic factory, CPU/AST primitives
and serializers. Python independently checks guard/structure/path absence
and bounded successful-state arithmetic, taint and cleanup. Callback-error
partial states, decoder/LEA payloads and graph serialization remain complete
native regression evidence. Coverage is selected, not Cartesian; no row is
masked. See the frozen [model review](../ir-nop-planning/MODEL-REVIEW.md).

All 57 retained adapters freshly match 109,808 native/Rust cases. The new
measured map contains 58 adapters/112,895 recorded cases, with unchanged
recording source pins. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 962 tests and debug/release builds pass. Cargo adds
only the verification package; production dependencies remain unchanged
and binding-free.

Isolated scenario timing is 255.013 us native versus 119.108 us Rust
(2.14x), including fixture setup, JSON, observations and bridge. This does
not establish direct API or application-speed improvement. Benchmark
verdict: Ship it: every function is faster in Rust, call included.

The 7,351-file dirty entry boundary retains 7,343 unchanged in-place files
and eight exact before-images. Recordings/generated bindings were sealed
before production edits. Original C++, dependency/source pins, frozen
planning, prior cases/bindings and historical verifier boundaries retain
bytes. No float tolerance, known difference, waiver or source activation
occurs. See the preservation audit for fingerprints and tooling boundaries.

```powershell
$nopPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$nopPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$nopPythonRoot/python.exe"
& "$nopPythonRoot/python.exe" rust/ir-nop-unit/verify.py
```

Phases are workspace, retained, unit, bench and report. Keep compilation
and DLL-loaded verification in separate processes. Ordinary reproduction
runs fresh build/diff/gate. Native/tool rebuilds need separately audited
artifacts; never reseal earlier receipts. Gate scans the catching adapter;
native core errors are also reached by frozen cases and direct tests.
Locked offline workspace checks validate the root Cargo.lock despite the
unit-local gate warning.

Stop at this completed approved unit. General ISA dispatch, HINT,
scoped/block/nested execution, arbitrary opcodes, active lifecycle/donor
replacement, suspended aliases, full graph/destructor lifetimes, allocator
exhaustion, solver and LLVM remain separate. No next-unit work has started;
whole-library migration is incomplete.
