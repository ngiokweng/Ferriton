# Callback-aware memory-area symbolization contracts

Research for the bounded continuation after ADR-073. Native source pin:
`0ff0315021c416995e169334b25eb84f818caaeb`. Native paths below are relative
to `rust/oracle-native/triton-pinned/`. Source statements are separate from
finite observer evidence and do not claim complete API equivalence.

## Recommended scope and API

Add `ArmContext::symbolize_memory_area(address: u64, size: usize)` and the
corresponding scoped `CallbackContext` method, both returning
`Result<(), String>`. Reuse the existing callback-aware single-access
operation for every byte and preserve the callback-free registry API.
No new production dependency or expression allocator is required.

The native area overload exists in C++, returns `void`, and has no alias
argument or variable collection result. Context checks symbolic-engine
availability before delegation. The engine then visits offsets in ascending
order and calls direct symbolization on a fresh one-byte MemoryAccess with
the default empty alias; its returned variable is discarded immediately.
Sources: `src/libtriton/includes/triton/context.hpp:492-496`;
`src/libtriton/context/context.cpp:204-206,725-733`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:575-578`;
`src/libtriton/includes/triton/symbolicEngine.hpp:268-272`.

The native Python binding only accepts a MemoryAccess and optional string
alias, and always returns a SymbolicVariable. It does not expose the area
overload. Its TypeError on an integer first argument is not the C++ area's
behavior. Characterize the area operation through a C++ observer, using the
established Python/JSON facade only as verification transport. Source:
`src/libtriton/bindings/python/objects/pyTritonContext.cpp:3256-3276`.

Existing Rust has a callback-free ascending area loop on SymbolicRegistry;
calling it from Context would bypass the newly ported callbacks. Reuse
`ArmContext::symbolize_memory` instead. The current scoped direct method
already delegates to the owning Context, so the area counterpart should
follow that same ownership boundary. Sources:
`rust/ast-foundation-unit/src/port.rs:1953-1965`;
`rust/arm-context-core/src/lib.rs:925-985,1149-1155`.

## Loop contract and observable stages

1. Check Context symbolic-engine availability even for size zero. An
   uninitialized Context fails before entering the engine loop. With a valid
   engine, zero bytes consume no IDs, dispatch no callbacks and construct
   no memory operand. Sources:
   `src/libtriton/context/context.cpp:204-206,731-733`;
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:575-578`.
2. Visit `address + offset` in ascending offset order, constructing a fresh
   undecorated one-byte operand on each iteration. Address arithmetic is
   unsigned 64-bit, including ARM32: address wraparound does not truncate
   byte-table keys to the ARM32 GPR width. Native size is `std::size_t`.
   Rust should use `wrapping_add` with the same typed u64 address boundary.
   Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:575-578`;
   `src/libtriton/includes/triton/tritonTypes.hpp:42,106`.
3. Complete that byte's entire direct operation before starting the next:
   callback-aware GET; consume/weak-publish its new 8-bit MEMORY variable;
   update its concrete AST value; callback-aware raw SET at the captured
   original byte address; optional aligned allocation; one byte expression,
   using a STORE and lazy array allocation when array mode is enabled.
   No whole-range read, wide variable, coalesced write or batched symbolic
   allocation is equivalent. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:583-628,1316-1340`.
4. Drop that iteration's returned variable before constructing the next
   operand. Do not retain a vector of successful variables internally:
   their lifetime is observable when symbolic callbacks remove variable
   roots. Registry maps hold weak entries; memory owners, AST references
   and caller-held handles independently determine lifetime. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:577,628`;
   `src/libtriton/includes/triton/symbolicEngine.hpp:74-90`;
   `src/libtriton/ast/astContext.cpp:1105-1114`.
5. Stop at the first exception. Completed earlier bytes, nested mutations
   and consumed IDs remain. The loop has no rollback or cleanup/recovery
   block. GET failure precedes variable allocation; raw SET failure follows
   it; symbolic failure follows the physical write and expression-ID
   reservation, but precedes successful expression publication. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:575-578,583-625,393-424,663-672`.

## Inherited semantic traps

- A one-byte full-width extract returns the original variable node even
  without AST optimizations. Thus one-byte and area symbolization callbacks
  see VARIABLE roots rather than a new EXTRACT wrapper; aligned and byte
  allocations can simplify the same original node independently. Source:
  `src/libtriton/ast/astContext.cpp:820-823`.
- GET callbacks run before the CPU reads the live operand's address/size.
  A mutable callback can redirect the read or change its width while the
  variable remains 8 bits with the original loop address. Oversized captured
  values then fail at variable-value validation, after consuming the variable
  ID and before SET. The next iteration creates another fresh one-byte
  operand, regardless of the previous temporary's mutation. Sources:
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:577,584-595,1316-1326`;
  `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:615-630`;
  `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:604-619`.
- GET and SET suppress recursive dispatch of their own concrete kind;
  symbolic simplification does not. A concrete callback exception leaves
  its suppression flag set because reset follows the call. After a failed
  area call, retry behavior must retain that state. Nested bounded area
  calls through the scoped Context must release all interior mutable state
  borrows before user callbacks. Sources:
  `src/libtriton/callbacks/callbacks.cpp:193-202,211-229,260-272`;
  `rust/arm-context-core/src/lib.rs:927-981`.
- Each raw SET uses the captured physical value even if its callback mutates
  the newly published variable. It does not concretize existing symbolic
  owners. Later bytes observe concrete mutations made by preceding callbacks.
  Keep the existing direct operation's raw-write separation. Sources:
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:595,1316-1340`;
  `rust/arm-context-core/src/lib.rs:939-945`.
