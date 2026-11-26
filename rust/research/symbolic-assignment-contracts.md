# Context manual symbolic-state assignment contracts

Primary source is pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
Native paths below are relative to `oracle-native/triton-pinned`; Rust paths
are relative to `rust/`. This capability reuses the accepted graph, ARM CPUs,
callbacks and modes; it adds no solver, LLVM, DOT or lifecycle decision.

## Entry points and acceptance

`src/libtriton/context/context.cpp:833-842` exposes register and memory
assignment after `checkSymbolic()`. `context.cpp:1009-1018` exposes both
MemoryAccess and raw address/u32-size memory-symbolization queries under the
same guard. The unconfigured error comes from `context.cpp:204-206`:
`Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.`
The guard precedes expression or operand inspection.

A usable caller creates a free input and arithmetic AST, assigns its
expression to a parent ARM register or memory, executes an ARM/Thumb/AArch64
consumer, changes the input, and inspects physical values, symbolic values,
expression owners and memory membership. Include successful and failing
simplification/write callbacks. The distinction between injection and
instruction expression creation is observable and must remain explicit.

## Parent-register assignment

`src/libtriton/engines/symbolic/symbolicEngine.cpp:1143-1166` establishes this
order:

1. Resolve the supplied expression's AST; absence fails through
   `symbolicExpression.cpp:63-67` before operand validation.
2. Reject `reg.id != reg.parent` with
   `SymbolicEngine::assignSymbolicExpressionToRegister(): We can assign an expression only on parent registers.`
3. Reject root/target bit-width mismatch with
   `SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register.`
4. Mutate the supplied expression's kind to REGISTER_EXPRESSION and its
   origin register to the exact supplied register metadata.
5. Only if `reg.isMutable()`, install that same expression handle in the
   parent cell, evaluate its root and call the architecture's raw concrete
   setter. Immutable registers retain the kind/origin changes but receive no
   symbolic owner and invoke no concrete-write callback.

There is no new expression allocation, AST simplification, subregister merge,
instruction read/write record, instruction-expression attachment or taint
membership update. AArch64 W aliases therefore fail the parent check;
parent XZR is accepted with the immutable behavior above. Mutable malformed
out-of-range metadata can index the native vector unsafely and is not a valid
typed-register contract; do not characterize native crashes as intended API
errors. `src/libtriton/arch/register.cpp:95-97` merely returns the supplied
metadata's mutable flag.

The raw concrete setter is callback-enabled by default
(`includes/triton/architecture.hpp:213`). ARM64
`arch/arm/aarch64/aarch64Cpu.cpp:977-985` and ARM32
`arch/arm/arm32/arm32Cpu.cpp:715-723` validate width, dispatch the SET callback,
then write the CPU field. A callback can observe the newly installed symbolic
owner and the old physical value. A thrown callback retains kind, origin,
owner and preceding callback effects while preventing the outer physical
write. The evaluated value is captured before that callback; changing the
input or expression root during SET does not replace the captured outer
write. Context's ordinary concrete setter would concretize the owner, so
the Rust entry must use `write_symbolic_register`, not `write_register`.

## Memory assignment

`symbolicEngine.cpp:1170-1216` establishes this order:

1. Resolve the source AST and capture memory address/size.
2. Check source bit-width against the MemoryAccess bit-width. On mismatch,
   return
   `SymbolicEngine::assignSymbolicExpressionToMemory(): The size of the symbolic expression is not equal to the memory access.`
   No aligned or byte owner has changed yet.
3. With ALIGNED_MEMORY on and MEMORY_ARRAY off, cache the supplied expression
   itself as the aligned owner. Its kind/origin are not changed. Native
   `addAlignedMemory` first invalidates overlapping aligned entries, then
   skips caching a concrete AST under ONLY_ON_SYMBOLIZED
   (`symbolicEngine.cpp:177-181,186-222`).
4. Visit offsets `size-1` down to zero. Extract bits `offset*8+7:offset*8`
   from the then-current source AST. In scalar mode allocate a
   MEMORY_EXPRESSION with comment exactly `Byte reference`, set its one-byte
   origin and install it at the wrapping u64 address. In array mode STORE
   that extract into the current array at that raw address, allocate the
   same kind/comment, install it as the array root, set byte origin and
   install its byte-table owner.
5. Evaluate the then-current source AST and perform one raw callback-enabled
   concrete memory-word write. There are no concrete read callbacks. Address
   registers/LEA are ignored; SymbolizeStore does not change the raw STORE
   index. No `Original memory access` expression or instruction metadata is
   produced, and the supplied expression's type/origin are not changed.

Byte allocation goes through `newSymbolicExpression`, so existing AST
optimizations and simplification callbacks apply to each byte (and to lazy
array initialization). IDs are reserved before simplification and consumed
on failure; a failing current allocation is not published, while previous
descending byte owners and an earlier aligned cache remain. No input
expression or existing taint membership flag is copied to new owners;
the native expression constructor initializes its taint flag to false
(`symbolicExpression.cpp:26-36`).

