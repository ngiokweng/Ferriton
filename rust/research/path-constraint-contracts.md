# PathConstraint value object: source contracts and native observation risks

Research checkpoint: 2026-11-21. Triton paths below are relative to the clean
sibling `../Triton` checkout at
`0ff0315021c416995e169334b25eb84f818caaeb`; the commit and clean worktree were
checked during this research. Ferriton paths are relative to this repository.
This is a bounded source investigation for native characterization, not a Rust
implementation, a recorded-case result, or gate/diff/benchmark evidence.

## Bounded dependency closure

`PathConstraint` contains an ordered vector of `(bool, u64, u64,
SharedAbstractNode)` branch records, a `u32` thread ID and a `std::string`
comment. Its header includes AST and primitive types, but no Instruction,
PathManager, SymbolicEngine, solver or callbacks
(`src/libtriton/includes/triton/pathConstraint.hpp:11-17,46-62`). Its complete
implementation only uses those members
(`src/libtriton/engines/symbolic/pathConstraint.cpp:17-108`). The existing shared
AST graph therefore permits a small value-object unit before the wider path
manager and engine integration. This refines the combined PathConstraint /
PathManager row in [arm-semantics-engines.md](arm-semantics-engines.md); it does
not close that row's wider requirements.

No registry dependency or substitute AST library is needed for this object.
Existing `NodeHandle` already clones the same `Rc<RefCell<AstNode>>`, exposes
pointer identity and supplies iterative release
(`rust/ast-foundation-unit/src/port.rs:345-368,628-660`). The binding-free core
compiles that same source file
(`rust/ast-foundation-core/Cargo.toml:10-13`). A later implementation can use
ordinary `Vec`, `String`, `u32`, `u64` and existing handles while preserving the
current single production graph.

## Branches are metadata, not validated Boolean assertions

`addBranchConstraint` rejects a null AST and otherwise appends exactly one
tuple. It performs no evaluation, logical-category, symbolization, width,
address or uniqueness check
(`src/libtriton/engines/symbolic/pathConstraint.cpp:43-46`). In particular:

- Zero, one or several records may have `taken == true`.
- Records may have different source addresses, repeated addresses or identical
  source and destination addresses; no relationship to AST evaluation is
  enforced.
- Nonlogical bitvectors, INTEGER/STRING metadata nodes and ARRAY/STORE nodes
  are not rejected by this method. Preserve whichever valid existing graph
  nodes the native corpus observes; do not promote branch insertion into an
  implicit logical assertion or execute scalar operations on zero-width nodes.
- `taken` is stored metadata. Changing a symbolic variable or referenced
  expression can change the retained AST's value without changing the branch's
  flag or addresses.

`getSourceAddress`, `getTakenAddress` and `getTakenPredicate` independently
scan from the beginning and return the first record with a true flag. They do
not require a single taken record or a true evaluated predicate. Empty and
nonempty all-false vectors both fail these three queries
(`src/libtriton/engines/symbolic/pathConstraint.cpp:55-78`).
`isMultipleBranches` instead tests vector length: empty throws, one is false,
two or more is true, regardless of taken flags or duplicate addresses
(`:82-87`). No sorting, filtering or deduplication is source behavior.

Insertion does not call an AST setter or register an AST parent: a retained
branch predicate is a strong external owner, not a graph parent
(`pathConstraint.cpp:43-46`; contrast native graph parent storage at
`src/libtriton/includes/triton/ast.hpp:80-85`). Parent counts and hashes should
remain unchanged merely because an object is added, copied or destroyed.

## Copy, assignment and lifetime

The copy constructor and assignment copy the branch vector, comment and thread
ID (`src/libtriton/engines/symbolic/pathConstraint.cpp:22-25,35-39`). Branch
containers and strings are separate values, but each copied predicate remains
the same `SharedAbstractNode`; the alias is a `std::shared_ptr<AbstractNode>`
(`src/libtriton/includes/triton/ast.hpp:58-62`). Consequently:

