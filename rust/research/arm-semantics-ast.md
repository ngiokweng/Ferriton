# ARM semantics: AST, numbers, modes and callback dependencies

Research checkpoint: 2026-11-21. Source is the sibling Triton checkout at commit
`0ff0315021c416995e169334b25eb84f818caaeb` (confirmed with `git rev-parse HEAD`).
Paths below are relative to `../Triton/`, unless stated otherwise. This report is
planning evidence; no new Rust unit has been implemented or gated.

## Dependency boundaries and cycles

`AstContext` is not a small independent prerequisite which can be completely ported
before symbolic-expression objects. The relevant source dependency graph is:

```text
Modes (leaf) ----------------------------------------------+
SymbolicVariable metadata (leaf) ---------------------+    |
                                                     v    v
       [ AST nodes <-> AstContext <-> representation printers ]
                 ^                         |
                 |                         v
                 +----- SymbolicExpression metadata/AST -----+

Callbacks -> AST + Register + MemoryAccess + Context interface
SymbolicEngine -> AST SCC + Modes + callbacks + architecture
ARM semantics -> SymbolicEngine + TaintEngine + AstContext + architecture
```

The strongly connected component here is a source/type dependency boundary, not a
claim that every object owns every other object strongly:

- Nodes retain an `AstContext` (`src/libtriton/ast/ast.cpp:31`, `:57`). Context
  factories construct and initialize nodes (`astContext.cpp:101`, `:110`).
- Reference nodes retain a symbolic expression and read its AST, evaluation,
  type, width, symbolization and depth (`ast.cpp:3019`, `:3025`). Conversely
  `SymbolicExpression` owns an AST and `setAst` reconnects parents, then may
  reevaluate ancestors (`engines/symbolic/symbolicExpression.cpp:26`, `:202`).
- Nodes print through their context (`ast.cpp:285`); the context owns representation
  state (`includes/triton/astContext.hpp:18`, `astContext.cpp:1118`, `:1128`).
  The dispatcher instantiates SMT, Python and Pcode printers and defaults to SMT
  (`ast/representations/astRepresentation.cpp:25`). Each printer traverses nodes.
- Variable nodes use metadata from `SymbolicVariable` and concrete values held by
  the context (`ast.cpp:3339`). `SymbolicVariable` itself includes no AST header
  (`includes/triton/symbolicVariable.hpp:11`). It can be ported first.
- Modes are an independent set of enabled enums (`modes/modes.cpp:16`, `:35`).
  Only `PC_TRACKING_SYMBOLIC` is initially enabled; `clearModes()` clears the set,
  rather than restoring constructor defaults (`modes.cpp:17`, `:54`).
- Callback types expose Context, Register/MemoryAccess, 512-bit values and AST
  replacement (`includes/triton/callbacks.hpp:46`, `:60`, `:75`). Simplification
  callbacks run in registration order and cannot return a null node
  (`callbacks/callbacks.cpp:193`). Treat callback reentry and mutation order as
  observable integration behavior, not an inert list of notifications.

The eventual AST unit should therefore own nodes, context, representations and
symbolic-expression AST/reference behavior together (or stage internals within
one gated component). Do not use placeholder expression objects and claim full
AST completion. `Modes` and `SymbolicVariable` can be earlier bounded units.

## Recommended first bounded unit: SymbolicVariable metadata

Primary implementation: `src/libtriton/engines/symbolic/symbolicVariable.cpp`
(128 physical lines); public header `includes/triton/symbolicVariable.hpp`
(139 physical lines). Support contracts: `symbolicEnums.hpp:11` (`SymVar_` name),
`:50` (variable kinds), and `cpuSize.hpp:74` (maximum 512 bits).

Port the native constructor with explicit type, origin, id, size and alias;
copy construction/assignment; seven metadata getters; alias/comment setters;
stream formatting and id ordering. The constructor builds `SymVar_<id>`, starts
with an empty comment, then rejects size greater than 512 before rejecting zero
(`symbolicVariable.cpp:18`). Copies preserve every field (`:39`, `:50`), alias
changes do not rename the variable (`:77`, `:97`), text is alias-or-name followed
by `:<size>` (`:107`) and native less-than compares only IDs (`:122`). There is
no AST, architecture, solver or numeric big-integer dependency in this class.
The standard library suffices for its production implementation.

