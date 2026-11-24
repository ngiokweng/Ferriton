# Instruction expression creation contracts

Research for the next bounded unit after ADR-059. The primary reference is
`rust/oracle-native/triton-pinned`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Locations below are relative to
that source root unless a Rust path is explicitly given. This document records
source facts and implementation implications; native characterization remains
necessary before implementation.

## Recommended next unit

Take direct ARM32/AArch64 **register and volatile expression creation**, their
instruction-attachment helper, and equivalent Context/scoped-view entry points
as one unit. They share expression allocation and instruction attachment, and
register creation exercises the existing raw-write callback and symbolic-owner
boundary. Defer memory creation and the operand-wrapper dispatcher together:
the dispatcher accepts both memory and registers, so exposing only its register
branch would leave a partially implemented public operation.

Native entry points are `SymbolicEngine::createSymbolicRegisterExpression` at
`src/libtriton/engines/symbolic/symbolicEngine.cpp:1116` and
`createSymbolicVolatileExpression` at `:1129`. Their Context methods simply
check symbolic-engine availability and forward at
`src/libtriton/context/context.cpp:821` and `:827`. `checkSymbolic` reports the
existing undefined-engine error at `:204`.

The proposed unit needs no new production dependency, graph, registry, solver,
LLVM component or unsafe ownership: the required graph factories, register
insertion/assignment, weak expression registry and instruction effect containers
already exist in `rust/ast-foundation-unit/src/port.rs`. That source is also the
binding-free core's library source, as configured by
`rust/ast-foundation-core/Cargo.toml`.

## Register creation: ordered effects

The native order is explicit in
`src/libtriton/engines/symbolic/symbolicEngine.cpp:1116`:

1. Save the next expression ID before any insertion or allocation.
2. Insert the supplied node into the destination's parent representation.
3. Allocate a register expression using the caller's comment.
4. Assign it to the CPU's canonical parent-register metadata.
5. Record the **original destination operand and supplied node** as the
   instruction's written-register effect.
6. Attach every live registered expression allocated since the saved ID, in
   increasing ID order, and return the instruction vector's last expression.

Insertion defaults to `zxForAssign=true`, declared in
`src/libtriton/includes/triton/symbolicEngine.hpp:133`. Its definition at
`src/libtriton/engines/symbolic/symbolicEngine.cpp:1051` first resolves the
parent, passes flags through unchanged, preserves parent bits for byte/word
destinations, and zero-extends the supplied node to parent width for destination
sizes 4/8/10/16/32/64. AArch64 `wN` therefore zeros the upper `xN` bits. Flags
take the pass-through branch before the size switch. The byte/word preservation
branches call ordinary `getRegisterAst(parent)`; those reads can dispatch a
concrete read callback, but do not independently add instruction read effects
(`:1062`, `:1083`, `:928`). Larger-size zero extension uses the **node's** width
to compute the extension amount, not the destination width (`:1107`).

Existing Rust `insert_register_node` at
`rust/ast-foundation-unit/src/port.rs:2276` implements these branches and accepts
the explicit zero-extension choice. Existing `symbolize_register` invokes it
with `false` at `:2227`; retain that operation's existing behavior. New creation
must use the native assignment choice rather than copy the symbolization call.

Native parent assignment (`src/libtriton/engines/symbolic/symbolicEngine.cpp:1144`)
first obtains the expression root, rejects a non-parent destination and rejects
a root width unequal to the parent width. Only after those checks does it set
the expression's register kind and origin. Immutable registers retain that
expression metadata but receive no symbolic owner and no physical write.
Mutable registers install their symbolic owner **before** synchronizing physical
state. Existing `assign_register_expression` at
`rust/ast-foundation-unit/src/port.rs:2175` already mirrors this preparation and
returns `Option<BigUint>` for caller-controlled physical synchronization.

Consequently a later callback/write failure retains the allocated expression
and installed symbolic owner, while no written effect or new instruction-vector
attachment has yet occurred. The native registry keeps weak references; a failed
immutable assignment or failure before ownership can leave an allocated ID with
an expired weak entry. Characterization must observe ID consumption and liveness,
not assume transactional rollback (`symbolicEngine.cpp:393`, `:1116`, `:1144`).

## Raw write callbacks and reentrancy

