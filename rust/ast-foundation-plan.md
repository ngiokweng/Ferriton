# Bounded AST/reference foundation implementation plan

Implementation status (2026-11-21): completed under ADR-016. The exact diff is 879/879, the
foundation gate is 12/12, and the binding-free consumer, deep small-stack checks, native
revalidation, shadow modes, and locked workspace checks pass. See
[the implementation checkpoint](ast-foundation-unit/README.md) for results and benchmark limits.

Implementation checkpoint, 2026-11-21, ADR-016. The user continued from the
approved bounded plan, and the six-kind AST/reference foundation is complete.
The native adapter/coverage work remains preserved as the ADR-015 planning
checkpoint. Original Triton is pinned to `0ff0315021c416995e169334b25eb84f818caaeb`.

## Completed unit and dependency order

The completed unit is **one coupled AST/reference foundation**, using the new
[`ast_foundation.py`](reference/ast_foundation.py) observation seam.
The implementation goes in `rust/ast-foundation-unit/src/port.rs`; generated PyO3
bindings remain tool-owned. Add a plain `ferriton-ast-foundation-core` library
target sharing the same file with verification disabled. It depends on the
already completed numeric, modes, symbolic-variable and architecture-value cores.
It imports no CPU, Context, engine, Python runtime or native Triton in production.

The analyzer's [result](ast-foundation-planning/analysis.json) sees nine Python
adapters: eight already ported, one new unit, one bridgeable `scenario(str)->str`
export. Its suggested `start_here` includes numeric and concrete_cpu, already
completed, followed by ast_foundation. **ast_foundation.py is the next new unit**.
All nine adapters appear wave 0 because their native dependencies are opaque to
the Python analyzer; this is not the C++ dependency order.

| Wave | Concrete state / deliverable |
| --- | --- |
| Prerequisites | Numeric/Modes/SymbolicVariable/shared architecture values and concrete CPU are completed, with separate binding-free targets. |
| Completed, one unit | Six node kinds + graph/context/reference machinery + real SymbolicExpression + full MemoryAccess. Exact behavior is verified within the domain below. |
| Later graph units | Every other node kind and its printer/mode behavior; arrays and AST-bearing operand/instruction effect data. Foundation completion does not complete the coupled graph model. |
| Later engine units | Symbolic state/path constraints, taint, callbacks and Context orchestration; then IR and ARM32/AArch64 instruction families. |
| Separate capability decisions | Solver/LLVM backends, additional platform builds and full cutover. |

## Proposed API and defined input domain

Supported node kinds are exactly **INTEGER, BV, VARIABLE, BVADD, BVXOR,
REFERENCE**. INTEGER is also the real internal payload/size child of BV.
Construction, cached width/evaluation/hash/depth/flags, signedness/masks where
width is nonzero, integer payloads, explicit identity/structural comparison,
ordered child slots, labelled parent relations, variable pool operations,
duplicate, unroll, dereference, search and ordinary children extraction belong
to this unit. All three native representations and the two relevant modes
(AST_OPTIMIZATIONS/CONSTANT_FOLDING) are part of each supported kind's contract.

Keep strong child/context handles and real reference -> expression -> root
ownership; counted weak parents; dead-name tombstones; native depth anchors and
explicit garbage timing. Hashes are unsigned 512-bit source hashes, never
pointer-derived Python `hash(node)`. Use the existing numeric primitives and
safe Rc/Weak/interior mutability; do not introduce a permanent node arena or
hold borrows across propagation/printing. A correct iterative release mechanism
must be demonstrated, including ordinary child and expression/root ownership.

