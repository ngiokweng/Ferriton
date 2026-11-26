# Solver-free ARM BasicBlock simplification contracts

Primary source is the unchanged pinned Triton tree at
`oracle-native/triton-pinned` (`source-lock.json`). Paths and line numbers below
are relative to that tree unless prefixed with `rust/`. This is research for one
capability: native dead-store elimination, its concrete-state snapshot, public
Context callers, memory-address dependencies, callbacks and padding together.

## Native entry and algorithm

`src/libtriton/context/context.cpp:907-909` checks the symbolic engine before
calling the BasicBlock simplifier. Even an empty block on an unconfigured
Context raises the symbolic-engine error (`context.cpp:204-206`). No solver or
LLVM service is involved. `engines/symbolic/symbolicSimplification.cpp:221-242`
copies the supplied block, returns empty for an empty configured block, creates
a fresh Context of the same architecture, copies concrete CPU state, then calls
`tmpctx.processing(in)`.

The remaining exact algorithm is in
`engines/symbolic/symbolicSimplification.cpp:244-313`:

1. Union transitive expression slices from every final symbolic register and
   symbolic memory byte, keyed by symbolic expression ID. Slicing includes the
   root expression and all referenced expressions (`symbolicEngine.cpp:487-505`).
2. Visit memory accesses of every copied instruction, including an unexecuted
   suffix after a returned fault. Search both each access value AST and its
   non-null LEA AST for reference nodes and add their expressions by ID. Search
   itself follows reference targets transitively (`ast/ast.cpp:3717-3746`), so
   this is not merely a direct-child search. Access metadata from instructions
   not reached by semantics can still exist if supplied input was already
   processed; do not assume such metadata is cleared globally.
3. Ignore each retained expression whose disassembly is empty. For other
   expressions, find the first copied instruction having its expression
   address, and put that instruction into a map keyed by address. Duplicate
   instruction addresses collapse and the first matching instruction wins.
4. Iterate the map in ascending unsigned address order, append optional raw NOP
   values before each retained instruction, and append that instruction. Return
   a new BasicBlock. The original block is not replaced or processed in place.

Do not replace this native rule with conventional liveness analysis. PC and
flags are final symbolic registers too. Access-value references retain producer
instructions even for a subsequently overwritten store. LEA references retain
address-building instructions even when their resulting registers are later
overwritten. This explicitly implements native issue #1174, cited at
`symbolicSimplification.cpp:258`.

## Address, error and fault ordering

`Context::processing(BasicBlock&, addr=0)` has a zero default address
(`includes/triton/context.hpp:277`). Its implementation first disassembles the
entire block and only then builds semantics (`context.cpp:609-612`). Block
disassembly overwrites every address starting at zero in stored order
(`arch/architecture.cpp:243-251`); previously supplied addresses are not the
execution base. The first executed instruction normally has zero address;
`IrBuilder::preIrInit` replaces any zero instruction address with the copied CPU
PC (`arch/irBuilder.cpp:132-146`). A nonzero caller PC can therefore produce
nonmonotonic or duplicate addresses with later instructions decoded at 4, 8,
etc. Preserve sorting and first-match behavior rather than imposing contiguous
addresses before lifetime selection.

IR executes instructions in stored order, returns the first nonzero native
fault, and throws if a successfully executed control-flow instruction precedes
another instruction (`arch/irBuilder.cpp:113-128`). DSE deliberately ignores the
returned fault and computes its result from partial execution. Exceptions from
decode, execution or callbacks propagate. Disassembly errors occur before any
instruction executes. Successfully processed instructions have their old
expressions and access metadata cleared individually at pre-IR time; later
unexecuted instructions do not (`irBuilder.cpp:132-141`).

## Concrete snapshot and Thumb trap

`Context::setConcreteState` copies the matching CPU via assignment, then
concretizes the destination engine's registers/memory
(`context.cpp:449-478`). It does not copy symbolic registries, taint state,
paths, modes, AST representation, or symbolic-simplification callback lists.
The temporary Context has fresh engine defaults.