- Appending to one copy must leave another copy's vector unchanged.
- Changing a copy's comment/thread ID must leave the source metadata unchanged.
- Mutating a retained AST through any original or recovered handle is visible
  through all copies that share that predicate.
- Assignment replaces existing branches, releasing the destination's former
  ownership. If no other owner retains a former predicate, its weak observation
  may expire; source predicates gain the destination's strong ownership.
- Destroying the original constraint does not invalidate predicates still held
  by copies or by an AST handle returned from `getTakenPredicate`.
- Default construction followed by self-assignment or assignment from an empty
  object is a valid value operation, not an error path.

The destructor explicitly clears the vector before ordinary member destruction
and cites issue 828 (`pathConstraint.cpp:29-31`). Native observations should
watch weak AST/context handles across drop/assignment, release ordinary named
AST handles, and then release copies and getter-returned handles in stages.
Use shallow finite graphs for the native lifetime proof so native deep-drop
stack limits are not mistaken for value-object semantics. Deep/small-stack Rust
tests can later reuse the core's established iterative release.

`getBranchConstraints` returns a const reference to the vector
(`pathConstraint.cpp:50-51`; `includes/triton/pathConstraint.hpp:80-81`). A Rust
API should give immutable branch-container access, while allowing each shared
node's already-supported interior mutation. Do not expose arbitrary mutable
branch-vector edits that bypass the only insertion check.

## Exact errors and integer/string boundaries

The source has five intentional throw sites; record all five without changing
their text:

| Operation | Exact message | Primary source |
| --- | --- | --- |
| Append null AST | `PathConstraint::addBranchConstraint(): The PC node cannot be null.` | `engines/symbolic/pathConstraint.cpp:45` |
| Source without taken branch | `PathConstraint::getSourceAddress(): Something wrong, no branch.` | `engines/symbolic/pathConstraint.cpp:60` |
| Destination without taken branch | `PathConstraint::getTakenAddress(): Something wrong, no branch taken.` | `engines/symbolic/pathConstraint.cpp:69` |
| Predicate without taken branch | `PathConstraint::getTakenPredicate(): Something wrong, no branch taken.` | `engines/symbolic/pathConstraint.cpp:78` |
| Multiple-branch query on empty object | `PathConstraint::isMultipleBranches(): Path Constraint is empty.` | `engines/symbolic/pathConstraint.cpp:84` |

A null append checks before `push_back`; the existing branches and metadata
therefore survive the error unchanged (`:43-46`). Constructor defaults are an
empty vector, empty comment and `static_cast<u32>(-1)`, observed as
`4294967295` (`:17-18`; member declarations at
`includes/triton/pathConstraint.hpp:56-62`). The native setter takes the entire
`u32` domain and addresses take the entire `u64` domain; there is no sign,
canonical-address or alignment restriction (`pathConstraint.cpp:43,96-97`).
These aliases are explicitly `std::uint32_t` and `std::uint64_t`
(`includes/triton/tritonTypes.hpp:38-42`). JSON transport should reject values
outside those domains rather than invent a native error or lossy float cast.

Native `getComment` and `setComment` preserve a `std::string` by reference/copy
(`pathConstraint.cpp:101-107`). For the existing accepted UTF-8 domain, the new
native observation seam must preserve full byte length, including embedded
NUL, Unicode and newlines. Arbitrary non-UTF-8 bytes require a separate API
decision and should not be silently claimed by a String-based Rust plan.

The original Python wrapper has narrower transport behavior:

- `getComment` passes `.c_str()` to `Py_BuildValue("s", ...)`, so embedded NUL
  ends the observed string
  (`src/libtriton/bindings/python/objects/pyPathConstraint.cpp:143-145`).
- `setComment` passes `PyStr_AsString` into the native string parameter and has
  its own Python type error (`:205-209`). Preserve that Python behavior only if
  the wrapper itself is later ported; it must not redefine the native C++
  string contract being characterized here.