- Aligned mode without array mode allocates an aligned expression before
  the byte expression. ONLY_ON_SYMBOLIZED can filter the aligned owner but
  not byte-table insertion. In array mode, lazily initialized ARRAY and
  every STORE participate in symbolic callbacks; numeric indices use the
  current array's index width, while byte-table origins remain u64.
  Direct symbolization adds no eager assignment-width check. Sources:
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:177-182,383-388,597-625`;
  `src/libtriton/ast/astContext.cpp:971-977`.
- Empty aliases remain empty metadata even though display names use unique
  `SymVar_<id>` names. Variable and expression counters are independent and
  nested callback operations can interleave both. Weak registry membership
  can disappear between byte iterations if no root or retained handle owns
  the previous variable. Sources:
  `src/libtriton/engines/symbolic/symbolicEngine.cpp:271-294,411-424,575-589,663-672`;
  `src/libtriton/engines/symbolic/symbolicVariable.cpp:18-35`.

## Finite characterization priorities and exclusions

Cover both ARM targets; valid zero/one/multiple-byte and wrapping areas;
uninitialized zero-length error precedence; missing concrete bytes; all
bitvector/aligned/array combinations; ONLY_ON_SYMBOLIZED and AST optimization
flags; previous owners and array state; callback traces across byte
boundaries; selected first/middle/last-byte GET, SET and symbolic failures;
retry after suppression; bounded same/cross-kind reentry; callback mutations
of later bytes; constant and wrong-sort symbolic replacements; weak-variable
expiry and explicitly retained handles; empty aliases; consumed counter gaps.
Keep prior direct symbolization evidence unchanged and reuse it for inherited
intra-byte semantics rather than claiming a few loop witnesses prove them all.

Keep callback-list/mode/Context lifecycle mutation, other instruction or
concretization allocation hooks, BasicBlock simplification, ARM execution/IR,
segment arithmetic, solver and LLVM outside this unit. Retain prior exclusions
for allocation failure, ID-counter wraparound, unsupported forged metadata,
inconsistent private state, invalidated raw references, cyclic graphs and
unbounded callback recursion. Finite evidence cannot prove unbounded area
sizes or complete application equivalence.

## Primary-source SHA-256 inventory

All files below were hashed from the pinned checkout during this research.
The implementation planner should include every source it uses in its own
frozen inventory; this table does not modify the existing source lock.

```text
be54fe36ef109005a64f0c4e46b571cb1c137cd22428877676afcfd1201e2f8f src/libtriton/context/context.cpp
32394b81fc7353d1c7f2279cd6dbebf08f0b23035e93f9b0a9c165c4436665d6 src/libtriton/includes/triton/context.hpp
8f99a1f616880a51c68105b81e56d36acc0100748d96145a29f47171a224db62 src/libtriton/engines/symbolic/symbolicEngine.cpp
25daad79f0a6fa45f819fe6b04fdcf045763dcace678c12218466f00795eb992 src/libtriton/includes/triton/symbolicEngine.hpp
369581473783ac3523fcb160ced0b3a2d8610174b7d7cc8ffacec6c769787cec src/libtriton/includes/triton/tritonTypes.hpp
0d5cd08f293aeb60f5a471a037d6990076effabd0cb18a564876b2684091b3c7 src/libtriton/bindings/python/objects/pyTritonContext.cpp
0f0b1dc25c12b4b669431de4e988da951bd85b67c21d49e26b7d9df47e7d14d8 src/libtriton/callbacks/callbacks.cpp
7d53f5e8d50772846fa139d10c98170aac3c2e4a9cc6d5368700fef20b062317 src/libtriton/arch/memoryAccess.cpp
d164db94a0f54f8eccedfdea61b2cea4c6bb3950fb31505e99f2096fe33ecfc9 src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp
d058f98226135e81b226497f7767bb4e4136b505a1f21a884fb5db9e4cb2893f src/libtriton/arch/arm/arm32/arm32Cpu.cpp
52061f2cdf688c9458a30a6e9fd43a54dad72b4514a73efd2b21fcea231c27c8 src/libtriton/ast/astContext.cpp
96bd69f506470ed66bf55009a71c2c8f5a60f22089fa5bbfb0bb6e0ea782f881 src/libtriton/ast/ast.cpp
be62c61dee37a028d174c6f7aa6a6d2ed2cfeb67814001c96ccc693d399e5c50 src/libtriton/engines/symbolic/symbolicSimplification.cpp
fb66505c6963540a5f999d61c4c0f918a1702a0e1182c866d9aa0d143a35dd19 src/libtriton/engines/symbolic/symbolicVariable.cpp
```
