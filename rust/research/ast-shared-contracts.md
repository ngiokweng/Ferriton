# AST and architecture shared type contracts

Design research: 2026-11-21. All Triton paths below are relative to the pinned
`../Triton/` source, commit `0ff0315021c416995e169334b25eb84f818caaeb`.
This document proposes boundaries and acceptance cases; it implements no Rust
unit and claims no gate result. Detailed graph ownership is covered by
[ast-graph-ownership.md](ast-graph-ownership.md).

## The smallest complete data boundary

The shared model must contain AST context/nodes, symbolic-expression handles and
native MemoryAccess data together. Their C++ include cycle reflects actual
values, not just an unfortunate header arrangement:

| Type | Stored relationship | Primary source |
| --- | --- | --- |
| AbstractNode | Strong context and child handles, counted weak parents | `includes/triton/ast.hpp:81`, `:85`, `:106` |
| ReferenceNode | Strong SymbolicExpression handle | `includes/triton/ast.hpp:789`, `:794` |
| SymbolicExpression | Strong AST plus value-owned origin MemoryAccess and Register | `includes/triton/symbolicExpression.hpp:54`, `:69`, `:72` |
| MemoryAccess | Strong optional LEA AST, BitsVector range, address/PC-relative data, three registers and two immediates | `includes/triton/memoryAccess.hpp:40`, `:43`, `:64` |
| OperandWrapper | All three operand payloads plus an independent active type | `includes/triton/operandWrapper.hpp:38` |
| Instruction | Operand values, access sets pairing architecture values with AST handles, expression vector | `includes/triton/instruction.hpp:78`, `:90`, `:125` |

An expression origin reduced to `(address, size)` loses its addressing metadata
and LEA AST. A ReferenceNode reduced to an expression ID loses shared mutation
and lifetime semantics. Neither is an acceptable completed substitute.

Recommended package direction:

```text
std + existing num-bigint/num-traits
  -> binding-free numeric / modes / variable leaves
  -> shared graph model
       ast + context + representations + expressions + memory_access
       [later modules: operand_wrapper + instruction effect data]
  -> execution context / architecture and callback orchestration
       -> existing concrete-cpu-core -> AArch64/ARM32 cores
  -> symbolic state / paths -> taint -> IR / ARM execution
```

The shared graph model also depends directly on the existing
`ferriton-architecture-values-core` for Register, Immediate and BitsVector.
It must not depend on CPU targets or on a full execution Context. Preserve the
verified distinction between CPU register handles and shared metadata snapshots.
Mutually referring model modules belong in one Cargo package; separate graph and
SymbolicExpression packages would create a cycle.

Before the graph package can use the verified numeric/modes/variable leaves,
their production logic needs binding-free targets. Currently all three unit
manifests unconditionally link PyO3, and their `src/port.rs` import it at file
scope. Follow `architecture-values-core/Cargo.toml` and the value unit's
verification feature pattern: share the same implementation file, gate only
verification transport, preserve all three recordings, and audit the graph
consumer's dependency closure. This is a prerequisite integration checkpoint,
not permission to copy those implementations into the graph crate.

## Expression and MemoryAccess contracts

`symbolicExpression.cpp:26` permits an absent AST at construction. Its AST
getters and formatters then throw their own exact errors (`:63`, `:70`, `:87`,
`:118`, `:160`), while `isSymbolized()` returns false (`:266`). Model this native
optional state; do not pretend every expression always has a valid AST.
Native setters that dereference null pointers are not safe characterization
inputs merely because a constructor accepts null.

Copy construction and assignment share the AST, independently copy scalar/text
metadata and copy origin memory/register values (`:38`, `:50`). Neither copies
the `disassembly` string: a new copied expression has an empty string, while
assignment retains the destination's existing disassembly (`:273`, `:278`).
Expression type, origins and address have independent setters (`:231`, `:241`,
`:246`, `:251`); setting an origin does not infer/change expression type.
Default expression address is unsigned -1 (`:31`).

