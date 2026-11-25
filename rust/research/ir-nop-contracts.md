# NOP and common IR processing contracts

Primary-source research for a proposed bounded unit after ADR-109. Native
paths are relative to `rust/oracle-native/triton-pinned/`, recorded source
commit `0ff0315021c416995e169334b25eb84f818caaeb`; Rust paths are relative
to the repository root. This is a source-derived proposal. Native fixture
results, approval, bridge recording and Rust gate results belong to the
separate planning/implementation artifacts.

## Public entry and bounded API

`Context::processing(Instruction&)` first calls `checkArchitecture`, then
`Architecture::disassembly`, then the IR builder
(`src/libtriton/context/context.cpp:602-605`).
`Context::buildSemantics(Instruction&)` calls `checkIrBuilder` and the IR
builder without decoding (`context.cpp:619-621`). Their unconfigured
diagnostics differ: `Context::checkArchitecture(): You must define an
architecture.` versus `Context::checkIrBuilder(): IR builder is undefined,
you should define an architecture first.` (`context.cpp:192-200`).

Propose explicitly named owner/scoped `process_nop` and
`build_nop_semantics`, rather than expose a general `processing` or
`build_semantics` which silently classifies unported instructions as native
unsupported instructions. Their supported domain must be stated in the
plan: actual decoded ARM32/Thumb/AArch64 NOP, ARM32 HINT if included, and
explicitly prepared NOP/HINT/invalid instruction fixtures. A non-NOP type
with a real native handler is outside that domain; reject it with an
explicit Rust unsupported-unit error, never report success or pretend its
native handler returned `FAULT_UD`. Name, error text and rejection timing
are proposed Rust API boundaries requiring approval. A capability query
can distinguish this migration boundary from a returned native fault.

Native dispatch uses the active Context architecture and `inst.getType`,
not the instruction's stored architecture metadata
(`src/libtriton/arch/irBuilder.cpp:65-105`). `NO_FAULT` is 0 and `FAULT_UD`
is 3 (`src/libtriton/includes/triton/archEnums.hpp:58-62`). Native default
dispatch returns `FAULT_UD` for types with no case; use explicit invalid
type 0 to characterize this path rather than cast arbitrary out-of-range
enum values (`aarch64Semantics.cpp:446-450`,
`arm32Semantics.cpp:242-246`, in their respective
`src/libtriton/arch/arm/` subdirectories). ARM32 has both `ID_INS_HINT` and
`ID_INS_NOP` cases invoking `nop_s` (`arm32Semantics.cpp:169,188`);
AArch64 has `ID_INS_NOP` (`aarch64Semantics.cpp:380`).

An `InstructionHandle` is appropriate for expression publication because
`ArmContext::create_register_expression` already accepts that handle
(`rust/arm-context-core/src/lib.rs:823-866`). Do not retain a RefCell guard
across symbolic or concrete callbacks. Existing suspended-instruction
alias mutation and active lifecycle/donor replacement remain separate
unless a concrete native fixture and an explicit safe policy cover them.
An owner method taking `&mut Instruction` can support a narrower domain,
but must not clone the instruction to bypass its live callbacks or copy
Thumb/reset rules.

## Ordering before dispatch

The authoritative sequence in `src/libtriton/arch/irBuilder.cpp:64-109` is:

1. Check the active architecture.
2. Visit memory operands in vector order, calling symbolic-engine
   `initLeaAst` for each one.
3. Run `preIrInit`.
4. Dispatch the instruction type using the active architecture.
5. Run `postIrInit` even if dispatch returns a fault value.
6. Return that fault value.

An exception in steps 2-4 escapes immediately; there is no rollback and
no unconditional postprocessing. In particular, LEA failure occurs before
old effects are cleared. Native `initLeaAst` uses its default `force=true`
(`src/libtriton/includes/triton/symbolicEngine.hpp:305`); the Rust direct
engine seam is `ArmContext::init_lea_ast_engine(memory, true)`
(`rust/arm-context-core/src/lib.rs:1087-1108`). The existing public
Context convenience method also forces rebuilding.

`preIrInit` clears only symbolicExpressions, loadAccess, readRegisters,
readImmediates, storeAccess and writtenRegisters. It then fills address 0
by a callback-enabled physical program-counter read
(`irBuilder.cpp:132-147`). It does not clear operands, undefined registers,
conditionTaken, previous taint, thread ID, flags, opcode, size or decoder
metadata. Calling `Instruction::clear` would erase too much
(`src/libtriton/arch/instruction.cpp:519-545`).

