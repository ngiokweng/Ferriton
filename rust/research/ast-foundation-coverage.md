# Bounded AST/reference foundation: native coverage research

Primary-source research, 2026-11-21. All Triton paths below are relative to the
clean sibling `../Triton` checkout at
`0ff0315021c416995e169334b25eb84f818caaeb`. This report supplies requirements
for the proposed observation adapter and later port. Source inspection is not a
recording, a passing Rust gate or a claim that the proposed six-node subset is
implemented. The adapter's actual exercised coverage belongs in its validation.

## Node construction, queries and error order

| Contract | Primary evidence | Deterministic scenario |
| --- | --- | --- |
| INTEGER has width/evaluation zero and level one; its integer payload is separate from evaluation. Even/odd payloads have distinct 512-bit hash rules. | `src/libtriton/ast/ast.cpp:2654`, `:2659`, `:2675`, `:2680` | Payloads 0, 1, 2, 2^64, 2^511 and 2^512-1; compare `getInteger`, cached evaluation and hash. Do not use Python's pointer-based `hash(node)`. |
| BV constructs two INTEGER children, initially masking its payload. `init` reads those children through `getInteger`, narrows the size to u32, checks zero then >512, and only then refreshes caches. | `ast/ast.cpp:2161`, `:2168`; `includes/triton/ast.hpp:937` | Every legal width; width 0/513; replace payload/size child with the wrong node kind or INTEGER 0/513, catch errors and inspect the installed child and old caches. A size INTEGER containing 2^32+8 exercises narrowing. |
| BVADD/BVXOR take at least two children. Width mismatch precedes array rejection. Evaluation uses the first two children; symbolization, depth, parent registration and hash include every child. | `ast/ast.cpp:484`, `:490`, `:522`, `:2107`, `:2113`, `:2145` | Width mismatch/recovery; repeated children; optional native-only add/remove child probes if those APIs enter scope. Extra-child behavior cannot be replaced by ordinary binary-only reconstruction without declaring the boundary. |
| Context optimizations run before node validation. Zero operands may return an existing operand even when widths differ. XOR equal-concrete elimination requires both nodes to be nonsymbolized. Constant folding constructs a fresh BV only after init succeeds. | `ast/astContext.cpp:110`, `:126`, `:728`, `:751` | AST_OPTIMIZATIONS and CONSTANT_FOLDING independently and combined; left/right zero; mismatched-width zero; same and distinct equal concrete nodes; same and distinct symbolic nodes with equal current values. Record returned identity as well as shape. |
| REFERENCE has no ordinary children; it owns a real expression, takes the expression root's context, registers itself as a root parent, and inherits cached width/eval/logical/array/symbolized/depth. Its hash equals the root's hash. | `ast/ast.cpp:3019`, `:3025`, `:3045` | Distinct references to one expression; duplicate IDs on distinct expressions; root update; expression metadata edits; reference chains; compare empty ordinary children with unrolled traversal. |
| Equality uses eval, width, hash and level. Replacement suppression uses eval, width, logical and symbolization, excluding hash/level/array. | `ast/ast.cpp:145`, `:152`, `:158` | Distinct equal constants; commutative equal hashes with reversed children; equal-concrete different-structure roots whose replacement leaves reference caches stale. Identity is a separate relation. |
| Hash arithmetic is fixed unsigned 512-bit. `hash2n(x,n)` repeatedly squares n times, not ordinary x^n. Rotation masks the shift to 511 and ORs bit zero only for nonzero shifts. | `ast/ast.cpp:3483`, `:3491` | Record hashes at levels around 511/512/513 and with extreme payloads. Reuse verified numeric primitives but port these source rules explicitly. |

The authoritative node enum and representation IDs are in
`src/libtriton/includes/triton/astEnums.hpp:29` and `:98`. Six supported node
kinds do not imply support for all enum variants. BV's automatically constructed
INTEGER children are inside this six-kind scope; arrays, logical comparisons,
extract/concat and rotations are additional node families.

## Mutation, parent counts and copies

`AbstractNode::setChild` checks index first, null second, then identity. It
decrements the old child's parent counter, increments the new child's counter,
commits the new slot, and only then invokes ancestor initialization
(`ast/ast.cpp:257`). Record `(invalid index, null)` together to prove error
precedence, null at a valid index, identical-pointer no-op, valid replacements,
wrong-width replacement and subsequent recovery. Catching an error must not
discard the mutated graph. A snapshot should allow cached properties to disagree
with the current children after failure.

