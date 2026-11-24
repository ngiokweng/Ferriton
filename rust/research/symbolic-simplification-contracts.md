# Solver-free symbolic simplification contracts

This research proposes the direct AST simplification and explicit callback
dispatch unit after ADR-063. It does not authorize production implementation.
The oracle is Triton commit `0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned`. All native citations below are primary
sources in that checkout; Rust citations describe the current integration
boundary. Native algorithms, rather than the Python binding, define the port.

## Direct entry points

- `src/libtriton/context/context.cpp:893` selects solver simplification first,
  then LLVM, then the symbolic engine. The solver-free branch calls
  `checkSymbolic()` before inspecting the AST. The missing-engine error at
  `context.cpp:204` therefore precedes null-node validation. Solver and LLVM
  entry points stay outside this unit, as does BasicBlock simplification,
  which dispatches to dead-store elimination at
  `engines/symbolic/symbolicSimplification.cpp:221`.
- `engines/symbolic/symbolicSimplification.cpp:183` accepts a shared root and
  returns a shared root. A null input raises exactly
  `SymbolicSimplification::simplify(): node cannot be null.` before callback
  selection. With no symbolic simplification callbacks it returns the exact
  same root, without traversing, cloning, rebuilding or canonicalizing it.
- `context.cpp:670` is a distinct explicit `processCallbacks(kind, node)`
  entry point. It dispatches only when *any* callback kind is defined and
  otherwise returns the input unchanged. It does not check architecture or
  symbolic-engine configuration and does not walk children. A null shared
  pointer can pass through when no callback runs; this is different from
  `simplify`'s unconditional null-root rejection.
- `callbacks/callbacks.cpp:193` accepts only `SYMBOLIC_SIMPLIFICATION` for the
  AST overload. With dispatch active, another kind raises exactly
  `Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism.`
  The Context guard means the same wrong kind is a no-op when no callback of
  any kind exists. A concrete-only callback makes this distinction observable.

## Callback chain and registration

`includes/triton/callbacks.hpp:69` defines a callback taking a Context and a
const reference to a shared AST owner, and returning another shared AST owner.
The pointee remains mutable through its public methods.

`callbacks.cpp:78` appends a symbolic callback. Existing entries are retained,
including duplicate comparable identities. `callbacks.cpp:102` removes the
first matching comparable identity or raises `Unable to find callback for
removal`; the symbolic overload begins at `callbacks.cpp:177`. Clear at
`callbacks.cpp:91` clears all five lists. `callbacks.cpp:319` tests individual
lists, whereas `callbacks.cpp:333` returns the aggregate defined flag. These
registration/removal operations can be characterized outside active dispatch;
list/lifecycle mutation while a callback is executing needs a separate scope.

At `callbacks.cpp:195`, callbacks run in insertion order. Every returned owner
becomes the input to the next callback, even when it differs in node kind,
width, value, symbolic status or identity. There is no semantic-equivalence
check and no automatic fixed-point iteration. After *each* callback, a null
return raises exactly
`Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node.`
An exception stops the chain immediately and escapes unchanged. Earlier
callback side effects remain; no snapshot or rollback exists.

There is no simplification suppression mutex in this overload. The four
concrete-access suppression fields are separate (`callbacks.hpp:85` and
`callbacks.cpp:17`). A symbolic callback that makes a bounded nested
`simplify` or explicit `processCallbacks` call runs the symbolic chain again.
Rust must not reuse the four-kind suppression array for this fifth kind.
An application callback that recursively calls itself without a bound is not
a native terminating operation and should not be silently given new semantics.

## Exact traversal and shared ownership

The complete worklist is `symbolicSimplification.cpp:190` through `:214`:

1. Run the whole callback chain on the input root once. The replacement root,
   rather than the old root, is returned and enqueued.
2. Pop the front of the queue. Inspect ordinary children in increasing index
   order, reading the current children vector. For a child with nonzero
   bitvector width, run the full callback chain, install its returned owner
   with `setChild`, and append that returned owner to the queue.
3. After this parent's children are processed, call `init(true)` if any
   replacement cannot replace the saved child without an update. Continue
   until the queue is empty.

This is breadth-first traversal by *edge occurrence*. There is no visited
set. Shared DAG nodes can receive callbacks multiple times, including their
descendants again when the shared node is queued more than once. Deduplicating
by pointer or hash changes observable callback order and state. Ordinary
`getChildren()` is a mutable-vector reference (`ast/ast.cpp:189`); a port should
read the next current slot rather than hold one stale whole-vector snapshot
across arbitrary user callback execution. Support for public node mutation
must remain bounded to acyclic, structurally valid graphs.

The width filter applies to children, not the initial root. Integer/String
metadata children and Array/Store roots with width zero are skipped when
reached as children. A zero-width root still receives the chain and can
expose nonzero-width children. Logical expressions have bitvector width one
(`ast.cpp:2434`, `:2767`), so they are traversed. Treating all logical nodes as
metadata would be a bug.

A Reference node uses a symbolic expression owner, not an ordinary child edge:
`ast.cpp:3019` and `:3025` read its expression AST and establish parent links
without adding the root to `children`. Simplification does not automatically
unroll the reference or traverse its expression AST. The callback itself may
choose to return another node. Returned same-owner identities and old retained
roots remain observable independently of equal printed formulas.

## Mutations, caches and failure stages

`ast.cpp:257` validates an index and nonnull child first. For a different owner,
it removes the old parent link, adds the new parent link, installs the child,
then calls the new child's `initParents()`. Parent initialization at
`ast.cpp:181` can therefore fail *after* the graph edge was changed. Reusing
`setChild` is necessary; assigning a child vector slot without parent/cache
maintenance changes native behavior. A same-owner `setChild` is a no-op.

