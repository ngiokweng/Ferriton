# Callback-aware memory symbolization contracts

This research supports the bounded plan after ADR-071. Native source pin:
`0ff0315021c416995e169334b25eb84f818caaeb`. Native citations below are relative
to `rust/oracle-native/triton-pinned/`; Rust citations describe the existing
ADR-071 workspace. These are source-derived contracts. The planning observer
provides separate finite characterization evidence.

## Recommended unit and dependencies

Add direct single-access `ArmContext::symbolize_memory` and the corresponding
scoped `CallbackContext::symbolize_memory`, returning the existing
`VariableHandle`. Preserve the existing callback-free registry and explicit
seeding API. Include ordinary bitvector memory, aligned optimization and
memory-array mode in this single operation: they are branches of the same
native API, and the existing callback-free registry already implements all
three. Excluding modes would introduce a new unsupported-mode contract.

Keep the area overload, instruction-associated memory expression allocation,
other automatic concretization allocations, callback-list/lifecycle/mode
mutation during dispatch, ARM execution, solver and LLVM outside this unit.
Direct symbolization creates no instruction effects or attachment sweep.
Native Context merely checks symbolic-engine availability and delegates;
the area overload is a separate ascending loop of one-byte symbolizations.
Sources: `src/libtriton/context/context.cpp:725-733`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:575-628`.

No new production dependency is needed. Reuse the binding-free variable
registry, AST factories, array graph and expression handles, Context's
staged allocator, and its raw physical memory writer. Existing Rust seams:
`rust/ast-foundation-unit/src/port.rs:1895-1955,2657-2674`;
`rust/arm-context-core/src/lib.rs:275-314,748-760,914-923`.
The verification adapter can use the established PyO3 transport without
making production Rust load the native observer.

## Observable native stages

1. Capture the supplied address and byte size, then read concrete memory
   with GET callbacks enabled. No outer variable or expression ID has been
   consumed yet. The CPU dispatches GET before reading its address/size and
   before checking memory width. Bytes are read little-endian without
   additional byte-level callbacks. Source:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:583-586`;
   `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:615-632`;
   `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:604-621`.
2. Consume one variable ID, construct a MEMORY variable using the captured
   address and `size * 8`, and immediately weak-publish it. Construct its
   AST node with an initial concrete value of zero. Update the variable's
   AST value to the captured read result before synchronizing physical
   memory. Variable construction failures consume the ID; completed nested
   operations are not rolled back. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:589-595,663-672`;
   `src/libtriton/engines/symbolic/symbolicVariable.cpp:18-35`;
   `src/libtriton/ast/astContext.cpp:1018-1039,1075-1087`.
3. Perform one raw SET using a new undecorated MemoryAccess reconstructed
   from the variable origin and width. The SET sees the updated, published
   variable and any pre-existing symbolic owners, before outer expression
   allocation. Validate the captured value, dispatch SET, then write the
   bytes using the value and destination captured by the CPU. A callback
   can mutate variable values or symbolic owners; those changes survive,
   but the outer raw write retains its captured physical value. A throwing
   callback skips that physical write. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:1316-1340`;
   `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:940-958`;
   `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:678-696`.
4. If aligned mode is enabled and array mode is disabled, allocate a MEMORY
   expression for the variable node with exact comment `Aligned optimization`.
   Reserve its ID before symbolic callbacks; weak-publish only after
   successful simplification. Set its origin from the current supplied
   MemoryAccess, then invalidate overlapping aligned entries and insert at
   the captured address/size unless ONLY_ON_SYMBOLIZED filters its returned
   root. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:597-601,177-182,187-221`.
5. Split the original variable node in descending byte-offset order. Each
   byte gets a separately allocated MEMORY expression, exact comment
   `Byte reference`, and a new one-byte origin at captured address + offset
   with unsigned address wraparound. Publish its byte-table owner only after
   the expression callbacks and origin update succeed. Earlier installed
   bytes, consumed IDs and nested mutations survive later failures.
   Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:604-625,1137-1139`.
6. In array mode, obtain the current array owner immediately before building
   each STORE. If absent, allocate and install a callback-aware VOLATILE
   ARRAY expression with an empty comment and architecture GPR index width.
   Build STORE(reference(current array), numeric byte address, extracted
   byte), allocate/simplify it, assign it as current array owner, set the
   one-byte origin, then install the byte-table owner. A nested symbolic
   callback can change the current array, but the outer STORE's reference
   was captured before that callback and the outer successful assignment
   can replace the nested current owner. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:383-388,613-618`;
   `src/libtriton/ast/astContext.cpp:944-953,971-990`.
7. Keep the original variable node alive throughout all aligned/byte
   allocations and return the outer variable after the final byte succeeds.
   Do not replace it with a nested operation's variable or an expression.
   There is no second physical write after byte installation. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:592-628`.

## Semantic traps and failure boundaries

