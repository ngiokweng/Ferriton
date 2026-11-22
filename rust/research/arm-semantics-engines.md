# ARM execution: symbolic, taint and path dependencies

Research date: 2026-11-21. Source paths below are relative to the pinned sibling
`../Triton/` checkout, commit `0ff0315021c416995e169334b25eb84f818caaeb`.
This is a dependency/characterization plan, not an implementation or a completed port.

## Required dependency graph and cycles

```text
ARM32/AArch64 semantics
  -> Architecture / concrete CPU / Instruction / operands
  -> AST context and graph
  -> SymbolicEngine
       -> SymbolicSimplification -> symbolic-simplification callbacks
       -> PathManager -> PathConstraint -> AST
       -> SymbolicVariable
       -> SymbolicExpression <-> AST ReferenceNode / AST context
       -> Architecture, Modes, concrete-access callbacks
  -> TaintEngine -> SymbolicEngine + CpuInterface + Modes

Context -> all above + IrBuilder + optional solver/lifting services
SolverEngine -> AST -> optional Z3/Bitwuzla interface
```

Evidence:

- `src/libtriton/context/context.cpp:539` initializes the symbolic engine first,
  solver second, taint third, then lifting and `IrBuilder` (`:542`, `:546`, `:550`,
  `:554`, `:558`). This orchestration is larger than either ARM instruction class.
- `src/libtriton/engines/symbolic/symbolicEngine.cpp:23` requires architecture,
  modes, AST context and callbacks. It inherits both simplification and path
  management (`:27`, `:28`); its null-architecture error occurs before register
  vector sizing (`:32` through `:43`).
- `src/libtriton/includes/triton/symbolicEngine.hpp:60` lists the two base classes.
  Engine maps retain weak variable/expression references (`:75`, `:78`) while
  register, byte-memory and aligned-memory state retain strong expressions
  (`:81`, `:84`, `:87`, `:90`). A permanent owning map would change lifetime/dead
  variable behavior (`symbolicEngine.cpp:236`, `:450`).
- `src/libtriton/includes/triton/ast.hpp:789` defines ReferenceNode with a strong
  SymbolicExpression reference (`:794`); SymbolicExpression owns its AST
  (`src/libtriton/engines/symbolic/symbolicExpression.cpp:26`). Its `setAst`
  reconnects the old node's parents (`:202`). AST/reference/expression identity
  and mutation therefore form one representation/ownership problem. Keep these
  coupled data types in one core, rather than introducing circular Cargo crates.
- `src/libtriton/includes/triton/ast.hpp:878` VariableNode holds a symbolic
  variable; the variable value object itself has no AST dependency.
- `src/libtriton/engines/taint/taintEngine.cpp:17` requires modes, SymbolicEngine
  and CpuInterface, rejecting a null symbolic engine (`:22`). Memory taint
  operations update existing symbolic byte expressions' `isTainted` (`:260`,
  `:279`, `:299`, `:333`, `:352`, `:372`); a stand-alone set of tainted addresses
  is insufficient for exact execution behavior.
- `src/libtriton/engines/symbolic/symbolicSimplification.cpp:183` invokes
  registered simplification callbacks (`:190`, `:205`). Its basic-block dead-store
  elimination constructs a temporary Context (`:226`, `:236`), creating a wider
  Context/IR dependency cycle if that optional utility is put in the initial core.
  Separate that utility from the basic AST callback simplifier in the plan.

## Bounded units and order

### Shared data closure, rather than independent C++ directory ports

The SCC extends beyond AST and SymbolicExpression when full native object APIs
are included. `MemoryAccess` owns an LEA AST (`includes/triton/memoryAccess.hpp:64`,
getter `:81`, setter `:153`), while SymbolicExpression owns an origin MemoryAccess
(`engines/symbolic/symbolicExpression.cpp:27`, `:246`). Instruction effects own
memory/register/immediate plus AST pairs (`includes/triton/instruction.hpp:78`,
`:81`, `:84`, `:87`, `:90`) and a vector of SymbolicExpressions (`:125`).
Architecture includes Instruction, MemoryAccess, callbacks and CpuInterface
(`includes/triton/architecture.hpp:17` through `:23`). Full Callbacks owns a
Context reference (`includes/triton/callbacks.hpp:82`); all callback signatures
receive Context, and symbolic simplification receives/returns AST (`:46`, `:53`,
`:60`, `:67`, `:75`). Consequently a literal include-graph port would pull
Context, architecture, AST, expressions and callbacks into one enormous SCC.

