# NOP execution and common IR lifecycle plan

Planning checkpoint: ADR-110 (2026-11-25), after the completed ADR-109
mutable-filter memory disassembly unit. Claim
`codex-ir-nop-plan-2026-11-25` is complete for planning only.

[Primary-source contracts](research/ir-nop-contracts.md) |
[Native evidence](ir-nop-planning/native-results.json) |
[Model boundary](ir-nop-planning/MODEL-REVIEW.md) |
[Validation](ir-nop-planning/validation.json) |
[Preservation](ir-nop-planning/AUDIT.md).

## One proposed implementation unit

Implement the first execution slice in the approved semantics plan's wave 4/5:
ARM32, Thumb and AArch64 NOP, together with the real common IR lifecycle it
requires. Reuse the existing binding-free Context, CPU, AST, symbolic, taint
and modes implementations. Do not reduce NOP to a concrete PC increment.

Propose these owner entry points in `ferriton-arm-context-core`:

```rust
pub enum NopFault { NoFault = 0, UndefinedInstruction = 3 }

pub fn process_nop(
    &mut self, instruction: &InstructionHandle,
) -> Result<NopFault, String>;

pub fn build_nop_semantics(
    &mut self, instruction: &InstructionHandle,
) -> Result<NopFault, String>;
```

`process_nop` checks architecture and decodes the live instruction with the
actual CPU before executing the bounded IR dispatch. `build_nop_semantics`
checks IR availability and operates on prepared metadata without decoding.
Preserve their distinct native unconfigured errors. Keep zero/default/max
prepared sizes valid; processing retains ADR-099's safe 16-byte buffer guard.
Use the Context architecture for dispatch, even when stored instruction
architecture metadata differs.

The accepted prepared dispatch domain is that architecture's NOP and the
explicit native invalid instruction type 0. Return native `NO_FAULT=0` or
`FAULT_UD=3` respectively. NOP means ARM32 `ID_INS_NOP` or AArch64
`ID_INS_NOP`; ARM32 `ID_INS_HINT` shares the native helper but remains outside
this first unit's characterized domain.

Propose the explicit Rust diagnostic
`Context::build_nop_semantics(): Instruction type is outside the NOP migration unit.`
for every other type. Check it after entry validation and, for processing,
after decoding, but before common IR LEA/clearing. Decoding mutations survive
that rejection. This is an incomplete-migration API boundary, not a native
fault, native non-NOP behavior claim, or a general `processing` implementation.
This diagnostic and timing require approval with this concrete plan.

Use short-lived, fallible InstructionHandle borrows. A borrowed-handle
conflict returns `Instruction is already borrowed during NOP semantics.`;
earlier mutations remain. Do not hold CPU/registry/instruction guards across
registered callbacks, clone whole Instructions to get around borrowing, or
copy a Context. Share/refactor the existing decoder stages as necessary to
retain native decoder selection and partial updates. This is a proposed safe
Rust borrowing boundary; suspended-instruction alias mutation has no native
equivalence claim here. CallbackContext NOP delegates, recursively nested
execution and block processing are separate units.

## Required behavior

Initialize each memory operand LEA in order with force=true before clearing
old effects. A LEA error retains earlier operand work and all old effects.
Pre-IR clears only instruction expressions and the five effect sets, then
fills a zero instruction address with a callback-enabled physical PC read.
Do not clear operands, undefined registers, condition-taken, taint or other
metadata. Processing has the decoder's earlier zero-address read; when it
returns zero, pre-IR reads again.

NOP constructs a bitvector of wrapping `address + size` at the canonical
PC width and calls the existing instruction-aware symbolic register factory
with comment `Program Counter`. This preserves simplification callbacks,
ID consumption, symbolic owner publication, concrete write callbacks and
instruction effect/expression attachment order. Clear PC taint and set the
factory's actual returned expression taint to false. The returned expression
can be a callback-created tail. NOP does not read its condition flags or
push a path constraint.

ARM32 physical writes mask to 32 bits and clear bit 0, switching ARM to
Thumb on an odd value without implicitly switching back. Its PC expression
may retain an odd value different from the physical PC. Subsequent process
fixtures choose NOP bytes from the actual live mode. Prepared size 0/max and
u64 label wrap affect arithmetic without causing opcode reads.

Post-IR first ORs expression taint into existing instruction taint. Old true
taint is sticky. `ONLY_ON_SYMBOLIZED` takes precedence: remove concrete LEAs,
filter each effect set by its own node's symbolization, and remove concrete
instruction expressions through the registry. A symbolic replacement root
can survive even though the original concrete write-effect node is removed.
Otherwise `ONLY_ON_TAINTED` clears LEAs/effects/expressions only when final
instruction taint is false. Finish with existing AST garbage collection.
Native type-0 `FAULT_UD` still runs post-IR. Exceptions do not run remaining
stages or roll back state; write/simplify failures retain their distinct ID,
owner, physical-PC, attachment and callback-suppression consequences.