For `processing`, decoding has its own earlier size guard, operand clear
and zero-address PC fallback
(`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:249-271`,
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:369-389`). If that first
callback returns PC 0, pre-IR performs another read because the address
remains zero. Decoder failure prevents pre-IR clearing. ARM32 selects its
decoder mode before the zero-address callback
(`arm32Cpu.cpp:258-259`); pending IT state is updated by decoding
(`arm32Cpu.cpp:310-342`). Prepared build does not consume decoder IT state.
These are distinct errors and mutation boundaries, not interchangeable
ways to obtain a NOP result.

## NOP's real state transition

Both NOP handlers only invoke the one-argument `controlFlow_s`
(`aarch64Semantics.cpp:4974-4977`, `arm32Semantics.cpp:2997-3000`). They do
not read condition flags or construct conditional ASTs. Even a prepared
conditional NOP advances PC, and neither handler writes conditionTaken.

The control-flow helper builds a bitvector of `inst.getNextAddress` at the
canonical PC register's bit width, creates a symbolic register expression
with comment `Program Counter`, then sets PC taint to UNTAINTED and writes
that returned boolean to the returned expression
(`aarch64Semantics.cpp:455-466`, `arm32Semantics.cpp:430-441`). Next address
is wrapping u64 address+size (`src/libtriton/arch/instruction.cpp:119-120`),
then the bitvector masks to 32 or 64 bits. Zero/max size metadata is safe
for prepared build because this handler never reads opcode bytes.
ARM32 physical PC assignment clears bit 0 and can switch ARM to Thumb
when an odd value is written; it never implicitly switches Thumb back to
ARM (`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:733-748`). The expression
AST retains that odd value, so physical PC and symbolic-PC evaluation can
differ. Reuse the existing concrete CPU write path for these semantics.

`createSymbolicRegisterExpression` saves the starting expression ID,
inserts the register node, allocates/simplifies the expression, assigns it
to the PC owner, publishes the original node as the instruction's write
effect, and attaches all still-live expressions allocated since that ID
(`src/libtriton/engines/symbolic/symbolicEngine.cpp:1116-1125`). The reused
Rust method implements this choreography and returns the actual attached
vector tail, not necessarily the first allocation
(`rust/arm-context-core/src/lib.rs:823-866`,
`rust/ast-foundation-unit/src/port.rs:2360-2373`). A callback may allocate
additional expressions; taint assignment follows that returned tail.

Expression IDs are reserved before simplification callbacks, so a callback
failure consumes an ID without publishing the outer expression
(`symbolicEngine.cpp:369-370,411-425`,
`rust/arm-context-core/src/lib.rs:542-588`). Assignment changes the symbolic
PC owner before its callback-enabled physical write
(`symbolicEngine.cpp:1143-1167`). A physical-write callback failure can leave
the new symbolic owner installed while old concrete PC, instruction write
effects, outer expression attachment and PC taint clearing have not yet
completed. Retained-state snapshots must observe that partial state.

NOP does not call PathManager. `PC_TRACKING_SYMBOLIC` is consulted by path
constraint pushes (`src/libtriton/engines/symbolic/pathManager.cpp:165-168,
240-243`); flipping it alone does not suppress NOP's PC expression.
Do not replace this operation with only a concrete PC increment.

## Common postprocessing and cleanup

`postIrInit` first invokes `Instruction::setTaint()`
(`irBuilder.cpp:150-154`). This ORs expression taint into existing taint;
it never changes true back to false
(`src/libtriton/arch/instruction.cpp:348-356`). The exact reused method is
`Instruction::recompute_taint`
(`rust/ast-foundation-unit/src/port.rs:3833-3835`). Tainted old instructions
can remain tainted after NOP clears PC/expression taint.

`ONLY_ON_SYMBOLIZED` takes precedence over `ONLY_ON_TAINTED`
(`irBuilder.cpp:161-219`). Its cleanup is:

- Clear each memory operand's LEA only when a present LEA is unsymbolized.
  Keep register/immediate operands and null LEAs.
- Filter each of the five effect sets independently by a present,
  symbolized entry node. A null node does not survive.
- Iterate instruction expressions in vector order. Remove unsymbolized
  entries through the symbolic engine and retain symbolized entries.

The concrete-node filter and expression-root filter are separate. A
simplification callback can replace PC's expression root with a variable
while the write effect still stores the original concrete bitvector.
The expression then survives while that write effect is filtered out.
The native helper details are `irBuilder.cpp:231-269`.

Otherwise, when `ONLY_ON_TAINTED` is enabled and instruction taint is false,
clear every memory operand LEA, all five effects and all instruction
expressions via registry removal. Preserve the operand vector and all
non-memory operands. If prior sticky taint is true, do no such cleanup.
Both mode branches finish with AST-context garbage collection
(`irBuilder.cpp:194-221`). An escaping earlier exception does not perform
this postprocessing.

Removing a register expression checks its recorded ID and concretizes its
origin register before erasing the weak registry entry
(`symbolicEngine.cpp:429-447`). It does not restore old concrete PC or old
symbolic PC. External handles may keep the removed expression alive even
though registry and symbolic-register getters no longer expose it. Reuse
`ArmContext::remove_symbolic_expression`
(`rust/arm-context-core/src/lib.rs:1261-1274`) and
`AstContext::garbage` (`rust/ast-foundation-unit/src/port.rs:5168-5170`).

## Existing Rust seams and dependency fit

No new external production dependency is required for this proposed unit.
`rust/arm-context-core/Cargo.toml:10-16` already supplies the typed CPUs,
architecture values, AST/symbolic/taint graph, shared modes and numeric
values. Application-specific IR behavior has no drop-in crate; directly
port the source choreography on these existing verified primitives.

Existing methods provide decoded live instruction updates
(`rust/arm-context-core/src/lib.rs:315-346`), canonical register lookup
(`:1248-1253`), callback-enabled register reads (`:670`), expression
creation (`:823-866`), expression removal (`:1261-1274`), PC taint updates
(`:1306-1315`) and engine LEA rebuilding (`:1087-1108`). Instruction has
mutable effect sets and expressions, while its recompute_taint matches
the sticky native rule (`rust/ast-foundation-unit/src/port.rs:3767-3835`).

`EffectSet` has groups, clear, insert and remove but no public node filter
(`rust/ast-foundation-unit/src/port.rs:3521-3560`). Add one small reusable
retention helper or an Instruction-level cleanup helper inside that same
implementation; preserve group ordering, distinct node identities and
shared graph owners. Do not flatten these sets to keyed maps or clear
every effect indiscriminately. The Rust helper is application-code
migration, not an invented external dependency replacement.

Capstone remains partial fit because Rust and the pinned native decoder
versions differ. Exact finite replay is required; this study does not
establish arbitrary opcode equivalence. PyO3/JSON and the native observer
remain verification transport, outside production dependency paths.

## Required finite evidence and boundaries

Characterize processing and prepared build separately across ARM32, Thumb,
AArch64 and unconfigured Contexts. Include zero/high/wrapping addresses;
zero/default/max prepared sizes; stale instruction metadata and all old
effects; tainted instructions versus tainted/symbolized PC owners; every
ONLY_ON_SYMBOLIZED/ONLY_ON_TAINTED combination; callback replacement with
concrete/symbolic roots, errors, physical PC writes and nested distinct
expression creation; retries and externally retained old expressions.
Include raw zero-size/undecodable processing inputs, explicit invalid
prepared type 0, and HINT only if the accepted domain includes it.

Snapshot complete defined instruction fields/effects/expressions,
canonical physical PC and Thumb, symbolic PC owner and live expression
IDs, taint, paths, modes, callback sequence and error state after each
attempt. Direct source-model checks can validate constant PC arithmetic,
taint stickiness, cleanup precedence, callback order and ID gaps. Native
decode/AST serialization shared by a composition is regression evidence,
not an independent implementation. Never read uninitialized native copied
Thumb or normalize mismatching defined fields.

General ISA dispatch, non-NOP handlers, block processing, arbitrary opcode
equivalence, same suspended-instruction alias mutation, active lifecycle
replacement, full graph/destructor lifetime equivalence, allocator
exhaustion, solver and LLVM remain later units. Common pre/post helpers
are required by this unit; their existence does not claim complete IR
or whole-library migration.
