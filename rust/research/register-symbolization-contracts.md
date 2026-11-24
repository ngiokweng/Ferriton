# Callback-aware register symbolization contracts

This research supports the bounded planning checkpoint after ADR-069. Native
source pin: `0ff0315021c416995e169334b25eb84f818caaeb`. Native paths below are
relative to `rust/oracle-native/triton-pinned/`; line numbers refer to that
pin. Rust paths and line numbers describe the existing ADR-069 workspace.
These are source-derived contracts, with finite native observations recorded
separately by the planning observer.

## Recommended boundary

Add callback-aware `ArmContext::symbolize_register` and the corresponding
scoped `CallbackContext::symbolize_register`, returning the existing
`VariableHandle`. Preserve the existing explicit
`symbolize_register_without_callbacks` seeding API and standalone registry
helper unchanged. Reuse the variable registry, AST graph, insertion helper,
staged expression allocator, canonical assignment and raw-write continuation;
no additional production crate or dependency is needed. This is a direct
Context operation, with no instruction effects or attachment sweep.

The native Context only checks symbolic-engine availability and forwards to
the engine. The engine returns the newly created symbolic variable, rather
than the expression or any later nested owner's identity. Sources:
`src/libtriton/context/context.cpp:737-739`;
`src/libtriton/includes/triton/context.hpp:499`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:632-658`.

## Native stages and observable state

1. Resolve the canonical parent using the supplied register's parent ID,
   copy the supplied register's bit width, and read its concrete value with
   GET callbacks enabled. Parent resolution can throw before any callback.
   Concrete callbacks run before the CPU reads physical storage. The explicit
   invalid-parent and supplied-register mutability checks follow that read;
   immutable-register attempts can therefore invoke GET callbacks first.
   Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:632-641`;
   `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:329-334,646-654`;
   `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:209-218,635-642`.
2. Reserve a variable ID by incrementing the variable counter, construct a
   REGISTER variable with the supplied register ID as origin and supplied
   bit width, and immediately publish its weak registry entry. Variable
   construction errors consume that ID. Create the variable AST node, whose
   initial value is zero. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:644,663-672,377-378`;
   `src/libtriton/engines/symbolic/symbolicVariable.cpp:18-35`;
   `src/libtriton/ast/astContext.cpp:1018-1039`.
3. Insert that variable node into the canonical parent with
   `zxForAssign=false`. Flags return the node directly. Byte/word registers
   read the parent's AST; larger supported register sizes read it only when
   the parent is wider. Such reads still dispatch the concrete GET before
   looking up the symbolic parent owner, so a read callback can replace the
   owner selected for insertion. High bits are preserved, rather than
   unconditionally zero-extended as in instruction register assignment.
   At this extra read, the new variable exists and its AST value is still
   zero, while no outer expression ID has been reserved. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:647,928-938,1051-1111`.
4. Set the variable's concrete value to the value captured in stage 1.
   Validate it against the variable width, update the AST value and parents,
   then resolve the canonical register for the variable's origin ID and
   perform the first raw SET. That SET uses canonical register metadata,
   even if the supplied register metadata was forged or decorated. Its
   callback sees the already published variable and its updated value,
   with no outer expression ID yet reserved. A throwing callback preserves
   the AST-value update and any nested changes, while skipping the physical
   write. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:650,1316-1331`;
   `src/libtriton/ast/astContext.cpp:1075-1087`;
   `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:977-985`;
   `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:715-723`.
5. Allocate the REGISTER expression using the inserted root, empty comment
   and the normal staged allocator. AST optimization may first create an
   extension auxiliary for a ZX/SX child that is neither REFERENCE nor
   VARIABLE. Reserve the outer expression ID only after auxiliary handling;
   run symbolic simplification, then publish the weak expression owner only
   on success. The variable is already visible and has its captured value
   throughout these symbolic callbacks. Nested allocations and nested
   symbolization can consume both independent counters. A failure consumes
   each ID already reserved and retains completed nested state. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:653,393-424`.
6. Validate the returned expression root against the canonical parent,
   change its type/origin, and install it as the symbolic parent owner.
   Evaluate its root before invoking the second raw SET, this time on the
   canonical parent. Thus a successful ordinary symbolization performs two
   raw SETs, and the second callback sees the new owner installed. A callback
   can replace/remove that owner or alter its AST; the physical write still
   uses the already captured evaluated value. An exception preserves owner
   installation and callback changes while skipping that physical write.
   Return the outer variable only if this entire stage succeeds. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:656-658,1143-1165`;
   CPU raw SET sources in stage 4.

The operation does not call instruction-associated creation. No instruction
read/write effect, metadata update or live-ID attachment is implicit in
`symbolizeRegister`; a callback may explicitly perform those separate APIs.
Source: `src/libtriton/engines/symbolic/symbolicEngine.cpp:632-658`.

## Ownership and callback traps

The insertion root's lifetime differs from ADR-069. Native symbolization binds
`const SharedAbstractNode& tmp` at `symbolicEngine.cpp:647`; that temporary
owner survives both raw writes and assignment until return or unwinding.
Preserve it across callbacks even if simplification returns a different root.
Copying instruction creation's early `drop(root)` would change observable
weak liveness during the final SET. Compare current instruction creation:
`rust/arm-context-core/src/lib.rs:540-542`.

Variable registries hold weak pointers. A VariableNode strongly owns its
symbolic variable, while the AST value mapping holds a weak node alongside
its value. A retained returned variable can remain live after its AST node
dies; `getConcreteVariableValue` then reports the dead AST-variable error.
Likewise, a successful replacement root that omits the variable can leave a
concrete, unsymbolized parent expression even though the outer variable is
returned. A failed outer operation may leave an expired weak variable entry,
unless a callback explicitly retained the variable/node. Enumeration cleans
expired entries, changing later ID lookup from "dead" to "unregistered".
Sources: `src/libtriton/includes/triton/symbolicEngine.hpp:72-75`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:236-246,271-288,1311-1312`;
`src/libtriton/ast/ast.cpp:3339-3347`;
`src/libtriton/ast/astContext.cpp:1064-1087,1105-1114`.