- The exposed method table omits native construction, append, assignment and
  `setThreadId` (`:219-229`); `tp_new` is null (`:269-271`). Python-created
  context paths cannot cover the full native value API.
- The wrapper snapshots the native PathConstraint by calling its copy
  constructor, then wraps each existing predicate shared pointer when queried
  (`:295-301,120-132,173-175`). Thus Python object copies also share ASTs while
  metadata is detached from the manager's original vector.
- `getThreadId` returns the unsigned native value (`:183-185`), despite the
  prose describing undefined as `-1` (`:95-96`). Characterize the actual value.

## Observation plan and reusable original tests

Use a native helper linked to the retained pinned DLL to exercise the real
class directly. Reuse the existing graph seam for nodes and labels; expose
only native construction/copy/assignment, append, getters, metadata setters,
branch/getter handle recovery, and object drop. Observe branch order, raw
taken flags and addresses, predicate identity and current node state. Do not
replace native getters with helper-side reconstructions. Capture the errors
per getter, so one empty-query exception cannot hide later observations.

Required scenario dimensions are empty/all-false/multiple-true vectors;
distinct and repeated source/destination addresses; `u64` and `u32` boundary
values; null append before and after branches; independent metadata copies;
self/replacement/empty assignment; getter aliases; variable/reference mutation;
all existing node categories; printer context changes; weak lifetime release;
and length-aware Unicode/NUL comments. Repeat exact native executions before
proposing a Rust bridge. Keep graph cycles, malformed native pointers,
allocation failure and address-dependent raw parent order outside the existing
finite acyclic graph contract.

Original `src/testers/unittests/test_path_constraint.py:45-70` supplies five
value-query test methods: multi-branch status, taken predicate evaluation,
source address, destination address and branch metadata. Those method bodies
can be executed unchanged against a matching native-constructed fixture
containing ordered branches `(true,17,108,predicate_true)` and
`(false,17,23,predicate_false)`, with a documented replacement of the original
x86 instruction-processing `setUp` (`:13-31`). Such runs prove those methods
against that replacement fixture, not x86 semantics, ARM processing or the full
original test suite. `test_pushPathConstraintComment` at `:111-120` validates
an end-to-end manager/context push and belongs to subsequent integration.

Original tests for path predicates, push/pop, reaching addresses and solver
models (`test_path_constraint.py:33-43,72-109`) are likewise beyond this object.
No C++ PathConstraint-specific test was found by searching `src/testers` for
`PathConstraint`/`pathConstraint`; the native corpus supplies constructor,
copy/assignment/null and ownership characterization missing from the Python
suite.

## Proposed Rust boundary and later integration

A small proposed API is `BranchConstraint` with private stored fields and
read-only getters; `PathConstraint` with `new`/`Default`, value `Clone`,
`assign_from`, `add_branch_constraint(..., Option<&NodeHandle>) -> Result`,
`branch_constraints() -> &[BranchConstraint]`, fallible source/taken/predicate
and multi-branch queries, and thread/comment getters and setters. Returning a
cloned `NodeHandle` from the taken predicate getter reproduces native shared
ownership. The Option boundary reaches the native null error without adding a
nullable public node invariant. This is an implementation proposal only; exact
API placement and the bridge remain subject to the concrete unit plan.

PathManager stores vectors of PathConstraint and adds modes, AstContext,
expression and Instruction-dependent behavior
(`src/libtriton/includes/triton/pathManager.hpp:49-57,87-94`). Its node-push
overload adds a logical-type check and symbolic tracking filter
(`src/libtriton/engines/symbolic/pathManager.cpp:233-253`), while its instruction
overload derives flags/addresses from expression evaluation and Instruction
metadata (`:155-228`). None of those checks belongs in this value object's
append operation. SymbolicEngine inherits PathManager and independently
requires architecture, modes, AstContext and callbacks
(`src/libtriton/engines/symbolic/symbolicEngine.cpp:23-38`). Those algorithms,
full Instruction effect data, symbolic state, taint and ARM execution remain
separate uncompleted integration work.