**ID allocation belongs to SymbolicEngine**, not this metadata object. The engine
increments the counter before invoking the constructor and inserts the successful
object into its variable table (`symbolicEngine.cpp:377`, `:663`). A failed
zero-width or over-512 construction therefore consumes an ID through the engine
factory. Do not invent a global allocator inside the metadata type, and do not
silently include engine allocation/ownership in this small unit.

The Python API exposes all seven getters (`getBitSize` corresponds to native
`getSize`), setters, string form and comparisons (`bindings/python/objects/
pySymbolicVariable.cpp:267`, `:228`). A variable is normally produced by the
engine's `newSymbolicVariable`, `symbolizeRegister` or `symbolizeMemory` APIs;
the binding's `tp_new`/`tp_init` merely allocate a wrapper, not a standalone native
constructor (`pySymbolicVariable.cpp:212`). **Do not directly construct a Python
SymbolicVariable wrapper and dereference it as an oracle.**

Suggested oracle seam: add a native test helper which safely constructs this
class directly and marshals explicit type/origin/id/size, copy/assignment and
mutations. That isolates metadata from engine allocation and observes arbitrary
valid IDs/origins without synthesizing engine state. Reuse the existing native
probe infrastructure, pin implementation/header/enums fingerprints, and put a
thin Python scenario adapter over the helper for `analyze -> bridge -> record`.
Keep bridge/runtime transport out of the production Rust value type.

Characterization should include size 0, 1, 511, 512, 513 and u32 boundaries;
valid kind IDs; origin and id boundaries allowed by their native types; empty,
ASCII, Unicode and embedded-NUL aliases/comments via native transport; independent
alias/name/comment changes; duplicate IDs and ordering; copy/assignment. Limit
native enum inputs to the declared enum values instead of undefined casts.
Test embedded NUL through native output explicitly: Python getter conversions
use C strings (`pySymbolicVariable.cpp:156`) and are not sufficient proof of the
native `std::string` contract. Engine failure-ID consumption is a separate future
integration case, not metadata constructor behavior.

Existing tests: `src/testers/unittests/test_symbolic_variable.py:14` verifies IDs,
names, kinds, widths, comments, formatting and alias independence; later solver
model tests depend on Z3. Reproduce the metadata workload against ARM contexts,
and retain the original tests as reference rather than porting their x86 fixture.

## Numeric and AST semantic risks

The native build supports fixed unsigned/signed 80/128/256/512-bit types, using
Boost or the bundled wide-integer implementation depending on configuration
(`includes/triton/tritonTypes.hpp:16`, `:44`, `:65`, `:98`). The oracle was built
without Boost. AST bitvector widths are **1 through 512**, independent of the
32/64-bit ARM register widths (`ast.cpp:2168`, `cpuSize.hpp:74`).

| Risk | Source evidence and required characterization |
| --- | --- |
| Fixed-width wrapping and truncation | `ast.cpp:72`, `:2185`: use a 512-bit mask and per-node width masks; arbitrary-precision arithmetic alone changes behavior. Include widths 1, 31/32, 63/64, 127/128, 255/256, 511/512. |
| Division by zero is defined | Unsigned division returns all-one mask (`ast.cpp:1742`); signed division returns 1 for negative numerator, otherwise all-one mask (`:1200`). It must not panic or throw merely because the divisor is zero. |
| Signed remainder differs from signed modulo | `bvsrem` derives truncating quotient remainder (`ast.cpp:1630`), while `bvsmod` uses `((a % b) + b) % b` (`:1565`); both return the numerator for zero divisor. Test every sign combination and min/-1 at width 512. |
| Shift counts narrow to u32 | Arithmetic, logical-right and left shifts cast the evaluated count (`ast.cpp:613`, `:696`, `:1379`). Test counts above 2^32, 511/512 and above operand width; native wide-integer shifts are not Rust's wrapping primitive shifts. |
| Rotations depend on modes and AST shape | `astContext.cpp:393`: SYMBOLIZE_INDEX_ROTATION builds bvsmod/shift/or ASTs; without it the count is concretized into an integer child. CONSTANT_FOLDING can replace the expression with a constant (`:383`). Equal numeric values do not imply equal observable ASTs. |
| Hash/type/depth are public | `AbstractNode::equalTo` compares evaluation, width, hash and depth (`ast.cpp:158`); `getHash` returns a uint512 (`:171`). Rust's random HashMap hash is not a substitute for Triton's formulas (`:3483`, `:3491`). |
| Mutation and object lifetime | `setChild` rewires parent links and initializes ancestors (`ast.cpp:257`); parents use weak pointers with multiplicity (`:194`, `:212`). Context keeps weak variable nodes and rejects dead variables (`astContext.cpp:1018`, `:1075`). Preserve graph aliasing and update propagation with no unsafe Rust. |
| Deep graphs | Context retains nodes at depth multiples of 10000 to bound recursive destruction (`astContext.cpp:46`). An uncomplicated recursive enum/drop implementation can overflow on real graphs even if value tests pass. |
| Memory arrays | SELECT returns 8-bit values while ARRAY/STORE are array nodes (`ast.cpp:123`); MEMORY_ARRAY, SYMBOLIZE_LOAD/STORE are real execution modes (`modesEnums.hpp:35`). Do not silently omit them from the final ARM dependency scope. |

