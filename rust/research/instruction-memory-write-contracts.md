# Instruction memory expression creation contracts

Primary-source research for the next bounded unit after ADR-061. Native paths
below are relative to `rust/oracle-native/triton-pinned`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`; Rust paths are repository-relative.
This research records source-defined behavior and proposed implementation
boundaries. Native characterization must confirm the finite witnesses before
production edits; this file does not claim a new Rust diff or gate.

## Cohesive unit and entry points

Take `SymbolicEngine::createSymbolicMemoryExpression` and the complete
`createSymbolicExpression` OperandWrapper dispatcher together, with equivalent
ARM Context and scoped callback-view entry points. The dispatcher accepts memory
and registers; registers must reuse the ADR-061 implementation. Immediate
destinations throw exactly
`SymbolicEngine::createSymbolicExpression(): Invalid operand.` before allocation
or dispatch (`src/libtriton/engines/symbolic/symbolicEngine.cpp:968`). Fabricated
private tags remain outside the typed domain.

Context checks the symbolic engine before forwarding either entry point
(`src/libtriton/context/context.cpp:809`, `:815`). An unconfigured Context must
therefore return the existing `Context::checkSymbolic(): Symbolic engine is
undefined, you should define an architecture first.` error before examining the
operand or node (`:204`).

The unit needs no new production crate or dependency. Existing binding-free
`SymbolicRegistry`, graph factories, memory owners, live-ID attachment,
Instruction effect sets, real ARM CPU implementations and callback dispatcher
cover its dependencies. `rust/ast-foundation-core/Cargo.toml:10` points its
library at the existing `rust/ast-foundation-unit/src/port.rs` implementation.

## Creation is an ordered operation

`src/libtriton/engines/symbolic/symbolicEngine.cpp:979` performs these stages:

1. Snapshot the operand's concrete address and byte size, and the next
   expression ID (`:982`). There is **no exact node-width check** here.
2. If ALIGNED_MEMORY is enabled and MEMORY_ARRAY is disabled, allocate a
   MEMORY_EXPRESSION from the original node with comment
   `Aligned optimization - ` plus caller comment, copy the original memory
   origin, and insert it into the aligned cache. Then reset the attachment
   start ID to the new next ID (`:987`). This excludes that aligned expression
   and any auxiliary expressions its construction allocated from this call's
   final instruction attachment.
3. Split from highest byte offset to lowest. At each offset, extract its
   eight bits from the supplied node, create the byte expression/array STORE,
   set its one-byte origin at the wrapped concrete address, and replace the
   corresponding symbolic byte owner (`:999`). Comments are
   `Byte reference - ` plus caller comment. This ordering determines IDs,
   partial changes and array history; it is not interchangeable with ascending
   writes.
4. Read valid segment, base and index registers in that order, publishing each
   completed decorated read into the instruction (`:1034`, helper at `:292`).
5. Insert `(original memory operand, exact supplied node)` as the instruction
   store effect (`:1037`).
6. Evaluate the supplied node and synchronize through the **architecture**
   memory setter, including its scalar write callback (`:1040`).
7. Allocate a MEMORY_EXPRESSION from the supplied node with comment
   `Original memory access - ` plus caller comment, copy the memory origin,
   attach all live registered IDs since the saved/reset start ID, and return
   the actual instruction-vector tail (`:1043`, attachment helper at `:310`).

`assignSymbolicExpressionToMemory` is a different operation: it rejects unequal
widths before mutations, caches the supplied expression rather than allocating
the aligned optimization, uses fixed-address array stores and comments without
the caller suffix, and has no instruction effects/original-store expression
(`symbolicEngine.cpp:1170`). Existing Rust `assign_memory_expression`
(`rust/ast-foundation-unit/src/port.rs:1902`) and `split_memory_expression`
(`:1838`) cannot implement creation unchanged.

## Byte owners, aligned caching and mode boundaries

Byte insertion is plain assignment into `memoryBitvector`
(`symbolicEngine.cpp:1137`); it does not filter concrete expressions under
ONLY_ON_SYMBOLIZED. The aligned-cache operation first invalidates overlaps,
then skips insertion when ONLY_ON_SYMBOLIZED is enabled and the new root is
concrete (`:177`). Allocation and ID consumption have already happened even if
that cache insertion is skipped. The local aligned owner expires when its
block ends unless retained by the cache or another graph owner. The weak
expression registry must not artificially keep it alive (`:423`).

Aligned invalidation checks both positive and preceding overlapping ranges,
uses native wrapped u64 arithmetic, and does nothing in array mode
(`symbolicEngine.cpp:186`). Existing Rust invalidation/cache helpers at
`rust/ast-foundation-unit/src/port.rs:1391` and `:1419` already encode that
contract. Do not add per-byte invalidation during creation: native creation
only reaches aligned invalidation through the optional initial cache insertion.
This matters if callers previously populated the cache and then changed modes.

AST_OPTIMIZATIONS can mutate an extension input by replacing its payload with
a reference to a newly allocated volatile expression; generated comments
recursively prefix `Extended part - ` (`symbolicEngine.cpp:393`). Reuse
`SymbolicRegistry::new_expression` (`rust/ast-foundation-unit/src/port.rs:2477`)
and the graph's extraction factories. A full-width extract returns the exact
input node even without optimizations (`src/libtriton/ast/astContext.cpp:820`);
optimization and constant folding affect other extraction shape/identity.
The one-byte case must retain that native identity shortcut.

## Array stores and LEA

For every byte, array mode chooses the existing LEA when non-null, otherwise a
GPR-width constant of the initial concrete address. It adds the descending byte
offset as a GPR-width bitvector (`symbolicEngine.cpp:1007`). With
SYMBOLIZE_STORE disabled, it replaces the completed index with a GPR-width
constant of its current evaluation (`:1013`). With the mode enabled, the STORE
retains the live address graph. The array index can consequently disagree with
the concrete origin/physical destination. Existing stored indexes can continue
moving when a retained variable changes in symbolic-store mode.

The current array is lazily allocated as a volatile ARRAY expression with the
CPU GPR index width (`symbolicEngine.cpp:383`). Each byte then allocates a
MEMORY_EXPRESSION whose root is STORE(reference(previous array), index, byte),
installs it as the current array and as that concrete byte's owner (`:1017`).
The initial lazy array and live history expressions belong to the eventual
attachment range. Array byte owners therefore have array roots, rather than
ordinary eight-bit roots; use their existing source-defined observation APIs.

Use `AstContext::store_node` for an explicit index graph
(`rust/ast-foundation-unit/src/port.rs:4866`), together with the current lazy
array helper (`:1444`). Existing `store_memory_array` at `:1454` always creates
a fixed concrete index and is insufficient. STORE validates its index width
against the array's index width (`src/libtriton/ast/ast.cpp:3142`). A custom
LEA of the wrong width can fail at BVADD before concretization; disabling
SYMBOLIZE_STORE does not bypass that factory. A mismatched existing array
index width can instead fail at STORE, after earlier allocations. Characterize
the failing factory and retained state separately.

Creation does **not** call `initLeaAst`. A missing LEA stays missing. It also
does not add scale/displacement immediate effects. Implicit inputs use
architecture-valid IDs, including an ordinary ARM register placed in the
segment field; they are independent of whether a LEA exists and whether a
base is PC-relative (`symbolicEngine.cpp:292`). Foreign IDs are skipped here,
whereas a valid decorated register can still fail while being read. Segment
address arithmetic in `initLeaAst` (`:1293`) remains a separate unit: this
unit consumes an already supplied LEA and records implicit segment input, so
it does not depend on implementing segment address construction.

## Callbacks, captured values and partial failures

Both ARM scalar setters snapshot concrete address, size and value, validate
the value before scalar size, dispatch one memory-write callback, then write
little-endian physical bytes with wrapped addresses
(`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:940`;
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:678`). Constituent byte writes do not
dispatch separate callbacks. Write callbacks do not perform the automatic LEA
refresh present in the memory-read dispatcher
(`src/libtriton/callbacks/callbacks.cpp:260`, compared with `:219`).