Use one shared Rust model/arena or graph core for mutually referencing **data**,
and separately characterized operations on that model. A planned instruction
metadata checkpoint can verify its constructor/copy/effect-container operations
after the shared node/expression handles exist. It must not claim that instruction
execution or full Architecture/Context is complete. Likewise a callback registry
checkpoint may validate registration/order/reentrancy through a declared context
facade, but full callback effects require later execution integration. Avoid
circular Rust package dependencies by keeping these shared contracts in the same
crate; split algorithm modules, not mutually owning model crates.

| Blocked unit | Concrete prerequisite before full gateable behavior |
| --- | --- |
| SymbolicExpression + AST references | Common AST/expression identity, node mutation and origin MemoryAccess model; fixed-width evaluator and representations |
| Full MemoryAccess | Shared AST handle plus register/immediate/BitsVector values; LEA building needs SymbolicEngine/architecture and is a later algorithm (`symbolicEngine.cpp:1262`) |
| Full Instruction effect API | Shared memory/operand/AST/expression model; effect population still requires semantics |
| Full Architecture + callbacks | Existing CPUs plus instruction/operand model and Context-facing callback contract; callback effects require end-to-end integration |
| PathConstraint/PathManager | Shared AST/logical operations, expression and instruction data; no solver required |
| SymbolicEngine | Architecture/CPU facade, shared AST/expressions, paths, modes and simplification callbacks |
| TaintEngine | SymbolicEngine byte expressions, modes, parent register metadata and memory model |
| ARM semantics / Context processing | All above, IrBuilder sequencing and exact instruction/CPU integration |
| Solver-enabled API | Separate solver-capable oracle, validated backend bindings and AST conversion; not blocking ordinary ARM execution |

| Order | Unit | Why it is bounded / prerequisites |
| --- | --- | --- |
| First candidate | SymbolicVariable value type | Constructor/copy/assignment/getters/setters/formatting; standard strings and fixed-width metadata only. No AST, CPU, solver or symbolic engine required by the native class. |
| Foundation | Modes and numeric/value contracts | Modes can be independent. Full callbacks and AST-bearing instruction/operand objects cannot be marked independently complete here. |
| Core | AST/context + SymbolicExpression data + reference graph + AST-bearing operand data | Cohesive ownership and mutation representation; requires fixed-width numeric decisions and variable type. |
| Integration contracts | Instruction effect records, architecture and callback facade | Build on the shared graph types, reuse verified CPU behavior; no claim of completed Context/execution yet. |
| Path | PathConstraint and PathManager | Requires AST and expression/instruction metadata, not a solver. |
| State | SymbolicEngine | Requires all above plus architecture concrete state, callback simplification, register aliasing and byte/array memory. |
| Taint | Full TaintEngine | Requires symbolic byte expressions and shared CPU/mode handling. |
| Execution | ARM semantics and Context/IrBuilder glue | Full effects include AST expressions, instruction metadata, taint, concrete state and path predicates. |
| Optional service | Solver-enabled querying / solver simplification | A separate build-profile capability; not a prerequisite for basic symbolic execution. |

The source class `SymbolicVariable` is the strongest first candidate for a small
gateable port. It does not pretend to implement SymbolicEngine. Its constructor
takes type, origin, caller-supplied id, bit width and alias
(`src/libtriton/engines/symbolic/symbolicVariable.cpp:18`). It initializes name to
`SymVar_<id>`, comment to empty, checks width greater than the maximum before zero
(`:24` through `:36`), and supports copy/assignment (`:40`, `:51`), independent
alias/name (`:70`, `:80`, `:105`), comments (`:75`, `:110`), and display
`alias-or-name:size` (`:115`). The limit is 512 bits
(`src/libtriton/includes/triton/cpuSize.hpp:74`, `:76`); enum order is memory,
register, undefined (`src/libtriton/includes/triton/symbolicEnums.hpp:48`).

The Python `newSymbolicVariable(size, alias)` API is an engine factory, not the
native constructor: it cannot independently provide id/type/origin/copy. Use a
native oracle helper for complete native value-type coverage; a Python wrapper
can provide characterization transport as in the existing ARM-property unit.
Do not silently add factory semantics to the value-type unit. In particular,
`symbolicEngine.cpp:663` consumes an id **before** the constructor validates size
(`:664`, `:666`). A failed factory call still advances the next id.