Include native-only operations actually characterized by the seam: repeated
`init(false/true)`, addChild, shrinking a child vector without null slots,
explicit parent add/remove, null `setChild` error, arbitrary-name initVariable,
and AstContext assignment. Malformed child counts and a BV child's wrong node
kind are observable error states; they must survive to subsequent snapshots.
Direct setBitvectorSize, unrestricted mutable-vector editing, null addChild,
null setAst, null reference/variable metadata and invalid enum casts remain
outside this bounded unit. No fake ARRAY flag is used to reach an array error.
Printing child vectors shorter than their node's required arity is outside the
native-defined domain; the seam rejects that query. Structural snapshots and
native init errors remain supported in those malformed states.

Expression scope includes absent-root construction and guarded getter errors;
root replacement and source update predicate; object copy/assignment distinct
from shared-handle clone and graph duplicate; duplicate numeric IDs; taint,
type, address, comment/disassembly; independent register/memory origins; and
formatted IDs/comments/expressions. Preserve metadata strings with Unicode,
embedded NUL and newlines. Private bitvector/array definition helpers are not
additional public APIs.

MemoryAccess is the complete native value: range, u64 address and PC-relative
value, full segment/base/index Register metadata and operand properties,
scale/displacement Immediate values/properties, optional shared LEA AST,
mutable nested-field getters, copy/assignment, comparison/ordering/overlap and
formatting. Reuse the existing shared Register/Immediate/BitsVector behavior.
Origin copies value-copy metadata and share the LEA handle. LEA *generation*
through the symbolic engine is downstream; storing a real six-kind graph is
included. The old decoded memory snapshot is not substituted for this type.

The defined graph domain is finite **acyclic graphs with sharing**,
including mixed contexts, and normally successful allocation on the current
Windows host. Nodes can outlive external context handles; native context-anchor
cycles remain observable until garbage. Arbitrary caller-created cycles have
no established safe native contract and remain deferred. They are rejected by
the observation transport where detected, never recorded as native errors.

Raw `getParents()` vector order remains unresolved: the native unordered map
uses allocation addresses. This adapter observes labelled membership and total
count directly, without sorting or recording the raw vector. The typed API
exposes that parent relation without promising a vector order.
Pointer-order parity, and order-dependent partial propagation among several
failing ancestor branches, cannot be claimed from these observations and remain
outside this checkpoint. Do not silently sort a future public parent vector.

## Reproducible evidence already available

Run `python rust/ast-foundation-planning/verify.py` after building its native
targets; see [build instructions](ast-foundation-planning/README.md).

| Evidence | Result and exact limit |
| --- | --- |
| [Native observations](ast-foundation-planning/observations.jsonl) / [coverage](ast-foundation-planning/coverage.json) | 662 scenarios, 12,916 operations per corpus, each run twice with exact agreement. Full text in ordinary printer scenarios; no tolerance, known difference or noise normalization. |
| Width/hash/modes | All 1..512 widths; INTEGER payload/evaluation distinction; overflow masking and signedness; levels around 511/512/513; folding/optimization before width validation and returned handle identity. |
| Source errors | 32 distinct native messages, 54 observations. Selected-function error inventory identifies reached branches and explicitly excludes array arguments, allocation-failure branches and invalid printer state unreachable through its setter. This is not all-source branch coverage. |
| [Original test capture](ast-foundation-planning/original-tests.json) | Six unchanged original method bodies, 316 operations, 336 independent Python-native vs C++-native query checks across two runs. Eight additional architecture-independent MemoryAccess methods pass twice without capture. |
| [Native lifetime suite](ast-foundation-planning/native-lifetime-tests.json) | All six native tests pass twice. The generated source changes exactly six x86 architecture fixture tokens to AArch64 for the ARM-only Capstone oracle. |
| [Depth/garbage](ast-foundation-planning/depth-observations.json) | 60 isolated probes twice. 48 succeed with 64 MiB stack; add/reference depths 9,999/10,000/10,001 and 19,999/20,000/20,001, intermediate handles, no-garbage retention, and duplicate/unroll/printing at 10,001/20,001. |
| Small stack | Six tests at depth 512 succeed with 256 KiB stack; six at 10,001 exit with Windows stack overflow. The failure can occur during release, reference unroll or rendering; this is a probe outcome, not an approved Rust crash/error expectation. |
| Preservation | Clean original commit, 39 prior source fingerprints, 15 adapter source/header fingerprints and 169 prior artifacts match. Eight existing ports are unchanged upstream. Production Rust, manifests, bindings and prior cases are unchanged. |