## Candidate Rust dependencies and fit

Primary dependency research used locally installed crate source, not a secondary
recommendation. No new registry dependency has been added.

| Need | Candidate | Fit | Evidence / limitation |
| --- | --- | --- | --- |
| SymbolicVariable metadata and Modes | Rust std String, integers, sets and Clone | Full primitive fit | Native leaf implementations above have no external arithmetic dependency. Source semantics, enum values and formatting still must be ported and recorded. |
| 1..512-bit arithmetic | `num-bigint` 0.4.8 + `num-traits`/`num-integer` | Partial | Local source `C:/Users/jason/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/num-bigint-0.4.8/src/lib.rs:13` describes BigUint digit vectors and signed BigInt. Cargo.toml pins Rust 1.60 and MIT/Apache-2.0. The crate is arbitrary precision, so explicit native-width reduction, signed conversion and division-zero handling remain necessary. Its division implementation panics on zero (`src/biguint/division.rs:174`), unlike Triton AST. |
| AST graph ownership | Rust std Rc/Weak + RefCell or arena IDs | Partial design candidate | Safe primitives can express the source's mutable shared graph; no claim yet that a selected ownership design preserves aliasing, lifetime and deep drop behavior. Decide during AST unit design, then characterize it. |
| AST constructors, Triton hash and representations | No drop-in replacement verified | Unknown/none as complete Triton API replacement | This is application behavior to port; generic SMT libraries do not establish compatible node types, hashes, mutation or printing. Flag the absence before choosing the AST unit rather than silently replacing it with a solver expression tree. |

Primary public crate reference: <https://docs.rs/num-bigint/0.4.8/num_bigint/>.
The locally read code is sufficient evidence for the partial-fit classification;
the full numeric adapter still requires independent differential cases before a
crate/version choice is considered validated.

## Existing oracle coverage and smoke observations

The existing exact-source `rust/oracle-native/triton.pyd` exposes AstContext
builders and AstNode evaluation, width, mask, type, depth, hash, parents, children,
setChild, variable/expression references and printing (`pyAstNode.cpp:57`, `:73`,
`:112`, `:157`, `:375`). It can characterize most AST behavior without native
helpers. C++ lifetime ownership and null/native overloads need separate probes.

Existing primary tests to harvest: `test_ast_eval.py:37` (all arithmetic families,
division, shifts, rotations, signed modulo/remainder), `:655` (rotation mode),
`test_ast_reference.py:20` (SSA references), `test_ast_representation.py:209`
(SMT/Python text), `test_ast_lifetime.cpp:120` (surviving parents), `:133`
(repeated-child replacement), `:181` (duplicate/unrolled expression replacement),
plus test_ast_deep.py, test_ast_duplication.py, test_ast_simplification.py and
test_ast_utils.py. Some evaluator tests compare with solver backends
(`test_ast_eval.py:28`); current solver-disabled oracle cannot validate those
backend APIs. Native AST evaluation itself remains available.

A read-only smoke process loaded the exact local pyd (module parent asserted),
created an AArch64 context, then observed: an 8-bit undefined variable has id 0,
name `SymVar_0`, origin 0, kind 2; Unicode alias/comment roundtrip; unsigned
255/0 at width 8 evaluates to 255, signed -1/0 to 1; getHash returns a Python
integer. Attempting engine-created sizes 0 then 513 raised the two native error
messages and the next successful engine variable had id 3. These smoke results
corroborate the source but are **not recorded characterization cases or a gate**.