GET/SET callbacks suppress reentry through the native concrete-kind guards.
Those guards clear after a callback returns normally; a callback exception
leaves its guard set, including on a later retry. Symbolic callbacks have no
such suppression. They run in registration order, each receiving its
predecessor's returned owner; a null return is rejected immediately. The
existing simplifier then traverses returned-root edges breadth first, without
deduplicating shared children. Sources:
`src/libtriton/callbacks/callbacks.cpp:193-202,237-249,283-295`;
`src/libtriton/engines/symbolic/symbolicSimplification.cpp:183-217`.

CPU concrete reads use register IDs to select physical storage, while some
symbolic validation uses supplied widths. In particular, custom narrow ARM32
metadata retaining an `r0` ID still reads the full `r0` value, which can exceed
the variable width before its first SET. Canonical AArch64 `w0` and scalar
vector aliases use their native slice. Do not mask a captured value merely to
avoid the native width failure. Sources:
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:635-664`;
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:646-926`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:1316-1322`.

## Exact failures to distinguish

These messages are native contracts where their source paths are reachable:

- `SymbolicEngine::symbolizeRegister(): Invalid register id` and
  `SymbolicEngine::symbolizeRegister(): This register is immutable`
  (`symbolicEngine.cpp:637-641`). Earlier canonical parent lookup or concrete
  read can reject an invalid ID before the explicit check is reached.
- `SymbolicEngine::insertSubRegisterInParent(): Invalid register size.`
  (`symbolicEngine.cpp:1111`). A variable ID is already consumed at this point.
- `SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable.`
  (`symbolicEngine.cpp:1322`). The variable/node already exist; no outer
  expression ID has yet been reserved.
- `Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node.`
  (`callbacks.cpp:200`). The outer expression ID has been consumed.
- `SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register.`
  (`symbolicEngine.cpp:1154`). Allocation succeeded, but assignment has not
  installed the owner; weak expression lifetime depends on retained handles.
- `SymbolicEngine::getSymbolicVariable(): Unregistred symbolic variable.` and
  `SymbolicEngine::getSymbolicVariable(): This symbolic variable is dead.`
  (`symbolicEngine.cpp:239,246`). Preserve the native spelling.
- `AstContext::getVariableValue(): This symbolic variable is dead.`
  (`astContext.cpp:1111`). A live variable handle does not guarantee a live AST.

Callback-thrown messages propagate unchanged. Constructor allocation failure,
ID wraparound, invalid private state, native invalidated references, cyclic
graphs and nonterminating callback recursion should remain excluded rather
than represented as ordinary matching results. Native `make_shared` and
mutable raw references do not provide a stable portable allocation-failure
or reference-invalidating contract; the accepted slice should preserve the
existing lifecycle-mutation boundary. Sources:
`symbolicEngine.cpp:633-658,664-672,1144-1164` and the constructor/allocation
sites cited above.

## Rust implementation seams

The binding-free AST core is compiled from
`rust/ast-foundation-unit/src/port.rs`, as declared by
`rust/ast-foundation-core/Cargo.toml:9-12`. Its existing
`SymbolicRegistry::symbolize_register` is callback-free and presently updates
the variable AST directly, then performs only the final physical parent
write (`port.rs:2465-2500`). It cannot be made callback-aware by holding its
mutable registry borrow across user code. Keep that established helper and
the `_without_callbacks` APIs intact (`rust/arm-context-core/src/lib.rs:937-946,1158-1165`).

The new Context method can take short registry borrows to allocate the
variable and obtain its AST context, release them before preservation reads,
update the variable node, dispatch the first validated raw canonical-origin
write, run `new_expression_with_callbacks`, then briefly reacquire registry
state for canonical assignment before the second raw write. Reuse existing
`insert_register_ast_with_reader` with `zx_for_assign=false`. Keep the root
and variable handles alive until function exit. Never hold registry, CPU,
AST `RefCell` guards or callback-list borrows across user code. Existing seams:
`rust/ast-foundation-unit/src/port.rs:2438-2462,2632-2645,2834-2855`;
`rust/arm-context-core/src/lib.rs:275-313,357-407,517-562`.

Both writes must bypass `ArmContext::write_register`, whose successful write
also concretizes the current symbolic owner (`lib.rs:410-429`). Native
`Architecture::setConcreteRegisterValue` used by this operation only forwards
to the CPU (`src/libtriton/arch/architecture.cpp:354-357`).

## Suggested finite evidence

Characterize both ARM targets; canonical parents, flags and supported child
aliases; immutable rejection; no and pre-existing symbolic state; optimized
and unoptimized roots. Record both successful SET stages separately, initial
and preservation GETs, variable/expression visibility and next-counter probes.
Exercise initial/read-insertion failure, first/final-write failure, null and
wrong-width symbolic returns, replacement-root liveness, nested volatile and
nested symbolization at each callback stage, dropped nested owners, physical
mutation with captured final writes, and retries after concrete callback
exceptions. Add explicit assertions for the source-derived stages above;
retain unchecked AST traversal fields only as native regression evidence.
Preserve all historical recordings, source locks, dirty work and verifier
boundaries. These finite witnesses do not establish complete public API or
whole-application equivalence.
