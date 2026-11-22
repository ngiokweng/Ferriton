# Native PathManager port plan

Implementation checkpoint: approved and completed under ADR-031. Original
Triton oracle:
`0ff0315021c416995e169334b25eb84f818caaeb`. This plan continues the symbolic
state family after [PathConstraint](path-constraint-integration/README.md) and
[Instruction data/effects](instruction-integration/README.md). It does not claim
that `SymbolicEngine`, taint propagation, callbacks, or instruction execution
are implemented.

## Bounded unit and dependency order

Implement the native `PathManager` behavior on the existing shared AST graph,
reusing the completed `PathConstraint`, `Instruction`, `SymbolicExpression`,
`Modes`, and `AstContext` types. The first unit contains the stored path list,
its copies and projections, the three native `pushPathConstraint` overloads,
path-predicate construction, address-reachability predicates, range/thread
filtering, pop, and clear.

Put production additions and verification-only scenario operations in
`rust/ast-foundation-unit/src/port.rs`, which is also compiled by the existing
binding-free `ferriton-ast-foundation-core`. The approved implementation
bridges a thin `rust/path-manager-unit` from
`rust/reference/path_manager.py`. Do not create a second AST or path model,
solver dependency, external registry dependency, or original-code fallback.
Check the actual native C++ implementation with a pinned native helper, not
with a Python `TritonContext` execution fixture.

The PathManager scope is intentionally separate from `SymbolicEngine`'s
variable/expression ID allocation, weak symbol tables, register aliases,
concrete-state synchronization, byte/aligned/array symbolic memory, effective
addresses, simplification callbacks, and engine-driven expression creation.
Those operations form the next state-integration plan; a standalone path manager
does not complete them. Taint remains its own dependent unit. Solver and LLVM
remain outside this unit and the already agreed disabled-solver oracle profile.

## Native contract to preserve

The original holds an insertion-ordered `vector<PathConstraint>` and shared
`Modes` and `AstContext` owners. Copying or assigning it copies the vector and
rebinds those shared owners to the source manager. Branch constraints are copied
values whose predicate handles stay shared. `getPathConstraintsOfThread`
filters in original order and returns copies; the unfiltered getter exposes the
entire ordered sequence. Preserve append order, duplicate constraints, shared
AST identity, mode/context sharing, and object lifetime without adding AST
parent edges.

Range extraction has an observable boundary quirk. If `start > size` it returns
empty. If `start < size` and `end > size`, it returns `[start, size)`. If
`start < end < size`, it returns `[start, end)`. Every other case throws the
source error, including `start == size`, `end == size`, a reversed range, and
`(0,0)` on an empty manager. Keep that behavior; do not normalize it into a
conventional half-open range API.

`getPathPredicate` starts with native `bvtrue == bvtrue`, then left-folds the
taken predicate from each constraint in insertion order. An empty manager
therefore still returns that equality node. An all-false constraint throws
through the existing `PathConstraint` getter. It is not a solver query.

`getPredicatesToReachAddress(target)` scans constraints and each branch in
stored order, starting from the same true predicate. It appends the prefix
predicate when a branch's source matches `target`, appends prefix AND branch
predicate when its destination matches, and for every single-branch record
with nonzero source and destination and an EQUAL predicate it additionally
builds the dynamic-target equality using the EQUAL node's first child width.
These rules can yield multiple or duplicate entries and include either stored
branch regardless of its `taken` bit. After each constraint it folds the first
taken predicate into the prefix. Preserve output order, duplicate results and
the native failure from an all-false constraint; do not add branch solving or
reachability heuristics.

For the instruction/expression overload, fetch the non-null expression's AST;
then apply `PC_TRACKING_SYMBOLIC` to AST symbolization and `ONLY_ON_TAINTED` to
the expression taint flag, in that order. Skips occur before address, width,
and branch handling. Otherwise use instruction address as source, the root's
evaluated value truncated to u64 as destination, and the root's original width.
Zero width throws. Strip the child from a root ZX only after saving that value
and width. For a remaining ITE create two records in then/else order, with
condition / NOT(condition) predicates and `taken` determined by equality to
the saved destination; copy the instruction thread ID. Other roots create one
taken equality constraint. Do not independently simplify, sort, or validate
these values.

The AST-node/comment overload checks logical category before symbolic tracking,
skips only when `PC_TRACKING_SYMBOLIC` is on and the node is not symbolized,
then appends one always-taken `(source=0, destination=0)` record and preserves
the comment. It does not consult `ONLY_ON_TAINTED` and does not set a thread ID.
The PathConstraint overload unconditionally appends a copy, including empty or
all-false values. `pop` on empty is a no-op; clear removes every stored path.

That direct append also accepts a non-null, nonlogical taken predicate. The
append succeeds and remains visible in manager state; a later path-predicate or
reachability query fails when native `land` construction validates the
predicate, with `LandNode::init(): Must take logical nodes as arguments.` This
is an AST-builder error after storage, not a PathManager push-time check. Keep
the append and query-failure boundary explicit and do not add logical
validation to the `PathConstraint` overload.

Preserve these three exact reachable PathManager errors:

- `PathManager::getPathConstraints(): Invalid items extraction.`
- `PathManager::pushPathConstraint(): The node size cannot be zero.`
- `PathManager::pushPathConstraint(): The node must be a logical node.`

The instruction overload's null AST guard occurs after
`SymbolicExpression::getAst()`, which itself throws for a null root. Record the
native `SymbolicExpression::getAst(): No AST defined.` error. A null outer
expression handle, null AST-node argument before `isLogical()`, malformed
equality children, and malformed ZX/ITE child lists are undefined/forged native
inputs and remain outside the valid domain; do not synthesize them to claim
PathManager error coverage. Invalid range and empty taken-predicate errors also
retain their exact existing native messages. The nonlogical-predicate case is
different: it is constructible through the public PathConstraint API, so record
both the successful append and the later exact `LandNode::init()` error.