The weak-parent table has one entry per parent allocation and a u32 counter;
every `setParent` on a live entry increments it (`ast.cpp:212`). An ordinary
`init()` increments counters again. `removeParent` decrements only once
(`:233`). Copying a nonvariable node first copies its parent table and then
decrements once per distinct parent (`:3598`), so inflated counters may leave
apparently surprising parent links on duplicates. Test fresh vs repeatedly
initialized parents, replace one then both repeated slots, copy before and after
those operations, and drop the original. Membership alone cannot measure the
counter, but later removal/propagation makes its effects observable.

The native destructor erases every entry for the dying parent from each nonnull
ordinary child (`ast.cpp:44`). Reuse the tracked allocator test's assertion
before any `getParents()` call: `src/testers/unittests/test_ast_lifetime.cpp:90`
and `:101`. A weak pointer reporting expired is weaker evidence than freeing
the parent allocation/control block. `getParents()` can clean expired entries
and hide delayed reclamation (`ast.cpp:194`).

`newInstance` memoizes by original allocation identity and rewires copied child
handles without ordinary reinitialization (`ast.cpp:3611`). Variables are reused
(`:3589`); ordinary references retain the same expression (`:3578`); unroll
substitutes its current root. Direct duplication of a REFERENCE deserves its own
probe: the copied ReferenceNode is not constructed through `init`, so registration
of the new reference as a root parent is not implied by the ordinary constructor.
Observe its response to both variable updates and later `setAst` rather than
assuming copied references behave as freshly constructed ones.

## Context and variable pool

The variable pool keys native variable **name**, holds a weak node plus an
unmasked u512 concrete value, and retains dead entries
(`includes/triton/astContext.hpp:62`; `astContext.cpp:1018`). Same name/same
width returns the existing live node and metadata even when given a different
metadata object. Same name/different width throws the literal misspelled
`Missmatching variable size.` error. A dead name throws instead of resurrecting
the node. Cover alias/comment edits to the original and colliding metadata.

Native-only `initVariable` accepts an explicit name/value/node and rejects
duplicate keys (`astContext.cpp:1064`). Missing `getVariableNode` returns null;
dead lookup throws (`:1092`). `getVariableValue` returns the unmasked stored
value while VariableNode masks its evaluation (`:1105`; `ast.cpp:3345`).
`updateVariable` stores the new value before ancestor propagation (`:1075`), so
a later width-invalid ancestor error still commits the pool value. Distinguish
missing update, dead update, missing-value lookup and dead-value lookup; the
missing-value error unexpectedly names `updateVariable()` (`:1114`).

Context assignment copies representation, shared Modes, anchor deque and weak
pool entries (`astContext.cpp:34`). This is an additional native overload, not
equivalent to constructing an empty context or cloning graphs into a new one.
If not characterized in the first port, list it explicitly as deferred. Mixed
contexts are otherwise accepted by binary constructors, which take the first
operand's context (`ast.cpp:484`, `:2107`); caller-context optimization/folding
can return or construct nodes in other contexts (`astContext.cpp:110`, `:126`).
Test different printer modes and variable values per context, then update each
pool independently and drop top-level context handles while retaining nodes.

## Expressions and full origins

Construction permits no AST, defaults address to u64::MAX and taint to false
(`engines/symbolic/symbolicExpression.cpp:26`). In that state, `getAst`,
`getNewAst`, formatted ID/comment/expression each has its own error
(`:63`, `:70`, `:87`, `:118`, `:160`); `isSymbolized()` is false (`:266`).
`getBitvectorDefine` and `getArrayDefine` are private helpers
(`includes/triton/symbolicExpression.hpp:76`, `:79`), reached through formatted
expression printing (`symbolicExpression.cpp:139`, `:146`, `:168`). They are not
independent public queries. Array definitions remain outside the six-kind scope.

Copy construction/assignment share the AST and value-copy origins, address,
comment, ID, type and taint, but omit disassembly (`symbolicExpression.cpp:38`,
`:50`, `:273`). Thus a new copy has empty disassembly while assignment retains
the destination's prior string. `getNewAst` duplicates rather than aliases the
root (`:70`). Type, origin memory, origin register and address are independent
setters (`:231`, `:241`, `:246`, `:251`). Exercise each expression type with
full origin values, including origins inconsistent with the type; setting an
origin must not infer type. Preserve embedded NUL, Unicode and multiline
comments/disassembly through native length-aware transport.

`setAst` copies all old-root parents to the new root, retains those old-root
links, installs the root, and conditionally initializes ancestors afterward
(`:202`). Probe same handle; equal-value different hash/depth; changed symbolic
status; changed width causing an ancestor error; recovery; old root kept alive;
and absent-to-valid root. Do not assume a null replacement is safe merely
because absent-root construction is supported: nonempty old-parent links
dereference the new pointer (`:212`), and changed absent roots are subsequently
initialized (`:221`). Isolate unsupported null-pointer experiments.