The callback sees already installed byte/array owners, completed implicit
reads, the published store effect and old physical bytes. Evaluation occurs
after implicit register callbacks, but before the write callback. A write
callback can change live node variables or symbolic ownership without changing
the captured physical write value. Changes to owners, variables, instruction
metadata, expression taint and nested instruction appends must survive; the
outer call does not reinstall its original byte owners after dispatch. It
allocates its final original-store expression only after dispatch succeeds.

Do not use the ordinary Context concrete-memory setter: it concretizes the
symbolic bytes after the raw write (`src/libtriton/context/context.cpp:401`).
The existing Rust private `ArmContext::write_physical` performs validation,
callback dispatch and raw physical synchronization without concretization
(`rust/arm-context-core/src/lib.rs:551`); ordinary `write_memory` then calls
`sync_memory` (`:569`). Creation should reuse the raw boundary and preserve its
captured-value semantics.

Failure is not transactional:

- A too-narrow or array input can fail in the first extract, after aligned
  allocation/cache mutation but before any byte or instruction publication
  (`src/libtriton/ast/ast.cpp:2489`).
- A bad array index can retain lazy array creation and prior byte history,
  according to the exact factory at which it fails.
- A segment/base/index read failure retains all installed bytes/array history
  and earlier completed reads, but publishes no store, raw write, final
  original-store expression or outer attachment.