- The initial address/size snapshot and the CPU's later read destination
  can differ when GET refreshes LEA or a mutable operand. Memory GET
  dispatch refreshes an existing LEA after each successful callback before
  clearing suppression. Preserve the old symbolization origin and byte
  positions separately from the live read operand and aligned-origin copy.
  Sources: `src/libtriton/callbacks/callbacks.cpp:211-229`;
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:584-586,600-601,617-624`.
- The reconstructed raw SET must not use ordinary Context memory writes:
  those writes concretize existing symbolic state after the physical write.
  Existing `write_physical` provides the required separation from
  `write_memory`/`sync_memory`. Sources:
  `src/libtriton/context/context.cpp:390-409`;
  `rust/arm-context-core/src/lib.rs:748-772`.
- GET and SET suppress recursive dispatch of their own concrete kind.
  Exceptions retain that suppression because reset follows the callback;
  symbolic simplification has no such suppression. Preserve subsequent
  retries and bounded cross-kind/nested symbolization. Sources:
  `src/libtriton/callbacks/callbacks.cpp:193-229,260-276`;
  `rust/arm-context-core/src/lib.rs:332-342,357-384,443-460`.
- Symbolic callbacks follow the existing FIFO edge-occurrence traversal,
  including returned-owner chains. Every staged expression reserves an ID
  before traversal and publishes only on success. No CPU, registry, graph,
  instruction or variable mutable borrow may span user code. Sources:
  `src/libtriton/engines/symbolic/symbolicSimplification.cpp:183-215`;
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:393-424`;
  `rust/arm-context-core/src/lib.rs:275-314`;
  `rust/ast-foundation-unit/src/port.rs:2240-2258`.
- Direct symbolization does not invoke assignment's root-width check.
  A callback's wrong-width bitvector root can therefore be successfully
  published and installed. In array mode, replacement of a STORE with a
  bitvector can install successfully and fail only when a later byte builds
  its STORE. Keep native error timing; do not introduce eager validation.
  STORE validates array sort, index width and an 8-bit stored value when
  constructing/updating that node. Sources:
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:597-625,1170-1178`;
  `src/libtriton/ast/ast.cpp:3142-3153`.
- Byte-table insertion is unconditional, even when ONLY_ON_SYMBOLIZED is
  enabled. That mode filters aligned-cache insertion only on this path.
  Array mode suppresses aligned allocation. Sources:
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:177-182,597-625,1137-1139`.
- Registries contain weak entries; byte tables, the aligned cache, current
  array, AST references and caller-retained handles supply strong ownership.
  Returning a variable handle does not keep its AST value alive if all
  callbacks replaced the original variable-bearing roots. Observe the exact
  dead-value error after function exit; retaining the temporary node through
  the operation matters independently of retaining the variable. Sources:
  `src/libtriton/includes/triton/symbolicEngine.hpp:75-90`;
  `src/libtriton/ast/astContext.cpp:1018-1039,1064-1087,1105-1114`.
- Array STORE's numeric index is converted to the captured array's current
  index width, initially GPR width. A symbolic callback can return an array
  with a different index width. Do not hard-code GPR width for numeric STORE
  construction. These indices can truncate addresses while the byte-table
  keys remain 64-bit. Test callback-supplied widths and address wraparound.
  Sources: `src/libtriton/ast/astContext.cpp:971-977`;
  `src/libtriton/ast/ast.cpp:3128-3132`.
- A full-width extract returns the same original node even without AST
  optimizations. Thus one-byte symbolization simplifies the variable node
  itself rather than a new extract wrapper; retaining its owner and exact
  identity matters. Source: `src/libtriton/ast/astContext.cpp:820-824`.

## Implementation seams and finite witnesses

The callback-free registry already separates memory symbolization into
variable creation, value synchronization, optional aligned allocation and
descending byte splitting. Its internal allocators do not dispatch Context
callbacks and must remain available for explicit seeding.
`rust/ast-foundation-unit/src/port.rs:1934-1995`.

Add narrowly scoped registry continuations for variable-node creation,
value validation/update, aligned installation, lazy-array retrieval and
installation, and completed byte installation as needed. Context should
perform each callback-bearing allocation through
`new_expression_with_callbacks` between these short borrows. A shared
memory-variable update seam should mirror the register updater's explicit
caller-held borrow errors rather than carrying a RefCell borrow across SET.
Sources: `rust/ast-foundation-unit/src/port.rs:1476-1529,2505-2541`;
`rust/arm-context-core/src/lib.rs:275-314,748-760,927-992`.

Witnesses should cover both ARM architectures; bitvector/aligned/array and
aligned+array mode combinations; ONLY_ON_SYMBOLIZED filtering; optimized
and unoptimized extracts; pre-existing owners; 1/2/4/64-byte accesses;
address wraparound; initial read and raw-write exceptions; nested
symbolization at read, write and symbolic stages; replacement roots,
null returns, late byte failures, mutable variables and owners, lazy-array
creation failures, independently consumed counters and post-return weak
AST value expiry. LEA witnesses should preserve the pre-GET address and
size snapshot separately from the refreshed read destination. Bounded
finite evidence cannot establish complete API/application equivalence.

Native allocation failure, counter wraparound, invalidated raw references,
inconsistent private state, unsupported forged metadata, cyclic graphs and
unbounded callback recursion remain outside the existing migration boundary.

## Primary-source inventory additions

Pin all sources cited above using the existing source-lock and previous
inventory, adding `src/libtriton/arch/memoryAccess.cpp` when the observer
uses constructor validation/operand metadata. The relevant native files
are context/context.cpp, engines/symbolic/{symbolicEngine.cpp,
symbolicVariable.cpp,symbolicSimplification.cpp}, callbacks/callbacks.cpp,
arch/arm/{aarch64/aarch64Cpu.cpp,arm32/arm32Cpu.cpp},
ast/{astContext.cpp,ast.cpp}, includes/triton/symbolicEngine.hpp and
arch/memoryAccess.cpp. Constructor width rules are in
`src/libtriton/arch/memoryAccess.cpp:24-42`.
