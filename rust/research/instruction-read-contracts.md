# ARM instruction read AST contracts

Primary-source research for the next bounded migration unit. This document
does not implement production behavior or claim a new native/Rust diff.
Native paths below are relative to `rust/oracle-native/triton-pinned`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`; Rust paths are relative to this
repository. The sibling Triton checkout is not the reference.

## Direct and instruction-aware dispatch

`src/libtriton/engines/symbolic/symbolicEngine.cpp:677` dispatches
`getOperandAst(op)` by the wrapper's active immediate, memory or register
tag. Its instruction overload at line 689 dispatches to the corresponding
instruction overload, without adding a second effect. Invalid tags throw
`SymbolicEngine::getOperandAst(): Invalid operand.` The public Rust
`OperandType` has only the three valid variants
(`rust/ast-foundation-unit/src/port.rs:2784`); fabricated private native tags
remain outside the previously approved Instruction domain.

`src/libtriton/context/context.cpp:743` through line 787 check the symbolic
engine before delegating all eight direct/instruction overloads. An
unconfigured Context must fail before callbacks, operand construction or
effect insertion. The existing Rust error constant at
`rust/arm-context-core/src/lib.rs:20` preserves this engine error; concrete
read entry points alone use the concrete architecture boundary.

The register overload at `symbolicEngine.cpp:960` constructs the complete
decorated register AST, then inserts `(the original register, that node)`
into instruction reads. The immediate overload at line 851 similarly
constructs first and inserts second. A failed callback, invalid register,
invalid immediate bit width or decoration error leaves that particular
effect absent. Earlier successful calls on the same instruction remain.
Register aliases retain their supplied register ID and metadata in the
effect; they are not replaced with the parent's register value.

The decorated builders' count-register and RRX carry reads use the
**non-instruction** register overload (`symbolicEngine.cpp:700`). They can
dispatch concrete callbacks and retain symbolic references, but those extra
reads do not independently appear in instruction reads. Reuse the ADR-057
builders rather than recursively calling an instruction-aware reader.
The prior [operand research](operand-ast-contracts.md) covers their exact
decoration precedence, width failures and retention behavior.

## Memory publication and partial failures

`symbolicEngine.cpp:914` executes these stages in order:

1. Complete the ordinary memory AST read.
2. Insert its finished AST into instruction load accesses.
3. Invoke the implicit effective-address register-read helper.
4. Return the original memory node.

The helper at `symbolicEngine.cpp:292` tests architecture validity and reads
**segment, base, index**, in that order. Each successful read inserts its
own complete decorated AST before the next read. A segment failure retains
the load and no new implicit read; a base failure retains the load and any
successful segment; an index failure additionally retains the successful
base. There is no rollback. Any registry changes caused while constructing
the load, including lazy array creation, also remain. No scale or
displacement immediate is recorded. PC-relative addressing does not suppress
the implicit base read. The register fields are read again here even if
LEA initialization or a callback refresh just read them.

This path does **not** call `initLeaAst` at entry. A memory operand without
a LEA can be read with its supplied concrete address. An existing LEA is
used by array reads and can be refreshed by concrete-memory callbacks;
these are separate actions from the implicit instruction effects.

The instruction's load captures the memory value after memory-AST
construction and before the implicit register reads. Its node is shared,
not a frozen value. An implicit callback can update a variable reachable
through the already inserted load, including before throwing an error.
An observer must inspect the instruction after errors and re-evaluate
retained nodes after subsequent updates, rather than only compare returned
values on success.

## The pre-callback address snapshot

There are three distinct memory observations. Collapsing them changes
native behavior when a callback refreshes an existing LEA:

* `symbolicEngine.cpp:863` snapshots `mem.address` and `mem.size` before
  calling `getConcreteMemoryValue(mem)` at line 866.
* Both actual ARM CPUs execute concrete-memory callbacks **before** taking
  their own address/size snapshots (`arch/arm/arm32/arm32Cpu.cpp:604`,
  `arch/arm/aarch64/aarch64Cpu.cpp:615`). The callback dispatcher refreshes
  an existing LEA after every successful memory hook while suppression
  remains active (`src/libtriton/callbacks/callbacks.cpp:220`). Physical
  bytes can therefore come from a new address.
* After that read, ordinary symbolic-byte lookup and the aligned-cache
  lookup still use the engine's **old** address/size. Array lookup uses
  the operand's **current LEA** when present. The later instruction load
  copies the operand with its refreshed address and LEA.

Consequently, with original address A and refreshed address B, a concrete
cell can contain bytes read from B, a symbolic byte can retain A's owner,
an aligned hit can return A's aligned expression, and an array select can
follow the refreshed LEA. The instruction load key can nevertheless be B.
This is source-defined ordering, not a behavior difference to normalize.

The concrete read is mandatory even for a symbolic byte or aligned hit:
callbacks and physical-read errors precede those shortcuts. Both CPUs
validate scalar size after callbacks and reject zero or greater than
64 bytes (`arm32Cpu.cpp:615`, `aarch64Cpu.cpp:626`). Their constituent byte
reads explicitly disable callbacks, so one scalar memory read is not one
callback per byte. Wrapped u64 addresses retain the established CPU rules.

The operand-wrapper memory dispatch refers to the wrapper's own stored
memory (`arch/operandWrapper.cpp:67`). Callback LEA refresh uses native
`const_cast`, so the wrapper-owned address/LEA can change despite its
const accessor. A Rust public path promising that visible behavior needs
mutable access to the stored memory, just as a direct memory path does;
silently cloning the payload would hide that mutation.

## Modes, symbolic ownership and retained nodes

`symbolicEngine.cpp:875` checks aligned memory only after the concrete
read, only when MEMORY_ARRAY is off and ALIGNED_MEMORY is on. Existing
aligned and byte-owner behavior remains the shared registry's contract.
For array memory, lines 885-903 form descending byte selects using the
latest LEA, or the engine's old concrete address if there is no LEA.
SYMBOLIZE_LOAD off freezes each evaluated address to a GPR-width constant;
on retains the address graph. An implicit register callback occurs after
these nodes are built, and can therefore affect the returned/inserted load
through live symbolic addresses only when the graph retained them.

`symbolicEngine.cpp:383` lazily creates an array expression while a memory
AST is built. This can consume an expression ID even if a later implicit
read fails; the instruction does not gain that expression in its own
symbolic-expression list merely from a read. AST_OPTIMIZATIONS and
CONSTANT_FOLDING can alter node identity/shape, so use the existing graph
factories and test relevant combinations without substituting a host
integer evaluator for the production graph.

No registry borrow may cross a Context callback. The existing
`ArmContext::register_ast` completes concrete callbacks, projects the
source owner, releases that borrow and only then builds extra count/carry
reads (`rust/arm-context-core/src/lib.rs:329`). The new memory boundary
needs the analogous separation, while preserving the earlier address/size
snapshot. A plain call to existing `SymbolicRegistry::memory_ast` after
the callback would snapshot the refreshed address and perform a second
physical read, both contrary to the source order.

## Segment scope

Implicit segment reads do not require a dedicated ARM segment-register
class. `src/libtriton/arch/architecture.cpp:120` checks the stored register
ID only; ARM32 and AArch64 validity includes their ordinary valid registers
(`arm32Cpu.cpp:155`, `aarch64Cpu.cpp:244`). A manually supplied rN/xN in
the segment field is therefore read and recorded. Foreign-architecture or
INVALID IDs are skipped by the implicit helper, rather than read and
rejected there. The same validity test applies to base and index fields.

`symbolicEngine.cpp:1302` separately adds a valid segment to a newly built
LEA, with sign extension and possible width failures. That arithmetic was
explicitly excluded from ADR-057, and the current Rust LEA reader omits it.
The bounded new unit can characterize implicit segment reads on memory
without a LEA, and retain the existing no-segment callback-refresh domain.
Promising segment-driven LEA refresh requires characterizing and adding
the separate arithmetic contract; it cannot be silently inferred from
implicit segment-read coverage. Normal decoded ARM memory operands do
not create this manually supplied segment case.

## Existing Rust pieces and proposed reuse

`SymbolicRegistry::memory_ast` at
`rust/ast-foundation-unit/src/port.rs:1584` already implements ordinary
byte/aligned/array projection, but performs the physical read itself and
does not accept an already-read value or an old-address snapshot.
`register_ast` at line 1910 and `immediate_ast` at line 2011 already
provide ADR-057 decoration. Neither has instruction-aware overloads.
`ArmContext` has decorated register/immediate methods and callback-enabled
mutable memory reads, but no memory-AST or operand-AST public method
(`rust/arm-context-core/src/lib.rs:298,329,344`).

The existing `Instruction` provides `loads_mut`, `reads_mut` and
`immediates_mut` (`port.rs:3244,3256,3268`). Their `EffectSet::insert` at
line 3013 clones operand metadata and shares the supplied node, deduplicating
by existing operand-key equivalence and node identity. Native instruction
setters likewise only insert pairs (`arch/instruction.cpp:202,236,270`).
Reuse these sets; no additional execution state or parallel effect model
is needed. ADR-029's approved equivalent-key membership boundary remains:
native pointer tie iteration is not a stable cross-process order, whereas
first-key groups, exact membership, metadata and same-handle deduplication
remain observable. Label shared nodes in native planning observations and
compare tied groups under that existing boundary.

## Recommended bounded characterization

Cover both actual CPUs and all four operand families (register, immediate,
memory, wrapper dispatch), with direct calls as the baseline and
instruction-aware calls as the effectful path. Include repeated calls,
prepopulated effects, shared-node deduplication under graph modes, alias
IDs, decorated metadata copies, retained nodes and reset/copy independence.
Check that unrelated instruction metadata/effects, taint and symbolic
expression lists do not change merely because a read is recorded.

Memory witnesses should separately cover concrete/mixed-symbolic/aligned/
array modes, SYMBOLIZE_LOAD on/off, supplied address vs existing LEA,
u64 wrap, scalar widths and malformed transport. Use segment/base/index
read order with repeated IDs, foreign IDs, PC-relative bases, count/carry
callbacks and first/second/third implicit failures. Check the partially
inserted load/read sets after every failure.

The highest-value refresh witness starts with distinct physical bytes and
symbolic owners at A and B, refreshes A's existing LEA to B in a memory
callback, and checks raw concrete, old-byte, old-aligned and live-array
projections separately. Record the mutated memory and wrapper payload,
the callback trace and the instruction load's address/LEA. Follow an
implicit callback update or failure with another read to verify sticky
suppression and retained-node effects. Segment arithmetic/refresh,
instruction execution, symbolic-operation callbacks and simplification
remain separate unless the concrete plan explicitly expands their scope.

## Planning evidence follow-up

The ADR-058 supplement checks mixed old-address symbolic bytes and refreshed
concrete bytes, prepopulated effects, exact returned-node membership, foreign
implicit IDs, and refresh failures. The initial identity family observes
returned-node equality and effect counts; its comment about labelled membership
is broader than that projection. The separately frozen supplement supplies
the explicit membership checks without changing the initial fixture.

`symbolicEngine.cpp:1316` synchronizes concrete state when a symbolic variable
value is changed; `context/context.cpp:925` delegates to it. In the mixed-refresh
witness, changing the new
location's variable to `0xaabbccdd` consequently changes the physical bytes
that the subsequent read observes. Old-address symbolic bytes still override
their corresponding fallback bytes. Later writes cannot alter already-built
concrete AST children; retained old-variable references remain live.