## Evidence and dependency fit

The native public entry and a separately written source-derived IR/NOP
decomposition have identical complete output for all 2,780 finite scenarios.
There are 852 each for ARM32, Thumb and AArch64, plus 224 unconfigured cases.
Ten additional runs per scenario yield 27,800 exact comparisons. One pass
retains 86,974 complete ordered rows and checks 113,372 explicit Python
invariants. Five equivalent JSON transports and 91 invalid requests freeze
2,876 future bridge inputs and their outputs.

Selected coverage includes both entries and prepared type 0; all eight
subsets of ONLY_ON_SYMBOLIZED, ONLY_ON_TAINTED and PC_TRACKING_SYMBOLIC;
all eight combinations of old symbolic PC, tainted PC and tainted
instruction; five address/initial-PC choices; eight callback behaviors;
concrete/symbolic synthetic LEA operands; zero/max/odd prepared sizes;
mismatched stored architecture; undecodable/empty processing; two attempts
on the same Context and Instruction; retained expression handles; and
read, write and simplify failures followed by retry. This is selected
coverage, not a full Cartesian product.

The composition shares native decode, LEA, expression factory, CPU/AST
primitives and serialization with the direct path. Python independently
checks guards, structure and path absence on every attempt, and bounded
successful-state arithmetic/taint/cleanup invariants. Callback-error partial
states, decoder/LEA payloads and graph serialization remain native regression
evidence. No defined row is masked. See MODEL-REVIEW for exact limitations.

Analyzer `start_here` is `ir_nop.py`: package `adapter`, wave 0, PyO3, ready,
readiness 87, priority 65. Its four risk sites at lines 28/30/32/33 were read:
strict JSON key/type validation, tuple lookup and exception handling. They
are not UTF-16 text offsets or observable hash-order output. Preserve
bool/float rejection, duplicate-key behavior and the finite request domain.
There are no keep/blocked/external-dependency entries in this adapter seam;
the analyzer does not enumerate C++ execution coverage.

Production needs no new external crate. Existing verified cores/std provide
the required primitives; add a minimal EffectSet node-retention helper in
the existing implementation instead of copying the IR effects into a new
container. Keep node identities, group order and owners. Capstone remains a
partial fit (Rust 5.0.6/native 5.0.7), requiring bounded exact replay.
Application-specific IR has no drop-in replacement; this is direct source
migration on the accepted engines. Solver/LLVM remain unresolved and separate.

## Implementation acceptance sequence

After approval, claim only this implementation unit. Preserve its dirty
entry boundary. Bridge the dedicated adapter, then record all 2,876 frozen
requests with isolated Python 3.14.6 before production edits. Seal generated
bindings, cases and recording pins. No float tolerance, known difference,
waiver or original-source activation is proposed.

Add meaningful binding-free tests for both guards; real PC symbolic
publication/untaint; sticky instruction taint; prepared zero/max/odd sizes;
wrap and physical versus symbolic PC; type-0 postprocessing; no automatic
non-NOP success; decoder buffer safety; LEA failure before old-effect clear;
node/root cleanup distinction and mode precedence; callback errors, ID
gaps, partial owner/write/attachment state and sticky-suppression retries;
and handle borrowing boundaries. Test EffectSet retention with distinct
node identities and shared graph owners. Native copied Thumb remains
unobserved; these entry points operate on initialized live Instructions.

Run build, exact diff including all frozen inputs, bridge-inclusive bench,
four shadow modes and gate. Run relevant retained diffs and workspace fmt,
locked offline all-target check, warnings-denied Clippy, tests and both
build profiles. Report fixture timing as fixture timing, including JSON,
observations and bridge; it does not establish application speed. Preserve
original C++, dependency pins, old cases/bindings and historical verifiers.
Update glossary/map/handoff and stop after this one approved unit.

General ISA dispatch, HINT, block/scoped/nested execution, arbitrary opcode
equivalence, active lifecycle/donor replacement, same suspended-instruction
alias mutation, full graph/destructor lifetimes, allocator exhaustion,
solver and LLVM remain later work. Whole-library migration is incomplete.

## Preservation and reproduction

All 7,325 pre-existing nonignored files are preserved as 7,322 unchanged
in-place files and three exact tracking-document before-images. Fresh
retained map-pin checks keep 57 adapters/109,808 cases and unchanged source
pins. Earlier Rust gates/diffs/workspace/benchmarks remain ADR-109 historical
evidence. This checkpoint adds native planning only.

```powershell
$nopPlanningPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $nopPlanningPython rust/ir-nop-planning/build.py
& $nopPlanningPython rust/ir-nop-planning/verify.py
```

Keep compilation and DLL-loaded verification in separate processes. Phases
are native, map and report. Frozen evidence rejects byte changes; native or
tool rebuilds require separately audited artifacts. Load rust-anything next;
approve this single implementation unit and explicit Rust boundaries before
bridge generation, characterization recording or production implementation.
