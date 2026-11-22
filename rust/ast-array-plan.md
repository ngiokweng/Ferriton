# Native AST array-family port plan

Implementation completed under ADR-025 on 2026-11-21. The shared production
graph now supports ARRAY, SELECT, STORE and ARRAY declarations; the exact
behavior and verification evidence are summarized in
[ast-array-integration/README.md](ast-array-integration/README.md). The plan
below records the native characterization and approved implementation contract.

Original oracle: Triton
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Proposed unit

Extend the existing shared graph and binding-free `ferriton-ast-foundation-core`
with ARRAY, SELECT, STORE, array declarations and `getIndexSize`; do not create a
second graph or replace the C++ runtime. The single production implementation
remains `rust/ast-foundation-unit/src/port.rs`. After approval, bridge the new
`rust/reference/ast_array.py` scenario facade as `rust/ast-array-unit`; its
verification model must import that existing `port.rs`, like the statement
facade. Keep generated bindings tool-owned. Capture `inputs.jsonl` before editing
Rust.

The incremental analyzer currently sees fourteen ready Python adapters, with no
parse failures, UI, keep or blocked units. For the existing adapter set, its
`start_here` order is `numeric.py`, `concrete_cpu.py`, `ast_array.py`, followed
by the retained predicate, statement, scalar and transform AST adapters. This
array unit is third in the current analyzer snapshot and is the next proposed
AST-graph capability. No separate AST family is selected or started here. The
full analysis is saved in
[ast-array-planning/analysis.json](ast-array-planning/analysis.json).

The analyzer reports `triton` and `-ast-array-oracle` with dependency fit
`unknown`. The former remains the observation oracle, and the latter names the
native extension used only by the reference adapter; neither is a proposed Rust
runtime dependency. No existing crate replaces Triton's observable array graph.
Use the graph's current standard-library collections and verified lower-level
crates; do not silently invent a solver or C++ replacement. This adapter has no
test suite; its 101 explicit input scenarios are the native characterization
suite.

## Behavior established from native evidence

`ArrayNode` keeps its index size as `u32`, accepts the tested boundary values
0 through `u32::MAX`, has AST width/evaluation zero, and starts with one INTEGER
child holding the index size. The index size is separate from the byte cell
width. `ArrayNode::store(u64, u8)` updates a sparse map without rebuilding node
hashes or parents. Missing addresses read as zero. Its memory map is not part of
the AST hash.

`StoreNode` is an AST array node with width zero and cached evaluation equal to
its stored byte expression. It copies the underlying Array/Store sparse map,
then overwrites the selected low-64-bit address with one byte. A later direct
write to an older Array does not rewrite an already-created Store snapshot.
Nested stores copy and update their own maps. Symbolic byte values still supply
their ordinary cached expression value; initialization and ancestor recovery
preserve the observed mutation ordering.

`SelectNode` is not itself an array: it has width eight and caches the selected
byte from its Array/Store child. A 512-bit evaluated index is cast to `u64` for
the concrete map lookup; high bits are discarded. Numeric-index and index-node
factory overloads differ in error precedence: the numeric form first obtains
the array index size and constructs its bitvector, while the node form validates
the supplied children in `SelectNode::init` / `StoreNode::init`. In particular,
zero-size and non-array cases must preserve these source paths and messages.

ARRAY and STORE report `isArray() == true`, SELECT false, and REFERENCE follows
its existing cached referent category. Select/Store inherit the input array's
context. Array constructors and the tested operations retain their shape in all
three representations. Each array prints `Memory`; a direct array declaration
accepts ARRAY but rejects STORE. SMT, Python, and Pcode declarations of ARRAY
have distinct observed formats. ARRAY, SELECT and STORE use native IDs 257, 263,
and 269; traversal and typed searches include their ordinary ordered children.

The native implementation documents include these primary risks and source
locations:

- `../Triton/src/libtriton/ast/ast.cpp:294-367`: array width, initialization,
  hash, sparse writes and concrete lookup.
- `../Triton/src/libtriton/ast/ast.cpp:3057-3121`: SELECT constructors,
  validation precedence, cache behavior and index truncation.
- `../Triton/src/libtriton/ast/ast.cpp:3128-3231`: STORE constructor and
  validation order, value cache, copied memory, update and read behavior.
- `../Triton/src/libtriton/ast/ast.cpp:2329-2355`: declaration accepts only
  VARIABLE or ARRAY and copies native width/evaluation caches.
