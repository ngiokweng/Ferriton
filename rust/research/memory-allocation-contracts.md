# Callback-aware instruction memory allocation contracts

This source-derived research supports the next bounded unit after ADR-075.
Native pin: `0ff0315021c416995e169334b25eb84f818caaeb`. Native paths below
are relative to `rust/oracle-native/triton-pinned/`; Rust paths describe the
existing ADR-075 workspace. These findings are contracts to characterize,
not a claim that a new observer or Rust implementation has passed.

## Recommended unit and existing seams

Route the existing `ArmContext::create_memory_expression` operation through
callback-aware staged expression allocation, including the scoped
`CallbackContext` entry and the memory arm of `create_expression`. Cover
ordinary, aligned and array memory, SYMBOLIZE_STORE, implicit effective-address
register reads, raw physical synchronization and instruction attachment in
this one operation. They are branches and stages of the same native public
API. Keep callback-free registry operations and explicit seeding separate.
Native Context checks the symbolic engine before delegating, including the
OperandWrapper dispatch. Sources: `src/libtriton/context/context.cpp:809-817`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:968-1046`.

No new production dependency is needed. The existing Context currently calls
callback-free `prepare_memory_expression` and `finish_memory_expression`;
only intervening register reads and raw physical writes dispatch callbacks.
Reuse the verified Context allocator, short registry install operations and
live-ID attachment helper instead of holding the registry across callbacks.
Rust seams: `rust/arm-context-core/src/lib.rs:287-325,573-633,1226-1246`;
`rust/ast-foundation-unit/src/port.rs:1511-1542,2327-2342,2377-2448`.

Other concretization allocations, callback-list/mode/Context lifecycle
mutation during dispatch, BasicBlock simplification, segment arithmetic,
ARM instruction execution/IR, solver and LLVM remain separate. Existing
explicit Rust borrow-conflict errors remain outside native-equivalence claims.

## Native operation stages

1. Capture the supplied memory address and byte size and the current next
   expression ID. No memory read or outer variable allocation occurs.
   Source: `src/libtriton/engines/symbolic/symbolicEngine.cpp:979-984`.
2. In aligned mode without array mode, allocate a MEMORY expression from the
   original input root with exact comment `Aligned optimization - ` plus the
   caller comment. Set its origin to the supplied memory and update the
   aligned cache. Then reset the instruction attachment start to the current
   next expression ID. The aligned expression, optimization auxiliaries and
   nested allocations made during that entire aligned allocation are thus
   outside this outer sweep. Earlier successful nested instruction attachments
   still remain. Sources: `symbolicEngine.cpp:986-993,177-182`.
3. Visit offsets from `size - 1` down to zero. Extract each byte from the
   original input root, not the previously simplified aligned/byte root.
   In bitvector mode, allocate a MEMORY expression with exact comment
   `Byte reference - ` plus the caller comment, set its one-byte origin at
   captured address plus offset, then install that byte owner. Each successful
   prefix survives later failure; address arithmetic wraps as unsigned u64
   on both targets. Source: `symbolicEngine.cpp:999-1026`.
4. In array mode, construct the effective index before obtaining the current
   array. Use the supplied LEA when present, otherwise a GPR-width bitvector
   of the captured address; add a GPR-width offset. When SYMBOLIZE_STORE is
   disabled, evaluate that addition and replace it with a GPR-width constant.
   A mismatched LEA width can fail even in concretized-index mode, but AST
   optimization identity shortcuts run before addition width validation;
   preserve that conditional behavior rather than rejecting width eagerly.
   Obtain or lazily allocate the current array, build STORE(reference(array), index,
   byte), allocate/simplify it and replace the current array owner before
   setting origin and byte ownership. Sources: `symbolicEngine.cpp:1007-1020`;
   `src/libtriton/ast/astContext.cpp:980-985`.
5. After every byte succeeds, read valid effective-address segment, base and
   index registers in that order, recording each input only after its read
   succeeds. Register GET callbacks can allocate, mutate owners or throw.
   The read obtains the current symbolic register owner after the concrete
   GET, so callback changes affect that input. Sources:
   `symbolicEngine.cpp:292-306,928-938,959-963,1033-1034`.
6. Record the explicit store effect using the original supplied memory and
   original input-node identity. Evaluate that original node now, after byte
   and implicit-read callbacks. Dispatch one raw concrete SET and write the
   captured value and range. This setter must not concretize symbolic owners.
   The CPU validates value and operand size before SET dispatch; symbolic
   byte ownership and the explicit effect already exist when validation or
   SET fails. Sources: `symbolicEngine.cpp:1036-1040`;
   `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:940-957`;
   `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:678-695`.
7. After physical synchronization, allocate a MEMORY expression from the
   original node with exact comment `Original memory access - ` plus the
   caller comment, then set its full memory origin. Its symbolic callbacks
   see completed byte owners, instruction effects and physical write. Sweep
   every currently live expression ID from the saved attachment start to the
   current next ID in ascending order; attach them with current instruction
   address/disassembly metadata and return the actual instruction-vector tail.
   Nested allocations and repeated attachments are observable. Sources:
   `symbolicEngine.cpp:1042-1046,310-317`;
   `src/libtriton/arch/instruction.cpp:358-363`.

Except where explicitly expanded above, `symbolicEngine.cpp` denotes
`src/libtriton/engines/symbolic/symbolicEngine.cpp`.

## Allocation, failure and ownership traps

- Each aligned, lazy ARRAY, byte STORE/bitvector, original-store and optimized
  extension allocation uses `newSymbolicExpression`: optimize extension
  auxiliaries first, consume its own expression ID before simplification,
  publish its weak registry entry only after all callbacks succeed. A failure
  consumes reserved IDs and retains completed nested operations. Auxiliary
  extension extraction can mutate the original input graph, influencing later
  byte extraction and the final concrete evaluation. Source:
  `symbolicEngine.cpp:393-424`.
- ONLY_ON_SYMBOLIZED filters the aligned cache after overlapping entries are
  removed. It does not skip byte expression allocation, byte-table insertion,
  the explicit instruction store, physical synchronization or final original
  allocation. A discarded aligned expression can therefore consume IDs and
  callbacks without retaining a cache owner. Sources:
  `symbolicEngine.cpp:177-221,986-1046`.
- This instruction store uses GPR-width default addresses and displacements;
  an explicit LEA retains its own width. It differs from direct symbolization's
  numeric STORE overload, which can follow a replacement array's own index
  width. With AST_OPTIMIZATIONS, `bvadd` returns its second operand when the
  first is an unsymbolized zero, or its first operand when the second is an
  unsymbolized zero, before constructing and validating a BvaddNode. Thus
  `bv(0x1000, 8)` truncates to zero and, with optimization enabled, adding a
  GPR-width displacement yields that displacement, including offset zero;
  the resulting GPR-width indices can store successfully. Without that
  optimization, the same unequal-width addition fails before optional index
  concretization. This is the addition identity shortcut, distinct from the
  later CONSTANT_FOLDING branch. Do not turn a bad-width test into an
  unconditional failure expectation or add eager width validation. Sources:
  `src/libtriton/ast/astContext.cpp:110-128`;
  `src/libtriton/ast/ast.cpp:490-498,2161-2164`.
  A callback-provided replacement array with a different sort can also make
  a later STORE fail; do not adapt the instruction index to that replacement
  array or prevalidate later iterations. Sources: `symbolicEngine.cpp:1008-1017`;
  `src/libtriton/ast/astContext.cpp:971-985`; current direct Rust operation at
  `rust/arm-context-core/src/lib.rs:958-970`.
- A missing array is initialized by allocating a VOLATILE ARRAY with empty
  comment and GPR index width. The outer initializer installs its successful
  result after its callback, potentially superseding a nested current array.
  A returned scalar can be installed successfully and fail at STORE building;
  a scalar byte replacement can become the current array and fail on the next
  iteration. No eager sort check belongs between publication and installation.
  Sources: `symbolicEngine.cpp:383-388,1017-1020`.
- Registry membership is weak while memory slots, array chains, aligned
  caches, instruction vectors, input roots and native locals own strong
  handles. Preserve local lifetimes when a callback removes or replaces an
  owner. In bitvector mode, the `se` local retains the preceding byte while
  allocating the next and retains the last byte through implicit reads, SET
  and the final allocation's callbacks. The current extracted `tmp` survives
  through those later stages; an array `cell` survives its own allocation
  callback but leaves scope before the next byte. Do not retain all prior byte
  expressions or drop the previous `se` before a callback that can observe
  its weak membership. These are source-lifetime hypotheses requiring focused
  witnesses. Sources: `symbolicEngine.cpp:980-981,999-1046`;
  `src/libtriton/includes/triton/symbolicEngine.hpp:74-90`.
- No general final-width check occurs before byte installation. Too-small
  roots may fail extraction; a larger root whose evaluated value fits can
  reach physical sync. Callback-replaced byte/final roots can have unexpected
  widths without ordinary assignment validation. Do not reuse the register
  assignment validator. Sources: `symbolicEngine.cpp:1004,1024-1026,1040-1044`;
  CPU setters cited above.
- Symbolic callbacks are reentrant and reject null replacement immediately.
  Concrete GET-register and SET-memory dispatch suppress their own kind;
  exceptions leave their suppression flag set because reset follows user
  code. Preserve the retry state and nested state; release Context, registry,
  AST, CPU, instruction and callback-list borrows before invoking callbacks.
  Source: `src/libtriton/callbacks/callbacks.cpp:193-202,237-271`.
- SET uses a pre-callback captured value and range even if user code mutates
  the original node or symbolic owners. The final original-expression
  allocation still sees the then-current original node. Input-root identity,
  byte roots, physical bytes and the final returned tail can all differ
  intentionally. Sources: `symbolicEngine.cpp:1037-1046`; CPU setters above.

## Bounded witness priorities

Characterize both architectures and direct/wrapper calls; byte and multibyte
sizes; ordinary, aligned, array and combined storage; absent/prior owners;
ONLY_ON_SYMBOLIZED, SYMBOLIZE_STORE and AST optimization; GPR-width and bad
LEAs; wrapping u64 addresses; prior instruction expressions and current
instruction metadata. Match direct/wrapper complete observations.

Target aligned, first/middle/last byte, lazy ARRAY, implicit-register GET,
raw SET and final-original callbacks separately. Record no-op/constant,
wrong-width/wrong-sort/null replacement, exceptions, bounded nested memory
and volatile creation, owner removal/replacement, input-root/variable changes,
expired nested results and current-array replacement. Check captured IDs,
publication visibility, prefix owners/effects/physical state, exact callback
order, returned vector tail, duplicated attachments and suppression on retry.
Use focused lifetimes witnesses to establish the native-local hypotheses
above rather than deriving them only from Rust ownership preferences.

Record errors as first-class observations, including delayed extraction,
array-sort and concrete-value failures. Preserve prior witnesses unchanged.
Sort unordered registry memberships for observation; preserve callback,
descending byte and instruction attachment order. Retain established
effect-key identity normalization only where the existing contract requires it.
Native allocation failure, ID-counter wraparound, inconsistent private state,
unsupported forged metadata, invalidated raw references, cyclic graphs and
unbounded callback recursion retain prior exclusions. Finite witnesses do not
establish whole-library or application equivalence.
