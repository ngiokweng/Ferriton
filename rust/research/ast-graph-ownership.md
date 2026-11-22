# AST and expression graph ownership

Design research, 2026-11-21; proposal pending the next implementation approval.
This report reads primary source in the clean sibling Triton checkout at
`0ff0315021c416995e169334b25eb84f818caaeb`. Source paths below are relative to
that checkout. This is not a new Rust implementation, gate result, or proof of
the proposed ownership design. Native probe results are reported separately in
`../ast-planning/`.

## Native ownership and identity

| Owner | Native edge and evidence | Required Rust behavior |
| --- | --- | --- |
| AST node | `includes/triton/ast.hpp:81` owns ordered child shared pointers; `:85` stores weak parents keyed by node address with a u32 counter; `:106` owns the context. | Preserve ordered child slots and object identity independently of structural equality and symbolic IDs. A parent lookup does not retain the parent after the returned handle is dropped. |
| Reference node | `ast/ast.cpp:3019` owns its SymbolicExpression; `:3034` registers the reference as a parent of the expression's root. Its ordinary children list is empty. | The reference-to-expression-to-root path is a strong ownership edge even though `getChildren()` does not expose it. Traversal must distinguish ordinary children from unrolled reference roots. |
| SymbolicExpression | `engines/symbolic/symbolicExpression.cpp:26` owns the AST; `:38` and `:50` copy metadata but share the AST pointer. | Handle cloning aliases the expression; explicit expression-object copy creates another metadata object whose initial AST aliases the old root. Duplicate numeric IDs do not imply object identity. |
| Variable node | `ast/ast.cpp:3339` owns SymbolicVariable metadata. | Alias/comment updates on the same shared metadata object are visible from all variable handles. |
| AstContext | `includes/triton/astContext.hpp:62` owns a name-to-(weak node,value) map; `:65` owns depth-retention anchors; `astContext.cpp:23` shares Modes. | Keep weak liveness, stored concrete value, mutable representation and shared mode settings distinct. The context is not a permanent strong arena of every node. |

`AbstractNode::equalTo` compares evaluation, width, hash and depth
(`ast/ast.cpp:158`), whereas `setChild` and `setAst` short-circuit on pointer
identity (`:264`; `symbolicExpression.cpp:206`). Rust `PartialEq` must not
silently replace the identity checks. Distinct equal constants can have different
parents and lifetimes. Nodes created from operands normally inherit the first
operand's context (`ast.cpp:484`), so a blanket same-context-only rule is not
established by the native API; mixed-context behavior needs explicit probes.

## Parent counters and mutation order

`getParents()` locks weak pointers, returns one strong handle per live parent,
and removes expired entries (`ast.cpp:194`). Its unordered-map iteration order
depends on native object addresses. The order is not established as stable or
portable. A characterization adapter may explicitly observe the parent relation
as labelled membership, but that is a bounded relation observation, not a claim
of raw `getParents()` vector-order equivalence. If raw order is required, this
remains an unresolved contract; do not silently normalize it.

The counter is more than a recomputed number of current child slots:
`setParent` increments an existing live parent's counter on every call
(`ast.cpp:212`), including every ordinary `init()`
(`BvaddNode::init`, `:506`). `removeParent` decrements exactly once and removes
only at zero (`:233`). Reinitialization can therefore accumulate counts.
Replacing one repeated child must retain the other dependency. Destruction
erases every occurrence of the dying parent from all nonnull ordinary children
before clearing children (`:44`), including inflated counters. The unchanged
native lifetime regression suite explicitly checks allocation reclamation before
calling `getParents()` (`testers/unittests/test_ast_lifetime.cpp:90`, `:101`).

`setChild` validates index before null, then, only for a different pointer,
decrements the old child's parent count, increments the new child's count,
replaces the child slot and calls `new_child.initParents()` (`ast.cpp:257`).
`initParents` obtains an iterative unique ancestor traversal that includes the
starting node, then calls ordinary `init()` in dependency order (`:181`,
`:3648`, `:3712`). An invalid replacement can fail during the parent `init`
after the graph edge is committed. Cached value/hash/depth can then describe the
pre-failure state. A transactional Rust mutation that rolls everything back
would change the native behavior. The bounded adapter should snapshot graph
relations and cached properties after each caught exception.

`SymbolicExpression::setAst` (`symbolicExpression.cpp:202`) has separate rules:

1. The identical pointer returns immediately.
2. It adds every old-root parent to the new root, without removing the old-root
   parent entries or rewriting ordinary children of those parents.
3. It assigns the expression's AST pointer.
4. It updates ancestors only if there was no old root, or the roots differ in
   evaluation, width, logical status or symbolization (`ast.cpp:145`, `:152`).