## Semantic traps to record before engine porting

1. **Taint is per parent register and byte.** Query, taint and untaint use register
   parent IDs (`taintEngine.cpp:98`, `:119`, `:126`); pointer-taint mode checks
   base, index and segment registers (`:62`, `:72`). Record AArch64 W/X aliases,
   ARM32 flags, overlapping byte ranges and wrapping u64 addresses.
2. **Taint return values and expression flags differ from retained sets.**
   `unionMemoryImmediate` uses the comma expression
   `if (this->isMemoryTainted(memDst), false)` and always returns false
   (`taintEngine.cpp:546`). The caller writes that return flag into every existing
   destination byte expression (`:260`), while the tainted-memory set is retained.
   Preserve the quirk; correcting it would require explicit known-difference approval.
3. **Memory-to-memory taint uses different widths.** Assignment loops over source
   size (`taintEngine.cpp:438`), union over destination size (`:503`), and public
   expression-flag updates loop over destination size (`:352`, `:279`). Include
   unequal sizes and overlap in both directions.
4. **Error-time mutation and identity matter.** Variable ids can be consumed on
   failure; expression ids are allocated before simplification callbacks
   (`symbolicEngine.cpp:411`, `:414`). Weak-map expiry and shared AST references
   must be observable in characterization rather than normalized away.
5. **Path constraints are ordered, mode-dependent objects.** PathManager creates
   an initial logical-true predicate and folds taken predicates in order
   (`pathManager.cpp:92`), skips non-symbolized/untainted expression constraints
   according to modes (`:166`, `:170`), strips a ZX node (`:181`), and turns ITE
   into two branch records (`:188`). A standalone logical constraint has source
   and destination zero (`:234`). Thread ID/comment/copy, pop-empty and clear
   matter (`:51`, `:264`, `:271`).
6. **Do not regularize odd range behavior.**
   `PathManager::getPathConstraints(start,end)` returns empty for start beyond the
   count; trims end only when greater than the count; its normal subrange branch
   requires `end < count`, so `end == count` can throw (`pathManager.cpp:65`).
   Characterize all equal/boundary/reversed pairs.
7. **PathConstraint does not enforce one taken branch.** It appends non-null
   branch ASTs (`pathConstraint.cpp:43`), and getters return the first taken
   branch (`:55`, `:64`, `:73`). An empty constraint errors on multi-branch query
   (`:82`); thread id defaults to unsigned -1 (`:17`).
8. **Symbolic memory and concrete effects are coupled.** Symbolizing memory
   supports aligned and array modes (`symbolicEngine.cpp:583`); register
   symbolization rejects immutable registers (`:632`, `:640`). Assignment checks
   parent-only and matching widths (`:1143`, `:1170`); LEA AST construction is
   architecture-sensitive (`:1262`). Include zero registers, aliases, byte
   extraction, concrete synchronization and callbacks.

## Solver boundary and crate fit

`SolverEngine` is not a prerequisite for constructing expressions or executing
the instruction semantics: ARM semantics classes require architecture, AST,
symbolic and taint engines, not a solver. Solver construction selects Z3 or
Bitwuzla only when the associated compile-time interfaces exist
(`src/libtriton/engines/solver/solverEngine.cpp:18`). CMake supports enabling each
independently (`CMakeLists.txt:26`, `:29`, `:31`; interface file lists at
`src/libtriton/CMakeLists.txt:172`, `:182`, `:191`).

The existing source oracle was intentionally built with Z3/Bitwuzla/LLVM disabled
(see [oracle-and-capstone.md](oracle-and-capstone.md)). That build can characterize
symbolic/taint/path/ARM execution; it cannot establish solver-enabled equivalence.
Without a solver, model APIs return empty containers, `isSat` returns false and
name is `n/a` (`solverEngine.cpp:90`, `:97`, `:104`, `:111`); some configuration
APIs instead throw (`:34`, `:41`). Do not confuse false-on-unavailable with an
UNSAT proof. Solver-based AST simplification specifically needs Z3
(`src/libtriton/context/context.cpp:1154`), while LLVM services are guarded
separately (`:1413`).