Native `getMemoryArray` lazily allocates a VOLATILE_EXPRESSION ARRAY with the
CPU GPR bit-width and empty comment (`symbolicEngine.cpp:383-389`). Its
allocation also invokes simplification. Once the array branch has been
chosen, its post-callback root assignment is unconditional, even when a
callback disables MEMORY_ARRAY. Each following loop iteration tests the
current mode again. Rust `install_memory_byte` currently checks the mode at
installation time (`ast-foundation-unit/src/port.rs:1555-1565`); an assignment
path that selected the array branch must explicitly install its array owner
and a path that selected the scalar branch must not install an array owner.
A byte-table-only installation seam (or an explicit captured-branch parameter)
is needed to preserve both directions of a callback's mode toggle; merely
adding an explicit array-root install before that helper handles only one.

The raw physical setter captures address, size and evaluated word, validates
the word and size, invokes one SET callback, then writes bytes in ascending
little-endian order (`aarch64Cpu.cpp:940-958`,
`arm32Cpu.cpp:678-696`). A callback sees completed symbolic byte/array
updates and old physical memory. Its failure preserves those symbolic
updates and callback effects but prevents the outer physical write. Use
Context `write_physical`, not ordinary `write_memory`, because the latter
performs additional synchronization/concretization after writing.

## Live roots, callbacks and retained mutations

`SymbolicExpression::getAst()` returns a const reference to the expression's
stored shared pointer (`symbolicExpression.cpp:63-67`), and `setAst` replaces
that field (`symbolicExpression.cpp:202-220`). Memory assignment binds that
reference once; a simplification callback replacing the source expression's
root consequently changes later descending-byte extracts and final physical
evaluation. A cloned Rust root retained for the entire operation would
silently freeze the old root. Read the current expression root before each
extract and before final evaluation, while keeping the extracted byte's
temporary alive through its own callbacks as native does. The initial width
check is not rerun after root replacement; a narrower replacement can fail
on a later extract, retaining completed earlier writes.

`symbolicEngine.cpp:393-424` performs AST extension auxiliary allocation
before reserving the outer expression ID, reserves that ID, simplifies,
publishes only after successful simplification and saves a weak registry
entry. Reuse Context's existing callback-aware allocator rather than the
callback-free registry helper. `symbolicSimplification.cpp:183-217` simplifies
the root then walks eligible children; the order and replacement errors are
already shared behavior. Symbolic callbacks are reinjected in registration
order and reject a null return (`callbacks/callbacks.cpp:193-202`).

Concrete SET callback recursion suppression is distinct for memory and
registers. `callbacks.cpp:260-300` sets the flag before invoking each hook and
clears it only after successful return; a thrown hook leaves suppression
active for later retries. Assignment must retain this established behavior,
including when the entry is called from an existing callback.

## Memory membership queries

`symbolicEngine.cpp:1231-1249` converts MemoryAccess to its raw address/size,
visits wrapping u64 byte addresses in ascending u32 offsets and returns true
if any existing byte-owner expression has a symbolized AST. A missing byte
is false. A zero-size query is false after the Context guard. This is neither
an existence test nor a taint test, and it performs no reads, callbacks,
allocations or LEA refresh. In array mode a byte owner's whole STORE history
can remain symbolized even if the selected byte itself is concrete.

Rust's existing `SymbolicRegistry::is_memory_symbolized` and
`is_memory_range_symbolized` (`ast-foundation-unit/src/port.rs:1454-1470`)
already implement this contract. Context should supply its current engine
under the native symbolic guard and expose matching scoped delegates.
Python `pyTritonContext.cpp:2085-2098` exposes MemoryAccess or a one-byte raw
address only; the native raw size overload is omitted. Characterize
MemoryAccess queries through Python and add native/raw-range observations
where necessary without rewriting prior recordings.

## Implementation seams and regression impact

The registry's callback-free assignment algorithms already exist at
`ast-foundation-unit/src/port.rs:2074-2091,2568-2598`. Register installation
returns the optional physical value for the caller to synchronize. Memory's
private split path is callback-free and writes directly to MemoryState;
it cannot serve the new callback-aware Context entry wholesale.

Reuse Context callback-safe allocation, registry installation and raw-write
helpers. Keep owner/scoped APIs in one capability. New characterization
should cover all three ARM execution modes, scalar/aligned/array/
ONLY_ON_SYMBOLIZED modes, valid parent and rejected alias/width targets,
constant versus symbolic roots, overlaps and wrapping addresses, immutable
registers, source-root replacement and mode changes, failed allocations and
failed SET hooks, membership before/after concretization, and a real ARM
consumer. Affected retained suites include symbolic register/memory/array
assignment, allocation/simplification callbacks, concrete callback errors,
Context register/memory symbolization, concolic updates and ARM execution.
Run the full ADR-112 integration milestone before delivery.

## SET callback dependency expiry

The final memory SET evaluates the source AST before dispatch, but the native
local remains a reference to the expression's AST field, not an owning shared
pointer copy (`symbolicEngine.cpp:1171,1215`). A SET callback that replaces the
source root can therefore release the former reference node and its SSA owner
immediately. The Rust root lookup must finish before `write_physical` dispatch;
keeping a NodeHandle temporary in that call's argument extends the old root's
lifetime through the callback and changes expression-existence observations.
Evaluate into a local BigUint first, then invoke SET with that value.

`symbolic_assignment_lifetime.py` independently records both ARM architectures,
register/memory destinations and CONSTANT_FOLDING off/on. After root replacement
the old owner remains only for non-folded memory byte AST references; folded
memory and register assignments expire it during SET. The physical value remains
the pre-callback 42 while the replacement source AST evaluates to 99.