Hash, depth and array status are absent from that update-suppression predicate.
A replacement with equal concrete properties but different structure can leave
reference/ancestor cached hash or depth stale until a subsequent update.
Do not improve this rule while porting. Error cases after the pointer assignment
can likewise leave the new expression root installed. Null-root construction is
accepted by the native constructor but getters throw distinct messages
(`symbolicExpression.cpp:63`, `:70`); `setAst(nullptr)` is not uniformly guarded,
so probing it requires isolation and must not treat a native crash as a required
safe Rust error result without a separate contract decision.

## Variable liveness and graph copies

The pool key is SymbolicVariable **name**, not alias, ID-address pair or metadata
pointer (`astContext.cpp:1018`). A live entry returns its existing node if widths
match, even when passed a different metadata object with the same name. A dead
weak entry throws `This symbolic variable is dead.` instead of creating a new
node. Entries persist as tombstones. `updateVariable` writes the unmasked stored
value before ancestor initialization (`:1075`); VariableNode evaluation masks it
to node width (`ast.cpp:3345`). Distinct missing-name and dead-name errors are
observable in `getVariableNode`/`getVariableValue` (`astContext.cpp:1092`,
`:1105`), including the native `updateVariable()` name in one getter error.

`newInstance`/`unroll` use iterative identity-memoized traversal and preserve
sharing of repeated ordinary children (`ast.cpp:3611`, `:3648`). Every VARIABLE
node is reused rather than copied (`:3589`). A normal duplicate retains
references to the same expression object; unrolling substitutes expression ASTs
(`:3578`). The native test at `test_ast_lifetime.cpp:166` checks that a variable
update reaches original, duplicate and unrolled graphs, whereas later expression
replacement reaches only the graph still containing the reference. Graph copy
must therefore be an explicit API separate from handle `Clone`.

The copy helper initially copies cached properties and the parent map, then calls
`removeParent` once per distinct copied parent (`ast.cpp:3598`). Since counters
can exceed one, do not assume this always leaves no copied parent entries.
Characterize duplication after repeated initialization separately from a fresh
graph; preserve observed behavior instead of replacing the copy with a pristine
newly evaluated node.

## Context survival, retention and deep release

Every node's strong context edge means dropping the top-level Context or
AstContext handle must not invalidate a surviving AST handle
(`ast.cpp:31`, `:57`). Conversely, ordinary nodes not retained elsewhere must die
even while the context survives, as observable through the weak variable pool.
Retaining every node in an arena until context destruction breaks that behavior.

`collect` retains nodes whose nonzero depth is a multiple of 10,000
(`astContext.cpp:46`). The stated purpose is to bound recursive destruction.
`garbage` removes anchors whose shared use count is exactly one (`:65`); it is
public native API (`includes/triton/astContext.hpp:87`) and called by IR
postprocessing (`arch/irBuilder.cpp:219`). Retention can change weak-variable
liveness until garbage runs. A retained node strongly owns its context while
the context strongly owns that node. This is a real strong cycle in the source
until garbage releases the anchor; dropping all external handles is not by
itself a guarantee that every context/anchor allocation is released. The design
must not promise stronger native reclamation than this source establishes.

An ordinary recursive `Rc` graph is insufficient: safe Rust still risks stack
overflow during a long uniquely owned chain's destruction. Iterative traversal
also matters for copying, unrolling, ancestor initialization and printing; source
uses explicit traversal worklists (`ast.cpp:3648`). Deep release needs independent
small-stack subprocess tests around 9,999/10,000/10,001 and multiple anchor levels,
with and without references and external intermediate handles.

## Proposed safe Rust representation

Prefer `Rc`/`Weak` handles with small, interior-mutable records for the first
implementation. This recommendation is a design fit, not a validated port. Use a
single common graph module for nodes, contexts and expression-root behavior, so
the source type cycle does not become a crate dependency cycle. Modes, numeric
values and SymbolicVariable metadata remain lower-level reusable implementations.

- `NodeHandle` aliases one immutable identity plus a `RefCell<NodeState>`;
  ordered children are strong handles. Weak parents carry the native u32 count
  and identity. `ExpressionHandle` owns mutable metadata and an optional strong
  AST handle; reference payload owns an ExpressionHandle. Name mappings contain
  weak node handles and separately stored fixed-512 values.
- Use a private allocation identity, not AST hash or symbolic ID, as the map key.
  A monotonically assigned identity avoids address reuse confusion. Weak upgrade
  and strong-handle cloning must preserve identity. Duplicate metadata IDs remain
  legal and separate from object identity.