| Dependency | Candidate | Fit and unresolved work |
| --- | --- | --- |
| Triton symbolic/taint/path algorithms | Port original behavior using Rust std + shared AST core | No drop-in crate identified; these are the requested source algorithms, not missing external dependencies. No registry addition needed for the SymbolicVariable leaf. |
| Ordered metadata/maps and shared ownership | Rust std BTreeMap/HashMap, Rc/Weak or arena handles | Partial; choose representation after identity/lifetime characterization. Do not claim HashMap iteration matches C++ unordered containers. |
| Optional Z3 backend | `z3` and `z3-sys` | Partial. Primary docs show bitvectors and solver APIs, but Triton AST conversion, error behavior, model ordering, backend version, timeouts and solver-enabled oracle need validation. Not a replacement for Triton's AST. |
| Optional Bitwuzla backend | Not selected | Unknown. `https://docs.rs/bitwuzla/latest/bitwuzla/` returned 404 during research; this does not establish absence of all bindings. Research before accepting this capability. |
| LLVM lifting/simplification | Not selected | Outside prerequisite closure for ARM execution; separate optional capability decision required if requested. |

Primary crate docs consulted on 2026-11-21:

- <https://docs.rs/z3/latest/z3/> reported version 0.24.0 and describes an idiomatic
  Rust wrapper for Z3.
- <https://docs.rs/z3/latest/z3/ast/struct.BV.html> documents bitvector values,
  variable widths, and construction from strings/bits.
- <https://docs.rs/z3-sys/latest/z3_sys/> reported version 0.14.2; documents native
  build modes `vendored`, `gh-release`, `vcpkg`, with `bundled` deprecated.
  Native linking is a packaging dependency; no crate is installed or selected by
  this research.

## Oracle probes and characterization proposal

Read-only in-memory probes imported `rust/oracle-native/triton.pyd` explicitly,
asserting its resolved directory. For both AArch64 and ARM32:

- `newSymbolicVariable(8, "a")`, AST variable and `newSymbolicExpression(...,"x")`
  succeed; variable displays `a:8`; expression displays
  `(define-fun ref!0 () (_ BitVec 8) a) ; x`; path list initially empty.
- Tainting byte 0x1000 then `taintUnion(MemoryAccess(0x1000,1), Immediate(0,1))`
  returns false while that byte remains tainted, confirming the comma-expression
  source quirk in the pinned native build.
- In a fresh AArch64 context, size-0 then size-513 variable factories produce the
  two native size errors; the next width-1 variable has id 2 and width-512 has id
  3, confirming id consumption on failure.
- Solver kind is 0, a logical-true `isSat` query returns false, and `getModel`
  returns `{}`, consistent with the disabled solver profile.

These exploratory probes are not saved `rust-anything` recordings or gate proof.
Before each implementation, run each proposed scenario twice against the oracle,
retain exact JSON outputs/errors, and record through a thin adapter. Python
bindings expose the factory, expression, path and taint operations
(`src/libtriton/bindings/python/objects/pyTritonContext.cpp:3671`, `:3672`, `:3675`,
`:3697`, `:3700`). Native-only constructor/copy/null paths need a native helper.

Existing tests to mine for cases:

- `src/testers/unittests/test_symbolic_variable.py:10`: basic metadata and
  formatting; many later tests use x86 or solver APIs, so select cases and adapt
  ARM register names rather than port the whole suite as evidence.
- `src/testers/unittests/test_symbolic.py:20`: memory/register binding and
  symbolic/concrete synchronization; currently initializes x86-64 (`:17`).
- `src/testers/unittests/test_taint.py:28`, `:67`, `:88`, `:130`, `:245`, `:454`:
  memory/register taint, assignment/union and pointer modes. These tests use x86;
  preserve domain intent with ARM fixtures and record outputs from ARM oracle.
- `src/testers/unittests/test_path_constraint.py:111`: standalone path comments;
  earlier tests process x86 branch opcodes, requiring ARM-specific branch cases.
- `src/testers/unittests/test_only_symbolized_mode.py`,
  `test_only_tainted_mode.py`, `test_symbolic_array.py`,
  `test_symbolic_optimizations.py`, `test_symbolic_expression.py`: mode and
  representation scenarios after the AST core is available.

Do not infer that the adapter analyzer sees this C++ dependency closure. Its
three existing Python scenario units only measure completed verification seams.