`getNewAst()` calls `ast::newInstance` (`:70`), whereas ordinary copies share the
AST. This requires separate Rust operations for handle cloning, native value
copy/assignment, and AST duplication. `getFormattedId()` and expression printing
consult the AST's context representation mode (`:87`, `:160`): SMT uses `ref!N`,
Python uses `ref_N`, and Pcode memory/register forms consult full origin values.
All three native printers belong to a full coupled AST checkpoint; a generic
SMT printer cannot stand in for them.

MemoryAccess constructor sizes are bytes. Zero throws before the supported-size
check, whose accepted sizes are 1, 2, 4, 8, 10, 16, 32 and 64 bytes
(`arch/memoryAccess.cpp:24`; constants in `includes/triton/cpuSize.hpp`). Copy and
assignment copy values but share `leaAst` (`:178`, `:185`). The LEA setter is
simple handle assignment (`:173`); LEA **construction** belongs to SymbolicEngine
and architecture integration (`engines/symbolic/symbolicEngine.cpp:1262`).

MemoryAccess equality compares address, size, base/index/segment registers,
scale/displacement and PC-relative value, but ignores LEA AST (`:217`). Its
ordering compares a wrapping u64 combined hash of address and size only (`:243`),
so ordering equivalence is different from equality. Overlap uses wrapping u64
end-address arithmetic (`:131`). Record these rules directly; do not substitute
tuple-derived `Ord` or an idealized interval-overlap routine.

## Downstream operand/instruction behavior to reserve

OperandWrapper stores three payloads concurrently. Constructors choose the tag;
payload setters do not change it (`arch/operandWrapper.cpp:16`, `:77`). Getters
return inactive payloads as well (`:47`, `:62`). A normal Rust enum whose setter
switches variants changes this native API. Prefer an explicit tag plus all
payloads when the full native wrapper is characterized; the existing typed
decoded-operand enum remains a separate snapshot API.

Instruction effects must retain AST/expression identity, independent taint state,
and source-specific erase predicates (`arch/instruction.cpp:202`). Memory access
removal matches address only, register removal matches ID, and immediate removal
matches numeric value, ignoring other metadata (`:207`, `:241`, `:275`).
`addSymbolicExpression` rejects null, writes disassembly/address into the shared
expression, then appends it (`:358`). Reusing one expression across instructions
therefore mutates what earlier instruction handles observe.

`setTaint()` only changes false to true when any expression is tainted; it does
not clear an already true flag when none is tainted (`:348`). `clear()` retains
architecture, Thumb and undefined-register state while clearing listed effects
and other fields (`:519`). Native copy assignment omits Thumb (`:74`), so it
retains the destination's Thumb flag. The copy constructor also omits that
primitive's initialization; do not record its indeterminate Thumb value as a
defined Rust requirement.

Instruction access collections are C++ ordered sets of `(value, shared_ptr)`
pairs (`includes/triton/instruction.hpp:78`). Distinct equal-looking ASTs can
coexist and pointer ordering can affect iteration for equal first keys. Before
promising exact ordered output for the full effect API, characterize duplicates
and repeated-run stability explicitly. A stable allocation ID is a useful Rust
identity, but is not proof that its ordering matches a native pointer order.
Do not silently sort or normalize these observations; no such normalization
has been accepted.

## Callback interface belongs above the graph

All five native callback signatures receive a mutable execution Context;
memory/register callbacks also receive their native value objects, and the
simplification callback transforms an AST handle
(`includes/triton/callbacks.hpp:46`, `:53`, `:60`, `:67`, `:75`). The graph model
itself needs no callback registry. Define the registry in the future execution
package, parameterized by that package's Context/facade so low-level graph code
never imports the orchestration package. This is a dependency direction proposal,
not a placeholder Context implementation or a claimed callback port.