`assignSymbolicExpressionToRegister` calls the **architecture** setter at
`src/libtriton/engines/symbolic/symbolicEngine.cpp:1164`. It does not call the
Context concrete setter. CPU setters validate the value, run the write callback,
then mutate physical register storage
(`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:977`;
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:715`). The callback therefore sees the
new symbolic owner and old physical value. It receives the canonical parent
register and the prepared parent value. The final physical write uses the value
evaluated before callback execution; callbacks can change live AST variables or
symbolic ownership without changing that already computed write argument.

Do not implement this by calling existing `ArmContext::write_register`:
`rust/arm-context-core/src/lib.rs:273` explicitly concretizes symbolic ownership
after its write. Creation needs the same callback dispatch and raw CPU write
without that concretization. Callback-free `RegisterState` methods likewise do
not dispatch callbacks by contract
(`rust/architecture-values-unit/src/port.rs:92`). The Context orchestration must
release all CPU/registry borrows before dispatch, then resume its stages after
callback completion. This follows the existing read implementation's scoped
borrowing model (`rust/arm-context-core/src/lib.rs:350`).

Native write dispatch suppresses recursive callbacks of its own kind. A thrown
callback leaves suppression set because reset follows the callback call
(`src/libtriton/callbacks/callbacks.cpp:283`). Existing
`ArmContext::dispatch` at `rust/arm-context-core/src/lib.rs:227` preserves this
sticky error behavior. Reuse it; do not add cleanup that resets suppression on
failure. Other callback kinds remain independently enabled.

Callbacks may allocate expressions, replace the register owner, remove an
expression from the registry or update variable values through existing APIs.
The native outer operation does not restore its symbolic owner after callback
completion. It does perform its already prepared physical write and later
written-effect publication. Thus final physical and symbolic values can differ
under deliberate callback mutation without implying a port bug
(`symbolicEngine.cpp:1144`; CPU setter locations above).

## Attachment, identity and metadata

`addSymbolicExpressions` at
`src/libtriton/engines/symbolic/symbolicEngine.cpp:310` walks IDs from the saved
start to the current unique-ID counter. An ID is eligible only when registered
and its weak reference still has a strong owner (`:1219`). This includes live
expressions created reentrantly by callbacks, and excludes removed or dead
expressions. Preserve increasing ID order; the hash map's iteration order is
irrelevant. Returning only the primary expression is incorrect: the helper
returns `inst.symbolicExpressions.back()`, which can be a callback-created later
expression. The loop's bound is the current counter, not a snapshot taken before
callbacks.

`Instruction::addSymbolicExpression` writes current instruction text and address
into each expression, then appends the **same owner** to its public vector
(`src/libtriton/arch/instruction.cpp:358`). It does not clone expression contents,
deduplicate vector entries, recompute instruction taint, or update old vector
entries not traversed by this attachment. Existing Rust
`Instruction::add_symbolic_expression` at
`rust/ast-foundation-unit/src/port.rs:3392` already does the metadata writeback
and append. Use this method rather than directly pushing into `expressions_mut`.
Written-register effects retain existing effect-set identity and ordering
(`src/libtriton/arch/instruction.cpp:253`;
`rust/ast-foundation-unit/src/port.rs:3352`). ADR-029's allocator-dependent tie
ordering exclusion continues to apply.

With AST optimizations enabled, `newSymbolicExpression` can allocate additional
volatile expressions for a nested SX/ZX payload before the requested expression.
It rewrites the original extension's child to reference them and prefixes their
comments with `Extended part - ` recursively
(`src/libtriton/engines/symbolic/symbolicEngine.cpp:393`). Existing Rust
`SymbolicRegistry::new_expression` at
`rust/ast-foundation-unit/src/port.rs:2400` already implements that behavior.
Attachment must include those live generated expressions and stamp each one.
Variable/reference extension children bypass this extra allocation.

Native removal concretizes the expression's origin and erases its registry ID
(`src/libtriton/engines/symbolic/symbolicEngine.cpp:428`). An outer callback that
removes every new eligible ID can make attachment append nothing; `back()` then
returns a preexisting vector entry if present. Calling `back()` on an empty
vector is undefined native behavior. Do not silently invent a portable success
result for that empty-vector case. Null AST dereferences, arbitrary malformed
private native states and ID-counter wraparound also need an explicit supported
domain rather than accidental Rust panic behavior.

## Volatile creation

`createSymbolicVolatileExpression` saves the start ID, allocates with kind
`VOLATILE_EXPRESSION` and caller comment, then uses the same attachment helper
(`src/libtriton/engines/symbolic/symbolicEngine.cpp:1129`). It does not assign a
register/memory owner, synchronize physical storage or add a write/store effect.
Ordinary construction starts untainted, address `UINT64_MAX`, and default
origins (`src/libtriton/engines/symbolic/symbolicExpression.cpp:25`); instruction
attachment subsequently sets its address/disassembly. Live ownership after the
call comes from the instruction vector and returned handle. AST optimization
generated expressions obey the same attachment rules as register creation.

## Additional native witnesses and Rust API boundary

The source-derived review found extra public custom-register rules before
implementation. CPU `isFlag` classifies the register ID
(`src/libtriton/arch/architecture.cpp:96`,
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:234`,
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:145`). The current Rust width-one
shortcut cannot substitute for this predicate on a constructed GPR. Native
byte insertion places every nonzero-low destination in the middle byte;
word insertion always places the input in the low word
(`symbolicEngine.cpp:1075`, `:1083`). The generalized Rust offset helper
must not be reused unchanged for those operands. Canonical parent metadata
controls mutability, including when the public operand has a foreign/invalid
own ID and a valid local parent (`symbolicEngine.cpp:1052`, `:1121`, `:1159`).

Separate supplemental native witnesses confirm these rules, zero-width
INTEGER/STRING/ARRAY/COMPOUND volatile roots, late instruction metadata,
independent instruction/expression taint and same-owner mutation through
duplicate attachment slots. See
[the plan](../instruction-expression-plan.md) and
[supplemental evidence](../instruction-expression-planning/supplemental-results.json).
The initial observer and independent model remain frozen.

For new Context/scoped-view creation methods, a standard shared
`Rc<RefCell<Instruction>>` target permits safe same-instruction callback
inspection and nested attachment. Borrow only at publication/attachment
stages; never hold a borrow across callback dispatch. Direct callback-free
registry methods can continue accepting `&mut Instruction`. This is an API
design choice for review, not an implemented change or a new graph owner.

## Deferred memory and wrapper contracts

The wrapper dispatcher at
`src/libtriton/engines/symbolic/symbolicEngine.cpp:968` accepts only memory and
register operands and raises the exact invalid-operand error for immediates.
It should follow memory creation in the plan, using the same complete behavior
for direct and wrapped destinations.

Memory creation at `:979` has a separate staged contract:

1. Optionally allocate/cache an aligned optimization expression (only outside
   array mode), then reset the attachment start ID to exclude this expression
   and any allocations it caused.
2. Split/store bytes from highest offset to lowest. Each expression comment is
   `Byte reference - ` plus caller comment; byte origins use wrapped concrete
   addresses. Array mode builds a STORE chain using LEA plus offset, optionally
   concretizing indexes when `SYMBOLIZE_STORE` is disabled.
3. Publish implicit valid segment/base/index register reads, sequentially.
4. Publish the store effect using original memory metadata and supplied node.
5. Run raw CPU memory synchronization, including its write callback.
6. Allocate an `Original memory access - ` expression with original memory
   origin, attach the live ID range, and return the last attached expression.

These stages retain partial symbolic-byte, aligned-cache, array-root and input
effects on later errors. The aligned cache's `ONLY_ON_SYMBOLIZED` decision occurs
inside cache insertion, not before expression allocation (`:177`). Array-root
initialization can itself allocate a volatile expression (`:383`). Raw memory
setters snapshot concrete address/size/value before callbacks and write only
after validation/dispatch (`aarch64Cpu.cpp:940`; `arm32Cpu.cpp:678`). An oversized
node may produce byte-table changes before the eventual concrete-write size
error. Existing `assign_memory_expression` checks exact width **before** splitting
and uses fixed-address array stores with different comments, so it cannot simply
replace creation (`rust/ast-foundation-unit/src/port.rs:1902`).

Memory creation is therefore deferred as its own cohesive native-characterized
unit. Keep segment arithmetic, instruction execution/IR, simplification callback
registration, callback-list/lifecycle mutation, solver/LLVM decisions and source
activation outside the proposed register/volatile unit.