`ast.cpp:145` and `:152` define replacement compatibility by evaluation,
bitvector width, logical status and symbolized status. Hash, level, pointer
identity and array flag are not additional compatibility requirements. The
simplifier computes this test after `setChild` (`symbolicSimplification.cpp:205`),
then may invoke the separate parent's `init(true)`. Earlier child replacements,
callback state changes and parent-link changes survive later callback or
initializer errors. Public type/width errors should occur at their native
initializer stage, rather than through a new early replacement-width guard.

For example, `EqualNode::init` validates widths before writing its attributes
(`ast.cpp:2434`), while `LandNode::init` starts setting attributes before checking
each logical child (`ast.cpp:2767`). A finite failure corpus should preserve
these distinct partially updated states instead of assuming transactional
validation. Same-owner callback mutation can also affect the saved child
handle before compatibility is tested.

`engines/symbolic/symbolicExpression.cpp:202` replaces an expression root with
another shared owner, links its old parents to the new root and conditionally
updates them. Existing Reference owners can consequently observe callback
side effects even though traversal never unrolls them. Cases must distinguish
ordinary edge replacement, retained old-root state and reference owner state.

## Existing Rust pieces and callback-safe boundary

- `rust/ast-foundation-unit/src/port.rs:344` provides shared `NodeHandle`
  identity. Methods at `:365`, `:373`, `:463`, `:528`, `:563` and `:620` expose
  pointer equality, width, current children, initialization, checked child
  replacement and the native replacement-compatibility predicate. These
  existing methods support an iterative worklist; a second AST evaluator or
  graph representation is unnecessary.
- The binding-free core crate uses that same source through
  `rust/ast-foundation-core/Cargo.toml:10`. Add the traversal beside the graph
  primitives and share it with Context. A callback-supplied helper can run
  without holding a registry or AST RefCell borrow across user code.
- `rust/arm-context-core/src/lib.rs:39` currently exposes four concrete kinds;
  callbacks at `:46` through `:58` have side-effect-only results. The new
  symbolic chain needs a distinct AST-returning entry list, identity removal,
  aggregate accounting and explicit dispatch. `:232` implements concrete
  suppression and cannot be reused unchanged.
- `ArmContext` owns CPU, registry, modes and AST state (`lib.rs:76`), and
  `CallbackContext` at `:855` supplies scoped nested operations. Direct
  simplify and explicit dispatch should be exposed on both where needed.
  Clone one callback owner briefly, release internal borrows, and invoke user
  code with a scoped view. Do not hold AST, registry, CPU, instruction or
  callback-list borrows across nested calls.

No new production dependency is needed for these operations: existing
`Rc`/`RefCell`, standard collections and the graph core suffice. Solver,
LLVM and BasicBlock execution dependencies remain separate unresolved units.

## Why automatic expression integration is a later unit

`symbolicEngine.cpp:393` first creates extension auxiliary expressions when
AST optimizations require them. At `:411` it then consumes an expression ID,
at `:414` runs simplify, and only at `:417` allocates the final expression and
publishes its weak registry entry. A failing callback consumes the reserved
ID without publishing that final expression. A nested callback allocation
receives a later ID and can become visible before the suspended outer owner.

The automatic call is used by register symbolization, byte/array history,
aligned owners and instruction-associated creation (`symbolicEngine.cpp:143`,
`:386`, `:599`, `:616`, `:653`, `:988`, `:1018`, `:1043`, `:1120`, `:1131`, `:1199`).
Current Rust `SymbolicRegistry::new_expression` and `allocate_expression`
(`port.rs:2605`, `:2640`) intentionally remain callback-free and borrow the
registry mutably throughout. Context even names its explicit seed operation
`new_expression_without_callbacks` (`lib.rs:759`). Injecting arbitrary
Context callbacks inside these borrows would require broader staged
prepare/resume refactoring of all allocation callers.

The coherent first unit is therefore **direct solver-free AST simplify plus
explicit symbolic callback dispatch**, including ordinary callback setup,
shared graph effects, bounded reentrancy and partial errors. Its public
documentation must say expression construction remains callback-free; it
must not claim automatic native newSymbolicExpression equivalence. A later
single concrete plan can extend allocation/creation with ID reservation,
auxiliary ordering and callback-safe continuation stages, using this verified
direct simplifier. This split preserves a reviewable dependency order without
claiming the complete symbolic-callback surface prematurely.

## Required characterization before implementation

Freeze both ARM architectures; zero/one/multiple callback lists; duplicate
identities and removal outside dispatch; exact chained-owner identity; BFS
order and shared-DAG repetitions; root replacement and pruned old subtrees;
logical, metadata, reference and array boundaries; changed/same-value owner
replacement; parent links and cached evaluation/hash/level/symbolized status;
callback-null returns; deliberate callback exceptions; width/type initializer
failures after prior mutations; no-engine/null precedence; aggregate callback
guards; bounded nested simplify/dispatch and concrete-access callbacks. Keep
three native printers as exact regression evidence. Use an independent finite
model for expected visit order, arithmetic and explicitly asserted invariants;
native observations alone are not an independent oracle model or a proof for
all possible mutable graphs.

Exclude cyclic graphs, dangling pointers, null dereferences inside user code,
nonterminating callback recursion, callback-list/lifecycle mutation during
dispatch and allocator-dependent pointer tie ordering. Keep each exclusion
visible in the concrete plan rather than adding a silent fallback.