Later callback characterization must preserve registration order, AST reinjection
and null-result failure (`callbacks/callbacks.cpp:193`). Concrete callback
categories use independent reentry booleans (`:17`, `:211`, `:237`, `:260`,
`:283`); simplification has no analogous guard. Concrete callback failure leaves
the relevant boolean set because resetting follows the callback invocation.
An unconditional RAII reset would change subsequent behavior. A memory-read
callback additionally regenerates a non-null LEA AST through SymbolicEngine
after each callback (`:219`); it is not just an observer notification.

No RefCell borrow or lock should span user callback execution. Same-category
reentry suppression, cross-category reentry, thrown-error persistence, callback
removal identity and LEA regeneration need end-to-end native observations before
the future Context/callback checkpoint is complete.

## Bounded checkpoints and coverage

The next implementation work should first make the three verified leaves
binding-free, then implement one coupled graph component after its concrete plan
is approved. Within that component, stage node families internally, but report
only the supported API and do not declare all AST complete with missing reference,
array or representation behavior. MemoryAccess data closes the expression-origin
cycle; OperandWrapper/Instruction operations can be separately characterized
downstream once handles exist. This avoids pulling execution Context, symbolic
state, callbacks and ARM dispatch into the initial graph checkpoint.

| Checkpoint | Representative required observations |
| --- | --- |
| Leaf extraction | Same numeric/modes/variable recordings and gates; one plain consumer links all three; no PyO3/original runtime in closure; Windows locked build/checks. |
| Coupled AST/context/expression + origin memory | Every supported node's enum/width/evaluation/hash/depth/flags/text, repeated-child mutation, shared aliases, weak expiry, variable concrete updates, references and `setAst`, all three representations, arrays, mode-dependent shapes, duplication/unroll, deep lifetime; all defined error/state transitions. |
| Origin memory | Default/valid/invalid constructors, all fields, shared LEA on copy, independent scalar mutations, LEA-independent equality, hash-based ordering, wrapping overlap. |
| Operand/instruction metadata | Inactive payload getters/setters, tag preservation, native copy/assignment, effect insertion/removal identity, ordered-container stability, expression writeback sharing, sticky taint, clear retention; no execution claim. |
| Callback/Context integration | All signatures, order and replacement, reentry category matrix, callback exception state, null simplification error, memory LEA regeneration, mutations visible to symbolic/concrete engines. |

Source inventory for implementation: `ast/ast.cpp`, `ast/astContext.cpp`, four
`ast/representations/*.cpp` files; their headers (`ast.hpp`, `astContext.hpp`,
`astEnums.hpp`, `astRepresentation.hpp`, `astRepresentationInterface.hpp`, three
specific printer headers);
`engines/symbolic/symbolicExpression.cpp` and its header/enums;
`arch/memoryAccess.cpp` and header; verified range/register/immediate and leaf
implementations. Downstream inventory: `arch/operandWrapper.cpp`,
`arch/instruction.cpp`, `callbacks/callbacks.cpp`, their headers and Context and
SymbolicEngine integration sites cited above.

Mine unchanged original tests rather than inventing only adapter tests:
`test_ast_reference.py:20`, `test_ast_duplication.py:80`,
`test_ast_utils.py:26`, `test_ast_lifetime.cpp`, `test_ast_deep.py`,
`test_ast_eval.py`, `test_ast_representation.py`, `test_ast_simplification.py`;
expression metadata in `test_symbolic_expression.py:30` through `:86`;
MemoryAccess fields/overlap in `test_memory.py:20` through `:92`;
instruction value/effect examples in `test_instruction.py:25` through `:99`;
concrete callback and removal examples in `test_callback.py:14`, `:31`, `:65`.
Several fixtures use x86 instructions/registers; preserve architecture-independent
method bodies where possible and record ARM-specific equivalents for integration.
Do not label x86 execution tests as accepted ARM coverage.

Solver conversions, solver-backed simplification, LLVM, full symbolic state,
path/taint algorithms, full callback execution and ARM processing remain outside
the first coupled AST component. No additional registry dependency or verified
drop-in AST replacement is identified. Existing num-bigint is a partial numeric
fit; Triton's node identities, hashes, mutation and printers remain source ports.