- A concrete-value or scalar-size validation error retains bytes, completed
  reads and store effect, with no write callback, physical write, final
  original-store expression or outer attachment.
- A write-callback error retains the same outer effects plus callback changes;
  there is no outer physical write or final original-store allocation.
  Same-kind suppression remains set because native reset follows the callback
  invocation; other callback kinds remain independent
  (`src/libtriton/callbacks/callbacks.cpp:268`).

In particular, an input wider than the destination can succeed when its
evaluated value fits: native creation extracts only the destination's low
bytes, yet preserves the original wider node in the store effect and final
expression. If its value does not fit, the late CPU error occurs after
publication. Do not copy assignment's early exact-width guard.

## Identity, lifetime and implementation boundary

Instruction store/input sets copy operand metadata but retain the exact shared
nodes (`src/libtriton/arch/instruction.cpp:219`, `:236`). Attachment walks live
registered IDs in increasing order; it stamps then-current instruction text
and address on the same owners and appends without deduplication
(`symbolicEngine.cpp:310`; `instruction.cpp:358`). Callback-created live IDs
are eligible; expired or removed IDs are skipped. Existing Rust
`attach_instruction_expressions` (`rust/ast-foundation-unit/src/port.rs:2181`)
implements the shared rule. With simplification callbacks excluded, successful
creation allocates its final original-store expression after concrete callbacks,
so that newly allocated final owner remains the last eligible ID.

Direct callback-free registry creation can accept `&mut Instruction` and
existing CPU traits. Context and scoped callbacks should reuse ADR-061's
`InstructionHandle` and take only brief fallible instruction borrows when
publishing each completed implicit read, store effect or attachment. Existing
`register_ast_for_instruction(&mut Instruction, ...)` holds the caller's borrow
through a read, so Context creation must instead complete its ordinary decorated
read first, then briefly borrow the shared instruction to publish the result.
No registry, CPU, instruction or AST borrow may span callback dispatch.

Keep native null dereferences, empty-vector tail undefined behavior, ID-counter
wraparound, inconsistent private states, allocator-dependent equivalent-key
ordering, allocation failure, simplification/other symbolic callbacks,
callback-list/lifecycle mutation and arbitrary external operand mutation during
dispatch outside the supported domain unless separately designed and approved.
Public custom MemoryAccess bit ranges are not automatically private state:
`MemoryAccess` exposes inherited bitvector metadata, and byte size is integer
division of bit width by eight (`src/libtriton/arch/memoryAccess.cpp:66`).
Default zero-byte metadata, safe custom ranges, bad LEA widths and wider input
nodes need explicit finite witnesses or an explicit approved boundary.

The verification bridge should remain separate from production. Record both
real CPUs, direct/wrapped memory, wrapped register reuse and immediate errors;
aligned/ONLY_ON_SYMBOLIZED/array/index modes; all supported scalar sizes and
wrapped addresses; identity and optimization roots; late failures; callback
mutation/nesting; variable reevaluation; and current metadata on attachments.
Independent models should derive integer byte extraction/order and effect
publication separately from exact native printer regression recordings.