The original eval helper's solver branches do not execute because the oracle
disables Z3/Bitwuzla; its native evaluation calls are characterization only.
Proxy capture retains handles for deterministic labelled observations. Native
allocation-reclamation assertions are provided separately by the lifetime suite.
Deep printer output is observed by byte count and FNV1a digest, while ordinary
scenario text is recorded completely. None of this is a Rust diff or passing gate.

Newly confirmed traps include direct duplicate-reference caches that remain
stale after original-reference updates; copied inflated parent counters; context
assignment copying pool *values* while nodes still consult their old context;
equal byte-size memory ranges comparing equal despite different bit bounds/LEA;
and anchor cycles retaining the context without garbage. Read
[the source-cited risk research](research/ast-foundation-coverage.md),
[ownership](research/ast-graph-ownership.md) and
[shared type contracts](research/ast-shared-contracts.md) before implementation.

## Dependency fit, kept code and blockers

| Dependency | Fit / disposition |
| --- | --- |
| Existing four core libraries | Reuse their verified public APIs and shared port files; do not copy numeric/value/metadata methods. |
| std Rc/Weak/RefCell + collections | Partial ownership fit; source-specific counted parents, tombstones, context anchors, iterative release and mutation order require a faithful source port. |
| Existing num-bigint/num-traits/num-integer | Partial arithmetic fit; preserve fixed-u512 hashes/rotations and original casts. No new registry dependency proposed. |
| Triton AST/expression/MemoryAccess | No verified replacement crate. This is accepted application-code migration scope, not a generic SMT AST substitution. |
| `_ast_foundation_oracle`, PyO3/JSON | Analyzer reports unknown crate fit for the local native seam. It is verification infrastructure linking pinned Triton, with a temporary generated PyO3 bridge; it is excluded from the production core. |
| Python tests / native source / unrelated architectures | Kept as reference and verification tooling. No UI/editor unit applies to this library slice. |
| Other AST kinds, cycles, raw parent order, null-pointer undefined behavior | Deferred contracts; not silently implemented as stubs or normalized. |
| Solvers and LLVM | Unresolved capability/backend/packaging choices with an incapable current oracle; remain blocked pending a separate decision. |

## Implementation and completion record

1. Bridge and record `ast_foundation.py` as `ferriton-ast-foundation`, retaining
   the native C++ size sources and all earlier recordings. The 879-case corpus
   includes the captured original calls and the independent native checks.
2. Implement the six-kind model and complete values in `src/port.rs`, sharing
   the lower-level cores. The verification bindings use the same implementation;
   the plain core omits PyO3 and JSON verification dependencies.
3. Exact diff: 879/879. The AST gate passes 12/12; native/error revalidation,
   affected architecture gates, small-stack consumer tests and the native
   evidence checks are recorded in the [unit checkpoint](ast-foundation-unit/README.md).
4. The bridge benchmark and all four shadow modes were run. The measured bridge
   cost is documented as JSON/PyO3 transport and is not presented as a typed-core
   speedup. Shadow replay matches all 879 cases with zero mismatches.
5. The plain core links in an external Rust consumer. Iterative traversal,
   rendering and release, including a 20,000-level reference chain on a small
   stack, are covered by Rust tests.
6. Locked workspace tests, clippy and release build passed. The generated map
   lists all nine recorded adapters and the AST unit's 879/879 diff. This plan's
   bounded checkpoint is complete; stop before another AST node family or
   engine unit.

The completion does not accept intentional mismatches, broaden numeric
tolerance, approve cycles or resolve raw parent-vector ordering.