- `../Triton/src/libtriton/ast/ast.cpp:123-138,3762-3768`: array category and
  dereferenced index-size lookup.
- `../Triton/src/libtriton/ast/astContext.cpp:74-80,953-985`: typed factory
  contexts, concrete-index construction, initialization and collection.
- `../Triton/src/libtriton/ast/representations/astSmtRepresentation.cpp:89-92,
  350-369,493-503`; corresponding `astPythonRepresentation.cpp:89-92,
  348-367,493-504` and `astPcodeRepresentation.cpp:89-92,354-373,502-511`:
  array, declaration, select and store output.
- `../Triton/src/libtriton/includes/triton/ast.hpp:193-226,804-847` and
  `../Triton/src/libtriton/includes/triton/astEnums.hpp:84-87`: public array
  methods and enum IDs.
- `../Triton/src/testers/unittests/test_smt_array.py:15-130`: original concrete,
  symbolic, nested-load/store and solver/lifting usage. Solver and LLVM behavior
  is not included in this AST-node family.

## Native observations and validation

The new PyO3 reference extension builds against the retained, pinned DLL; it
adds observation calls only and does not compile replacement AST algorithms.
The characterization inputs cover array index sizes 0, typical sizes and the
`u32::MAX` boundary; sparse defaults, zero/byte updates and `u64` address
boundaries; map overwrite, copy and nested-store snapshots; 512-bit and symbolic
index evaluation; symbolically sourced byte updates; all three printers; modes;
ARRAY declarations; graph traversal/search; ARRAY references; and exact
initialization, mutation, recovery and index-size errors.

[Native verification](ast-array-planning/README.md) passes 105 scenarios and
1,072 operations in each run, repeated for ten identical native executions per
scenario. Eleven exact error messages are recorded, including zero and
over-limit index bitvectors rejected before SELECT initialization and ARRAY
declaration rejecting non-VARIABLE/non-ARRAY nodes. All 8,735 retained AST cases
also replay exactly across the foundation, bitvector, transform, predicate and
statement facades. The original checkout stays clean at the pinned commit; all
39 existing source-lock entries, 15 C++ source fingerprints and the retained DLL
hash are verified by `verify.py`. This is native characterization only; no
Rust recording, diff, gate, benchmark or production code result is claimed.

## Implementation proposal and checkpoint

After approval, add the three node kinds and their exact enum IDs in the one
shared production model. Add a sparse address-to-byte map to ARRAY and a copied
snapshot plus index size to STORE; keep memory out of AST hashes. Implement
SELECT/STORE overloads with separate concrete-index and child-index paths,
preserving their native validation order and caches. Add checked index-size and
byte-level accessors, array-aware declaration initialization and all three
printers, plus normal search/traversal/copy behavior. Keep map storage private
and expose only typed, fallible operations on node handles and contexts.

Focused Rust tests must exercise hash independence from direct writes, default
zero reads, low-64-bit index truncation, byte width and value bounds, snapshot
isolation, nested stores, symbolic cache propagation, parent/error recovery,
zero-width array metadata, all printers and declarations. The Python facade
must expose only the `scenario(str) -> str` verification call; it must not add a
runtime dependency or duplicate the production graph.

The implementation checkpoint will require the new unit and the foundation,
statement, predicate, transform, bitvector and numeric retained diffs/gates to
pass, plus a binding-free external Rust consumer and locked workspace checks.
Bridge-inclusive benchmark and all shadow modes/replays are still required by
the migration workflow. Stop after that unit checkpoint, before planning the
solver/LLVM family, native execution engines or any wider cutover.

ARRAY/SELECT/STORE and array declaration behavior are the only proposed additions
in this plan. Solver queries, Triton-to-Z3/Bitwuzla array conversion, the
symbolic/concrete memory engine, callbacks, execution Context, IR and ARM
instruction execution remain outside the unit. Invalid native pointers, cycles,
allocation failure, non-Windows targets and any behavior not represented in the
finite corpus remain excluded. No behavior tolerance or intentional difference
is proposed.

**Implementation checkpoint:** the approved three-kind ARRAY/SELECT/STORE and
ARRAY declaration unit is complete. Its zero-width/full-`u32` metadata,
low-64-bit lookup, sparse byte snapshots and binding-free shared-core boundary
are implemented and covered by the checkpoint above.
Do not edit production Rust until the plan and first unit are approved.