Both native ARM CPU copy routines copy the donor callback pointer, exclusive
byte tags, concrete memory and physical register bytes
(`arch/arm/arm32/arm32Cpu.cpp:84-106`,
`arch/arm/aarch64/aarch64Cpu.cpp:61-64` and following register copies).
Crucially, ARM32 copy omits Thumb and IT decoder fields. The fresh temporary
CPU starts with Thumb false and empty IT state
(`arm32Cpu.cpp:27-35`). A Thumb caller does not make DSE decode in Thumb mode.
Actual Thumb opcode blocks may thus raise an ARM decode error or execute a
different ARM decoding; that is original behavior, not grounds to silently
correct the mode. An ARM byte block supplied while the donor has Thumb enabled
still decodes as ARM. A later ARM execution PC write/interworking operation can
change temporary Thumb state and affect the NOP chosen after execution.

Caller concrete state is not normally changed by temporary execution. Callback
effects on the donor are the important exception below. A faithful safe Rust
snapshot needs all physical state and exclusive tags, while retaining the
fresh ARM32 decoder state; cloning the entire ARM32 decoder state is incorrect.

## Concrete callbacks point back to the donor Context

Copying native CPU callback pointers does not turn the temporary Context's
callbacks into the donor's. Only concrete CPU callbacks are routed to the donor
Callbacks instance, whose callbacks receive its original `Context&`.
`callbacks/callbacks.cpp:211-300` establishes these rules:

- Memory/register read and write suppression belongs to the donor callback
  object, including suppression already active when simplification is called.
- Suppression is set before invoking each callback and cleared only after its
  success. A thrown callback leaves its suppression flag set.
- After each successful memory-read callback, a non-null LEA AST triggers
  `donor.getSymbolicEngine()->initLeaAst(mem)` before clearing memory-read
  suppression (`callbacks.cpp:219-225`). A refresh failure also retains
  suppression. The refresh is performed per callback, not once after the list.
- Callback list additions/removals and nested donor operations use the existing
  donor callback traversal and same-kind suppression rules. Reuse the accepted
  implementation instead of duplicating a second callback policy.

The CPU read/write following a callback still accesses the *temporary* CPU.
For example, donor callback writes to donor registers do not refresh the copied
temporary register value. Memory reads obtain `mem.address` and `mem.size`
after callbacks (`arm32Cpu.cpp:604-619`), so donor LEA refresh can redirect which
temporary bytes are read. The same underlying MemoryAccess must receive this
refresh; refreshing only a copied callback operand loses observable behavior.
Native register reads perform callbacks before reading temporary bytes
(`arm32Cpu.cpp:635-648`). Stores validate before callbacks and then write the
temporary bytes (`arm32Cpu.cpp:678-695`, `715-723`).

The temporary symbolic engine has no donor symbolic-simplification callback
list. Such callbacks can still run if concrete callbacks explicitly invoke
donor operations that themselves use symbolic simplification. Temporary modes
are fresh even if a callback changes donor modes.

Safe Rust donor routing belongs within this capability. Keep existing
borrow-conflict, suspended-alias and active lifecycle replacement boundaries;
these sources do not authorize a new ownership or undefined-native-lifetime
policy. Native crashes or reentry that destroys a currently executing native
CPU are not normal-return equivalence cases.

## Padding and returned values

The NOP is selected from temporary CPU mode *after* processing
(`symbolicSimplification.cpp:300-301`, `arch/architecture.cpp:389-402`):

| Architecture/mode | Raw NOP bytes | Size |
| --- | --- | --- |
| AArch64 | `1f2003d5` | 4 |
| ARM32 ARM | `00f020e3` | 4 |
| ARM32 Thumb | `00bf` | 2 |