- Keep borrows short: snapshot handles/scalars, release borrows, mutate each
  source-ordered record, then traverse/init. No RefCell borrow may span descendant
  or ancestor initialization, a callback, representation traversal or user code.
  Public graph methods return native-compatible errors, never borrow panics.
- Implement an explicit iterative release mechanism for unique strong node and
  expression records. A proposed handle wrapper takes its `Rc` into a worklist;
  `Rc::try_unwrap` releases only uniquely owned records, detaches ordinary weak
  parent entries in native order, and drains owned children/expression/root edges
  into the worklist. Shared records are simply decremented. Context-held anchors
  remain genuine roots until native-equivalent garbage processing releases them.
  This mechanism must be proved against liveness and mixed shared-edge cases;
  a sketch is not evidence that deep release is already solved.
- Keep context representation/modes alive through node handles. Preserve anchor
  timing separately from iterative physical destruction. Eager anchor removal is
  not authorized. Internal ownership need not reproduce allocator addresses or
  exact C++ control-block layouts, but exposed weak liveness and source errors
  must be characterized.

An arena with explicit independent edge/external counts and reclamation could
also satisfy these rules and make deep release easier, but a plain
`Rc<RefCell<Arena>>` retaining every record cannot. A correct arena would need
generation-tagged IDs, context ownership, cross-context handling, explicit root
counts, immediate dead-variable transitions, anchor roots and cycle policy.
That is additional ownership machinery without evidence of a benefit for this
bounded component. Do not choose it merely to bypass borrow-management design.

Single-context single-thread mutation is the proposed first Rust ownership
boundary; no source-level thread-safety, `Send` or `Sync` parity is established.
No `unsafe`, new graph crate, solver AST, generic SMT substitution or implicit
callback implementation is recommended.

## Dependency and first implementation boundary

The existing SymbolicVariable, Modes and Numeric packages still unconditionally
import PyO3/JSON in their `src/port.rs` files and expose generated Python module
entry points (`symbolic-variable-unit/Cargo.toml`, `modes-unit/Cargo.toml`,
`numeric-unit/Cargo.toml`). Their production behavior is already Rust, but a new
binding-free graph target must first expose those same implementations via
verification-feature splits/plain targets, following architecture-values-core.
Do not copy or reimplement verified values, or link several generated
`PyInit__native` modules into production.

The first graph implementation should be named as a bounded AST/reference
foundation, with an explicit supported-node list and real SymbolicExpression
root/reference behavior. It must include identity, parent propagation, variable
tombstones, explicit duplicate/unroll and deep lifetime behavior in its gate.
A six-node subset such as INTEGER/BV/VARIABLE/BVADD/BVXOR/REFERENCE can exercise
those contracts without pretending to implement all AST nodes; concrete
constructor/printing/error observations for that subset still require original
recordings. Hash/depth/mode behavior is part of the supported subset, not a later
placeholder. Full coupled-core completion additionally requires all node kinds,
arrays, representations and AST-bearing architecture contracts in the plan.

## Characterization matrix before Rust graph code

| Area | Native observation to retain |
| --- | --- |
| Identity | Distinct equal constants; handle alias vs duplicate; same name/different variable object; duplicate numeric expression IDs; mixed contexts. |
| Parents | Repeated child, repeated init, replace one occurrence, replace both, same-pointer no-op, destructor allocation release without first calling getParents. |
| Error state | setChild bad index/null precedence; wrong-width replacement after commit; catch then observe child identities, parent membership, cached value/hash/depth; recover with a valid replacement. |
| setAst | Same pointer; equal value/type but different hash/depth; symbolized status change; old-root survivor parent links; reference chain and diamond propagation; caught wrong-width ancestor error. |
| Liveness | Drop parent while child lives; drop variable node while metadata/context live; re-request dead name; missing name; retain node after Context release; anchors before and after garbage. |
| Copies | Repeated-child sharing, variable reuse, reference sharing, unroll detachment from later setAst, variable updates reaching every copy. |
| Depth | Small-stack destruction and traversal, checkpoint boundaries, multiple anchors, expression/reference chains, external interior handles and garbage order. |
| Cycles | Identify safe native-supported acyclic domain; isolate self-child/self-reference experiments in subprocesses if needed. A native hang/crash is not an approved Rust behavior change. |

All table entries are requirements/proposals until independently captured. The
six-case native lifetime test can be reused against the pinned library; no
solver is required. The current ARM-only Capstone build cannot initialize the
test's x86 fixtures. The design checkpoint therefore compiles a generated copy
with exactly six architecture-name substitutions to AArch64 and verifies that
no other test source changes. Other
original Python tests that build x86 execution graphs or invoke Z3 cannot simply
be claimed as ARM/source-solver-disabled coverage.