The source risks are in the pinned sibling `../Triton` checkout:

- `src/libtriton/engines/symbolic/pathManager.cpp:19-33`: copy and assignment
  copy path data and share/rebind modes and AST context.
- `:38-83`: ordered getters, thread filtering, range edge behavior and error.
- `:88-151`: current-predicate fold and address-reachability order, duplicate
  candidates, and direct-branch EQUAL special case.
- `:155-231`: expression filters, evaluation/width timing, ZX handling, ITE
  then/else records and direct branches.
- `:234-257`: logical-node validation, symbolic-mode skip, zero addresses and
  comment behavior.
- `:258-273`: unvalidated append, empty pop and clear.
- `src/libtriton/includes/triton/pathManager.hpp:46-105`: public signatures,
  owned dependencies and protected path sequence.
- `src/libtriton/engines/symbolic/pathConstraint.cpp:55-87`: first-taken and
  empty/all-false getter errors, reused during path folds.
- `src/libtriton/engines/symbolic/symbolicExpression.cpp:63-68`: missing-root
  exception precedence.
- `src/libtriton/includes/triton/modesEnums.hpp:37-38` and
  `src/libtriton/modes/modes.cpp:17`: tracking flags and the default enabled
  symbolic-PC mode.

The project reuses its existing AST, expression, instruction and mode models;
container/lifetime behavior is a partial design fit and must be exercised
through the binding-free core. The solver dependency stays explicitly disabled
and no missing crate is invented for this data/list and AST-construction unit.

## Measured repository-analyzer boundary

The rust-anything analyzer reads the Python observation and maintenance tree,
not Triton's C++ engine classes. Its current repository snapshot is saved in
[analysis.json](path-manager-planning/analysis.json): two Python packages, 71
source files, 27 units, no parse errors or UI, 15 ready, five caution and seven
blocked. No original implementation unit is marked `keep`. Its `start_here`
rank begins with the already completed CPU/value/AST integration adapters;
those are not candidates to replace the separately inventoried C++
PathManager/engine work. The seven blocked units are Python tooling/observation
units, including the native planning verifier; this is not a C++ migration
blocker. The 17-entry measured reference map has 16 existing exact Rust ports
and one unported `path_manager.py` observation facade.

The analyzer reports `path-manager`, `-path-manager-oracle`, `corpus`,
`path-constraint` and `instruction` with crate fit `unknown`. The two completed
data units are reused from the shared source. `-path-manager-oracle`, corpus and
the new reference facade are test infrastructure; no production drop-in crate
is identified or required. The reviewed native dependencies and their exact
algorithms are listed in the source research; the core implementation remains
application code over the existing types.

## Native observation and implementation gate

The planned seam extends the retained native AST/PathConstraint observer and
calls the actual C++ `PathManager` methods linked from the pinned build. Its
small Python adapter accepts JSON operations and serializes native results;
it does not reconstruct branch or path algorithms in Python. Record copies,
range endpoints, filtering, ordered folds, address-target queries, all three
push overloads, mode changes, error-time mutations, and staged ownership.
Include empty, one-branch, multi-branch, ITE, ZX-wrapped ITE, direct EQUAL,
false-branch, nonzero-address, u32/u64-boundary, symbolized, un-symbolized,
tainted, untainted, zero-width and nonlogical cases. Repeat each native
observation ten times and require byte-identical results. Replay all retained
AST/PathConstraint/Instruction recordings through the extended seam.

The implementation ran `analyze`, bridge and record before changing Rust. It
adds production behavior and verification operations only in the shared
`port.rs`, with focused tests for ranges, fold order, reachability branches,
mode-filter precedence, thread/copy semantics, reachable errors and empty
pop/clear. It requires exact new and retained diffs, all gate checks,
bridge-inclusive benchmark, every shadow mode, locked workspace validation
and a typed binding-free consumer. The observation facade is not an
instruction-execution performance benchmark. The tool's size accounting
includes the native PathManager and required native value sources.

The completed planning corpus contains 67 scenarios and 1,514 operations per
run. Every scenario produced byte-identical output across ten native runs. It
covers six range sizes, 16 reachability cases, eight fold cases, 17
instruction/expression cases, eight mode-precedence cases, copy/assignment,
thread filtering, pop/clear, zero-width and nonlogical errors, and the direct
PathConstraint append boundary. The verifier observed the exact native errors,
replayed 11,037 retained AST/PathConstraint/Instruction cases, ran four
unchanged original test methods twice, rejected eight malformed transports,
and confirmed 39 source-lock entries, 27 native source fingerprints, the
pinned DLL hash and a clean oracle checkout. The planning-stage preservation
audit contains 3,909 prior artifacts; its five checkpoint-document changes
and generated `PORT_MAP.md` are recorded in that planning snapshot.

PathManager implementation is complete: the bridge matches 278/278 recorded
cases, its gate passes 12/12, all eight directly affected retained facades
replay 11,037/11,037 cases and pass their gates, and the bridge-inclusive
benchmark measures 1.32x. The generated shadow passes all four modes. Locked
workspace checks and the typed binding-free consumer pass. The implementation
audit preserves 3,884 of the 3,909 planning-baseline artifacts byte-for-byte;
its 25 expected changes, including all rebuilt facade binaries, are itemized in
[preservation.json](path-manager-integration/preservation.json). See the final
[implementation checkpoint](path-manager-integration/README.md) and
[validation](path-manager-integration/validation.json). The wider
SymbolicEngine/state plan remains separate.
