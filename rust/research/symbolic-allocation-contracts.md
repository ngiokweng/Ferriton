# Automatic symbolic-expression allocation contracts

This research defines the next bounded unit after ADR-065. It is based on the
pinned Triton checkout at commit
`0ff0315021c416995e169334b25eb84f818caaeb`. It covers the public generic volatile
expression constructor and instruction-associated volatile construction. It
does not activate callbacks for register, memory, array, aligned, or
concretization creation; those paths need a separate staged ownership plan.

## Native sequence

`src/libtriton/context/context.cpp:791-794` checks the symbolic engine and
delegates `Context::newSymbolicExpression` as a `VOLATILE_EXPRESSION`. The
instruction wrapper at `:827-829` performs the same check before delegating
to `SymbolicEngine::createSymbolicVolatileExpression`. Solver, LLVM and
BasicBlock simplification are separate overloads (`context.cpp:893-909` and
`engines/symbolic/symbolicSimplification.cpp:221-248`).

`engines/symbolic/symbolicEngine.cpp:393-424` performs optimization extension
handling first. For an `SX_NODE` or `ZX_NODE` whose operand is neither a
Reference nor a Variable, it recursively allocates a volatile expression,
replaces the extension operand with a Reference, and only then reserves the
outer ID. The outer ID is consumed at `:410-414`, before simplification and
before the weak registry entry is published at `:416-424`. A callback can
therefore observe the reserved ID as missing; a nested allocation receives a
higher ID and may be published first. If the outer callback fails, that ID is
consumed but absent while the inner allocation and extension rewrite remain.

`getUniqueSymExprId` is a post-increment counter at `:366-371`. Lookup has
distinct missing and expired-owner errors at `:449-462`; existence tests use
the weak owner's use count at `:1218-1226`. The port must preserve monotonic
IDs, weak cleanup and partial state after callback failure.

Instruction creation captures its starting ID and calls
`addSymbolicExpressions` (`symbolicEngine.cpp:310-317,1129-1132`). The sweep
attaches every live ID in ascending order, without deduplication, and returns
the instruction vector's tail. A nested instruction allocation can therefore
be attached once by the nested call and again by the outer sweep. Each
`Instruction::addSymbolicExpression` writes current disassembly and address
back to the expression before appending (`arch/instruction.cpp:358-364`).

## Rust boundary

The existing registry allocator in
`rust/ast-foundation-unit/src/port.rs:2652-2700` owns ID reservation,
optimization extensions and weak publication in one mutable borrow. The
Context entry points in `rust/arm-context-core/src/lib.rs:437-452` and
`:838-847` are callback-free today. The implementation must stage the
reservation and extension work, release registry/AST/instruction borrows
while user callbacks run, then resume publication and attachment. Nested
callback creation must use the same staged path. Registry seed operations and
the implicit register/memory/array/concretization constructors remain
callback-free in this unit.

## Characterization limits

The planning observer excludes allocation failure, ID wraparound, native null
dereferences when AST optimizations are enabled, empty instruction attachment
vectors, and inconsistent private graph state. Finite observations establish
the ordering and failure stages but do not prove arbitrary callback recursion
or complete application equivalence. Solver, LLVM, BasicBlock, register,
memory, array, aligned and concretization callback integration remain open.
