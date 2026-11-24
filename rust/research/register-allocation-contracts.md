# Register-expression allocation callbacks

Research for the next bounded unit after ADR-067. Native source pin:
`0ff0315021c416995e169334b25eb84f818caaeb`. All C++ paths below are relative
to `rust/oracle-native/triton-pinned/`; line numbers describe that pin. Rust
line numbers describe the existing ADR-067 implementation before this unit.

## Recommended boundary

Extend instruction-associated `Context::createSymbolicRegisterExpression`
and the register arm of `Context::createSymbolicExpression` so their REGISTER
allocation and optimization-extension auxiliaries use the callback-safe
allocator already established by ADR-067. Reuse both ARM CPUs, the existing
graph, registry, scoped callback view, raw-register write continuation and
live-ID instruction attachment. No new production dependency is needed.

Keep callback-free registry helpers as such. `symbolizeRegister` is a later
unit: it includes concrete-read callbacks before validation, variable-ID
allocation, preservation insertion, setting the variable's concrete value
before symbolic callbacks, and assignment after expression publication. Its
independent variable/expression lifetime and failure states deserve separate
witnesses. Memory, array, aligned and concretization allocation also remain
separate. Sources: `src/libtriton/context/context.cpp:821-823`,
`src/libtriton/engines/symbolic/symbolicEngine.cpp:632-658,968-974,1116-1124`;
current Rust `rust/arm-context-core/src/lib.rs:517-567,613-626,935-943`.

## Native order and consequences

1. The Context checks symbolic-engine availability before entering the
   constructor. The constructor snapshots `uniqueSymExprId` before register
   insertion. This includes IDs allocated by insertion's implicit read
   callbacks in the eventual sweep. Source:
   `src/libtriton/context/context.cpp:821-823`;
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:1116-1120`.
2. Insert the input into its canonical parent. Flag classification is by
   architecture register ID. Byte and word insertion reads the parent AST;
   the parent read always calls the concrete CPU getter before selecting the
   current symbolic owner. A read callback can therefore replace the parent
   symbolic owner before insertion chooses it. This implicit read uses the
   non-instruction overload, so it does not itself add instruction read
   effects. Byte placement treats low=0 specially and every nonzero low as
   the native high-byte slot; word placement uses the native low word.
   Assignment of the larger supported sizes zero-extends from node width to
   parent width, while symbolization instead preserves parent high bits.
   Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:928-938,960-963,1051-1111`.
3. Create the REGISTER expression through the normal allocator. Under
   AST_OPTIMIZATIONS, a ZX/SX value child that is neither REFERENCE nor
   VARIABLE is recursively allocated as VOLATILE with
   `"Extended part - " + comment`, then replaced in the extension by a
   REFERENCE. Only after successful auxiliary creation does the outer ID get
   reserved. Each allocation reserves its own ID before simplification;
   successful simplification publishes a weak registry entry. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:393-424,1116-1120`.
4. Simplification is the existing returned-owner, FIFO edge-occurrence walk.
   Callbacks are ordered, each receiving its predecessor's returned owner.
   Null returns fail immediately. Symbolic callbacks have no concrete-kind
   recursion suppression. Root replacement can change expression width;
   assignment validation happens later. Auxiliary failure may consume its
   reserved ID before any outer ID exists; outer failure consumes the outer
   ID while preserving nested successful state and prior input mutation.
   Sources: `src/libtriton/callbacks/callbacks.cpp:193-202`;
   `src/libtriton/engines/symbolic/symbolicSimplification.cpp:183-217`;
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:404-423`.
5. Resolve the canonical parent for assignment after allocation. Validate
   parent identity, then exact final expression width. Set REGISTER type and
   origin before the mutability test. Mutable parents install the new owner
   into `symbolicReg`, evaluate its current AST and invoke the raw CPU setter.
   Immutable parents still acquire type/origin and can be attached, but skip
   owner installation and concrete write callbacks. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:1121,1143-1165`.
6. The raw setter validates the captured value before dispatching write
   callbacks and performs the physical write afterward. Thus callbacks see
   the installed symbolic owner and previous physical value. A callback can
   change/remove/replace that owner or its AST, but the physical write still
   uses the value already evaluated before callback entry. Callback failure
   preserves prior symbolic installation and callback mutations, skips the
   final physical write and leaves native concrete-kind suppression set.
   Nested writes of the same kind suppress their callbacks; symbolic
   simplification inside nested creation remains unsuppressed. Sources:
   `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:977-985`;
   `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:715-723`;
   `src/libtriton/callbacks/callbacks.cpp:283-295`.
7. Only after assignment and its raw write succeed does the instruction add
   the original `(reg, node)` written effect. It uses the original input
   owner, which can have been mutated by extension rewriting or callbacks;
   it does not substitute a separately returned replacement root. Then sweep
   all currently live registry IDs from the initial counter to the current
   counter in ascending order. Nested owners already attached by nested
   calls are attached again. Per attachment, current instruction text and
   address overwrite expression metadata. Return the actual vector tail,
   which may be a later nested expression rather than the REGISTER owner.
   Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:310-317,1121-1124`;
   `src/libtriton/arch/instruction.cpp:253-255,358-363`.