These constants are raw `Instruction(opcode, size)` values
(`includes/triton/aarch64Specifications.hpp:87`,
`includes/triton/arm32Specifications.hpp:81-84`). They are not decoded or
executed. Their address/type/architecture are zero/invalid, disassembly is empty,
and ordinary flags/metadata/IR are defaults (`arch/instruction.cpp:20-43`).
Output `BasicBlock::add` copies each value and changes every appended address
after the first to the preceding output instruction's next address
(`arch/basicBlock.cpp:41-46`). Without padding this compresses all gaps after
the first retained instruction, while copied expression origin addresses and
disassembly text still reflect temporary processing. With leading padding the
first raw NOP starts at zero. The algorithm pads only gaps *before retained
instructions*, never removed instructions after the last survivor. Its
`lastaddr` is the original processed survivor's next address, not the appended
copy's rebased address. The while loop rounds any positive gap up in NOP-size
increments. Do not rewrite this into byte-exact gap accounting.

Native Instruction copy omits initialization/copy of the Thumb field
(`arch/instruction.cpp:52-54`, `74-101`); retain ADR-029's established safe false
copy policy and its existing observation boundary. Do not claim a meaningful
native value for uninitialized copied Thumb metadata.

## Existing Rust implementation seams

The existing pure Context has `processing_block` and `build_semantics_block`
(`rust/arm-context-core/src/execution.rs:78-110`) with the required all-decode
then ordered-execution semantics. Its supported instruction-form boundary
continues to apply. The AST core already supplies final symbolic register and
memory maps, transitive slices and reference search
(`rust/ast-foundation-unit/src/port.rs:1439`, `2119`, `2967-2978`, `9980-10015`).
`BasicBlock::clone`, `add`, and Instruction copy already implement the accepted
value/copy rules (`port.rs:3908-3949`). Reuse these production implementations;
the capability needs no new production crate or solver dependency.

## Suggested characterization and public acceptance cases

Record the pinned native result before implementation, including full output
instruction values/effects, caller state before/after, callback order,
errors, repeated calls and public execution of safe optimized examples:

- Empty configured and unconfigured blocks; single/multiple NOPs; overwritten
  register and flag chains; live dependencies; loads/stores and partial byte
  overwrite; overwritten access value and overwritten address producers.
- ARM and AArch64 concrete initial values/memory/exclusive tags that change
  condition outcomes and exclusive updates; fresh temporary modes despite
  donor ONLY_ON_SYMBOLIZED/ONLY_ON_TAINTED/optimization modes and symbolism.
- Donor Thumb on/off with identical ARM bytes, actual Thumb bytes, and ARM
  branch/interworking forms changing final temporary mode.
- Arbitrary input addresses with caller PC zero/nonzero, including duplicate
  addresses, wrapped input addresses, leading/middle/trailing removed NOPs,
  both padding options, and retained raw padding metadata.
- Decode failure in the suffix; branch followed by instruction; breakpoint/
  undefined instruction faults before suffix effects; existing input IR in
  unexecuted suffixes where feasible within the established graph boundary.
- All four concrete callback kinds, event-only hooks, donor-register/memory
  mutations, throwing hooks and persistent suppression, list changes, nested
  donor reads/simplification, and LEA refresh from donor symbolic registers.
  Confirm that donor symbolic simplification hooks do not automatically run
  for temporary expressions.
- Public owner and callback-scoped simplification, repeated result reuse and
  successful execution of optimized register/memory workloads. Avoid claiming
  arbitrary relocated PC-relative programs are semantics-preserving: the
  native algorithm rebases/sorts/compresses instructions as described above.

The native `src/testers/unittests/test_dead_store_elimination.py` and
`src/examples/python/dead_store_elimination.py` provide reference workflows,
but the retained upstream tests are x86-focused and do not establish ARM
conformance. Their padding test (`test_dead_store_elimination.py:328-334`)
disassembles the returned block again at an explicit base before comparing;
the raw DSE return must be characterized separately.