Full MemoryAccess is required because expressions value-own it and MemoryAccess
owns optional LEA AST (`includes/triton/memoryAccess.hpp:40`, `:64`). Its data
includes range, address, PC-relative value, segment/base/index Register,
scale/displacement Immediate and shared LEA. Construction accepts byte sizes
1/2/4/8/10/16/32/64; zero precedes alignment error
(`arch/memoryAccess.cpp:24`). Default construction inherits BitsVector(0,0),
so its bit size is one and byte size truncates to zero (`:17`, `:66`, `:71`).

All inherited `setHigh`, `setLow`, `setBits` mutations commit fields before
throwing (`arch/bitsVector.cpp:56`, `:64`, `:72`); include invalid states in
copy/assignment and subsequent recovery. Full field setters and mutable nested
field getters are native APIs (`memoryAccess.cpp:81`, `:138`). Copy/assignment
share LEA but copy the rest (`:178`, `:185`). Equality ignores LEA and compares
address, **byte size**, registers, immediates and PC-relative value (`:217`).
Different high/low ranges with the same byte size can compare equal. Ordering
uses a wrapping combined u64 address/size hash (`:243`), independent of the
other fields; overlap uses wrapping end addresses (`:131`). Use near-u64::MAX
addresses, touching boundaries, same address/different metadata, same byte size
different ranges, shared and different LEA, and post-copy scalar mutation.
LEA generation by SymbolicEngine is downstream; storing/sharing an existing
six-kind LEA is in this foundation.

## Printing, depth and explicit boundaries

The three printers dispatch by concrete node kind. SMT reads both BV INTEGER
children (`ast/representations/astSmtRepresentation.cpp:313`); Python/Pcode
prints its payload child (`astPythonRepresentation.cpp:313`,
`astPcodeRepresentation.cpp:313`). ADD Python printing uses the cached mask
(`astPythonRepresentation.cpp:110`). After a failed mutation, rendering must
therefore be observed separately from cached evaluation. REFERENCE printing
consults the expression/root context through formatted ID
(`astSmtRepresentation.cpp:486`; `symbolicExpression.cpp:87`), potentially
different from its own retained context after cross-context root replacement.
Pcode uses full memory address/bit size or register name for expression IDs;
SMT/Pcode comment prefix is `;`, Python is `#` (`symbolicExpression.cpp:118`).
Invalid representation value 3 fails before mode assignment
(`astRepresentation.cpp:60`); old printing mode must survive the error.

Context `collect` anchors each nonzero multiple-of-10,000 node level and garbage
removes anchors only at use_count one (`astContext.cpp:46`, `:65`). Anchors are
newest-first; ancestors can own older anchors. Record 9,999/10,000/10,001 and
19,999/20,000/20,001 levels, variable liveness before/after root release and
garbage, external intermediate handles, repeated garbage, and context weak
liveness. BV starts at level two, VARIABLE at one; use observed `getLevel`,
not merely loop iterations, to name boundary cases.

Traversal/newInstance uses an iterative worklist (`ast.cpp:3648`) but unrolling
consecutive references also recurses in `shallowCopy` (`:3578`). Printers recurse
through ordinary children. A small-stack test must specify which operations it
actually exercises; iterative traversal does not establish small-stack printing,
reference-unroll or release behavior. Keep small-stack probes isolated and
record process exit/timeout without treating a crash as authorized Rust behavior.

Raw parent order is pointer-dependent unordered-map iteration (`ast.cpp:194`).
Labelled parent membership is a useful bounded observation, not equivalent raw
vector ordering; do not silently sort the public result. Cycles are not rejected
by `setChild` or `setAst`, and while visited sets bound some traversals,
`dereference` has no cycle check (`:3750`). Acyclic graphs and DAG sharing should
be the explicit first safe input domain pending a separate cycle contract.
Malformed null child vectors, direct `setBitvectorSize`, manual child-vector
editing and public base-node manipulation need an explicit native-only scope
decision; blanket support cannot be inferred from constructor coverage.

Array-rejection error branches in ADD/XOR require ARRAY or array-reference input.
If the first port remains six kinds, list those branches as out-of-domain with
source citations; do not add a fake array flag fixture and claim full array
support. Allocation-failure branches after `make_shared` similarly need an
explicit platform/allocator domain rather than arbitrary fault injection.

Applicable original workloads include `test_ast_reference.py:20`, `:35`, `:50`,
`test_ast_utils.py:52`, add/xor cases in `test_ast_eval.py:58` and `:79`, memory
metadata/overlap in `test_memory.py:20` through `:80`, and all six native lifetime
tests. Preserve architecture-independent test bodies where fixtures can be
changed exactly to AArch64; record the precise transformations. The broad
duplication, representation and deep tests construct other node kinds or Z3
conversions; select or explicitly enlarge scope before claiming those full tests.
