# Context concretization controls: primary-source contracts

Proposed next unit after ADR-079. Native source pin:
`0ff0315021c416995e169334b25eb84f818caaeb`.
All citations refer to the retained checkout under
`rust/oracle-native/triton-pinned/`. The native library is the reference;
the new observer and independent finite model characterize a bounded set
of public calls without changing that checkout.

## Explicit API checks and parent selection

`Context::concretizeRegister`, `concretizeAllRegister` and
`concretizeAllMemory` check the symbolic engine first. An unconfigured
Context therefore raises exactly:

`Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.`

Source: [context.cpp:1027-1054](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L1027).
Current Rust `ArmContext::concretize_register` uses `state_mut()` and
therefore reports `checkArchitecture` instead. Its scoped counterpart
delegates to this method. Correct this explicit boundary without changing
architecture-first concrete reads/writes. Rust:
`rust/arm-context-core/src/lib.rs:160-166,1210-1214,1453-1455`.

Single-register concretization reads the supplied Register's `getParent()`
and clears only that cell when its ID is valid in the active architecture.
An invalid/default or foreign parent is a silent no-op. It does not query
`getSymbolicRegister`, whose invalid-parent error would change behavior.
Source: [symbolicEngine.cpp:101-115](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L101),
and the separate query at lines 322-329. Existing Rust registry behavior
matches: `rust/ast-foundation-unit/src/port.rs:2108-2123`.

## All-register and all-memory controls

All-register concretization nulls every slot up to `numberOfRegisters`.
It preserves the architecture-sized table and both ID counters. It does
not reconstruct engines, dispatch callbacks, read/write physical registers,
change modes, or clear memory, taint or path containers.
Source: `symbolicEngine.cpp:111-115`; existing registry:
`rust/ast-foundation-unit/src/port.rs:2120-2123`.

All-memory concretization resets the array owner and clears byte owners
and the aligned cache. It is a direct container operation, including in
array mode. Repeating byte concretization would read physical memory and
allocate ARRAY/STORE expressions, making it observably different.
Sources: [symbolicEngine.cpp:138-158](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L138);
existing registry: `rust/ast-foundation-unit/src/port.rs:1650-1654`.
Neither all-control is currently exposed on ArmContext or CallbackContext.

These methods can run inside an existing GET/SET/simplification callback.
They neither invoke another callback nor change that callback's active
suppression state. A later outer callback exception retains the completed
clear. Concrete callback suppression remains sticky on error; symbolic
simplification callbacks have no corresponding suppression flag.
Sources: `symbolicEngine.cpp:101-158`;
`src/libtriton/callbacks/callbacks.cpp:98-204`.

## Ownership and observable lifetime

Register slots, byte maps, aligned entries and the array contain strong
expression owners. Expression and variable registries contain weak handles.
Clearing a strong container does not forcibly invalidate a caller's copied
expression or a reference AST. Enumeration removes expired weak entries.
Sources: [symbolicEngine.hpp:65-90](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/symbolicEngine.hpp#L65);
`symbolicEngine.cpp:271-288,466-482`; native AST/reference ownership already
characterized under the retained AST foundation checkpoints.

An observer must copy `SharedSymbolicExpression` to retain an owner:
`getSymbolicRegister` returns a reference to a slot, which clearing can
invalidate as a source of ownership. Snapshot copies also retain owners;
destroy all enumeration maps and engine copies before executing the clear.
The new observer follows those boundaries. It measures copied expression
handles and reference ASTs, including expiry after their release. It does
not newly measure instruction/path roots or variable-only retention.

## Automatic register writes remain a separate entry boundary

Native writes check architecture, validate width, run SET callbacks, perform
the CPU write and only then clear the destination parent. Callback/CPU
failure skips the outer clear. Disabling callbacks still clears the owner
after a successful write. Sources:
`src/libtriton/context/context.cpp:438-445`;
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:977-984`;
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:715-722`.
Current Rust already preserves this sequence at
`rust/arm-context-core/src/lib.rs:422-442`; leave that path unchanged.

The new native matrix observes valid callback-enabled r1 writes with a
control inside the SET callback, callback failure and suppressed retries.
Disabled callbacks, oversized values, CPU rejection and nested symbolization
are not newly characterized by this matrix. Retained adapter replays are
regression evidence; do not infer new exhaustive write coverage from them.

## Scope and dependency decision

Add Context/scoped wrappers around existing registry operations; correct
the explicit register-concretization guard. No new production crate or
registry dependency is needed. Keep CPU-state replacement (`setConcreteState`,
which calls both all-controls at `context.cpp:449-479`) in a separate lifecycle
unit. Callback-list/mode/lifecycle mutation, BasicBlock simplification,
segment arithmetic, ARM execution/IR, solver and LLVM remain separate.

Retain the preceding exclusions for native allocation failure, ID wraparound,
unsupported forged metadata, inconsistent private state, invalidated raw
references, cyclic graphs and unbounded callback recursion. Caller-held Rust
borrow conflicts remain explicit errors outside native-equivalence claims.
Finite complete-row witnesses do not establish complete API/application
equivalence or distinguish equivalent owners between observations.