The registry contains weak owners. An auxiliary no longer retained by the
final returned AST can expire before attachment; an explicit registry removal
can exclude a still-live expression. Existence uses registry membership plus
strong-count liveness. Expired lookup erases its entry and reports the native
unavailable error; an unpublished reserved ID reports not found. Sources:
`src/libtriton/engines/symbolic/symbolicEngine.cpp:450-461,1219-1226`.

## Rust ownership boundary

The existing `ArmContext::create_register_expression` already releases
registry, CPU and instruction borrows before implicit read and raw write
callbacks. Its outstanding gap is the callback-free allocation at
`rust/arm-context-core/src/lib.rs:540-545`. Route this point through
`new_expression_with_callbacks(Some(&root), 1, comment)` (currently
`rust/arm-context-core/src/lib.rs:275-313`), then reacquire state briefly for
assignment. Preserve the initial counter snapshot before insertion. The
existing `assign_register_expression` returns the captured concrete value
instead of writing it, which permits the current raw-write continuation to
remain unchanged. Sources: `rust/arm-context-core/src/lib.rs:517-567`;
`rust/ast-foundation-unit/src/port.rs:2438-2462`.

Do not carry `RefCell` AST/expression/instruction guards, state references or
callback-list borrows across symbolic callbacks. Clone handles, not graphs.
Reacquire instruction state after callbacks, so nested attachments and live
metadata remain visible. Existing staged allocation and attachment helpers
already provide the needed operations; keep callback-free registry seeding
and standalone registry construction unchanged. Sources:
`rust/ast-foundation-unit/src/port.rs:2240-2274,2290-2306`;
`rust/arm-context-core/src/lib.rs:275-313,357-384,466-477,517-567`.

Because lifecycle changes during dispatch and externally mutating the
borrowed operand are excluded, canonical parent metadata remains stable
during callbacks in the accepted slice. Native nevertheless resolves the
assignment parent after allocation; avoid treating an arbitrary callback's
private cached metadata as the assignment destination.

## Required finite witnesses

Freeze both ARM architectures, direct and OperandWrapper register dispatch,
ordinary parent/flag/immutable destinations, AArch64 W-to-X zero extension,
safe custom byte/word insertion and pre-existing instruction owners. Combine
symbolic callbacks with parent read and raw parent write callbacks, checking
both trace order and observed counter/publication/physical/symbolic state.

Include identity and root replacement; wrong-width replacement; null or
throwing symbolic callbacks; extension auxiliary callbacks and mutation;
bounded nested volatile/register creation on the same instruction; successful
nested allocation retained after outer failure; nested allocations that die;
pre-existing owner replacement during implicit reads; callback metadata
changes; owner removal/replacement during raw writes; captured concrete value
despite AST mutation; repeated attachments and actual-tail return. Assert
that earlier side effects survive each failure and that failed concrete
callbacks stay suppressed on a subsequent call.

Keep allocation failure, ID wraparound, native null dereferences with
optimizations, a final empty instruction vector, inconsistent private engine
state, callback-list/lifecycle mutation, graph cycles and nonterminating
callback recursion outside the native defined-behavior corpus. Empty-vector
tail is undefined at native `symbolicEngine.cpp:317`; Rust's existing explicit
ownership/empty-tail errors should remain documented rather than forced to
imitate undefined behavior. Finite witnesses establish only their asserted
invariants and exact recorded observations, not complete API equivalence.
