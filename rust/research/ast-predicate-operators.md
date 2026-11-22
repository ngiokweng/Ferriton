# AST comparisons, logic and conditional expressions: source research

Research checkpoint: 2026-11-21. Triton paths below are relative to the sibling
`../Triton` checkout pinned to `0ff0315021c416995e169334b25eb84f818caaeb`.
This document is primary-source research for a bounded native planning unit.
It supplies no Rust differential, benchmark or gate result. Graph identity,
ownership, mutation and reference rules continue from
[ast-graph-ownership.md](ast-graph-ownership.md) and
[ast-shared-contracts.md](ast-shared-contracts.md).

## Coupled unit and dependency order

Add sixteen kinds to the existing thirty-kind graph. Eight signed/unsigned
comparisons and EQUAL/DISTINCT produce predicates; IFF/LAND/LNOT/LOR/LXOR compose
them; ITE selects either scalar or logical branches. Their logical status feeds
reference caches and expression-root update suppression, so a separate concrete
boolean evaluator would lose the existing graph contract.

| Kind / enum ID | Init / hash in `src/libtriton/ast/ast.cpp` | Factory in `ast/astContext.cpp` |
| --- | --- | --- |
| BVSGE / 61 | 1245 / 1284 | 499 |
| BVSGT / 67 | 1306 / 1345 | 508 |
| BVSLE / 73 | 1421 / 1460 | 547 |
| BVSLT / 79 | 1482 / 1521 | 556 |
| BVUGE / 103 | 1785 / 1817 | 660 |
| BVUGT / 107 | 1839 / 1871 | 669 |
| BVULE / 109 | 1893 / 1925 | 678 |
| BVULT / 113 | 1947 / 1979 | 687 |
| DISTINCT / 163 | 2380 / 2412 | 802 |
| EQUAL / 167 | 2434 / 2466 | 811 |
| IFF / 181 | 2603 / 2638 | 851 |
| ITE / 193 | 2700 / 2745 | 869 |
| LAND / 197 | 2767 / 2797 | 887; container `includes/triton/astContext.hpp:276` |
| LNOT / 211 | 2870 / 2899 | 909 |
| LOR / 223 | 2921 / 2951 | 918; container `astContext.hpp:294` |
| LXOR / 227 | 2973 / 3003 | 931; container `astContext.hpp:306` |

Enum declarations are in `includes/triton/astEnums.hpp:47` through `:78`.
These factories introduce no other required node kind and no solver or LLVM
call. They can use the existing single shared graph, numeric values,
num-bigint/num-traits, modes and variable implementation. No verified drop-in
crate replaces Triton's observable graph, and no new registry dependency is
needed. ASSERT, COMPOUND, DECLARE, FORALL, LET, STRING and arrays are separate
remaining families, rather than implicit additions to this unit
(`astEnums.hpp:32`, `:64`, `:66`, `:70`, `:75`, `:80`, `:84` through `:86`).

## Logical status is independent of width and concrete truth

`AbstractNode::isLogical` returns true by node kind for all fifteen predicate
and logical kinds other than ITE. ITE and REFERENCE return their cached logical
flag; BV and INTEGER remain nonlogical even when their concrete value is 0 or 1
(`ast/ast.cpp:91`). `bvtrue` and `bvfalse` create ordinary one-bit BV nodes
(`ast/astContext.cpp:200`, `:629`). A one-bit BV cannot replace a logical node
in a checked IFF/LNOT/LAND/LOR/LXOR input merely because it represents truth.

References cache their root's logical flag during initialization
(`ast.cpp:3029`). Expression root replacement suppresses ancestor updates only
when evaluation, width, logical status and symbolization all agree
(`ast.cpp:145`, `:152`; `engines/symbolic/symbolicExpression.cpp:202`). Replacing
a true logical node with BV(1,1) must trigger an update even though its value and
width are unchanged. An update may then fail after the root/child assignment
has committed. Conversely a structurally different predicate with the same
concrete properties may leave reference hash/depth stale under the established
rule. Include both transitions and subsequent recovery.

Native planning found a concrete parent-order trap: after replacing a logical
root with BV(1,1), one reference had both a LNOT parent and a second reference
parent. LNOT throws, while whether the sibling reference has already updated
its logical/depth/hash caches depends on pointer-based parent iteration
(`ast.cpp:194`, `:181`, `:3648`; `symbolicExpression.cpp:202`). This occurs with
only one failing branch. Keep that sibling progress outside the existing
address-order contract; characterize successful reference chains separately
from single-path failure/recovery. Use an independent equivalent root, since
`setAst` copies old-root parents to the new root without rewriting child edges
(`symbolicExpression.cpp:209`), which can otherwise add a self-parent link.
The final corpus makes these input changes before Rust recording and retains
exact outputs without normalization.

`equalTo` remains a separate evaluation/width/hash/depth comparison and omits
logical status (`ast.cpp:158`). EQUAL is also distinct from `equalTo`: it
compares only child evaluations after width validation (`:2434`). Do not derive
one operation from either of the others.

## Comparison evaluation and raw cached values

Each of the eight comparisons and EQUAL/DISTINCT first checks at least two
children, then equal widths for the first two, then rejects arrays for that
pair. No logical-kind equality check is present. Thus a logical width-one node
and an ordinary width-one BV can be compared. Result width is one, evaluation
is 0/1, and all children participate in parents, symbolization, depth and hash
(`ast.cpp:1245`, `:1785`, `:2380`, `:2434`). Extra children do not participate in
the initial pair's width/array validation or comparison evaluation.

Unsigned comparisons and EQUAL/DISTINCT compare the full raw u512 child caches;
they do not mask to child width (`ast.cpp:1797`, `:1851`, `:1905`, `:1959`,
`:2392`, `:2446`). Signed comparisons call the same `modularSignExtend` helper
used by the already ported signed arithmetic (`:1259`, `:1320`, `:1435`, `:1496`).
That helper checks the declared sign bit, then forms the extended signed value
with the full cached evaluation; it does not first mask the cache
(`:3498`). Preserve the existing fixed-512 signed interpretation and its width
512 boundary rather than introducing a second normalized signed-number model.

The existing BVOR width-check typo allows different input widths and retains
unmasked evaluation (`:999`). For example BVOR(BV(0,8),BV(256,16)) declares width
8 but evaluates to 256. Compared with BV(0,8), native unsigned and signed GT
are true, EQUAL is false and DISTINCT true. Remasking the cache to eight bits
would reverse those outcomes. Add raw high bits with the declared sign bit both
clear and set, near bit 511 and width 512, and compose selected values through
ITE and references. Error-state caches can be observed without treating every
invalid transient state as a newly supported successful operand.

## Factory identity, modes and contexts

All sixteen kinds except ITE simply construct, initialize and collect their
new node. CONSTANT_FOLDING and AST_OPTIMIZATIONS do not fold even constant
comparisons or constant logical expressions (factory locations in the table).
Do not use the scalar operator family's generic folding path for predicates.

ITE has an earlier mode-dependent identity path. When either
AST_OPTIMIZATIONS or CONSTANT_FOLDING is enabled and the condition is not
symbolized, it returns the chosen existing branch according to whether the
condition's evaluated value is nonzero (`astContext.cpp:869`). This happens
before node allocation or any constructor validation. Consequently it can
accept a nonlogical BV condition, unequal branch widths, or a logical/BV branch
pair when it returns one branch directly. The unchanged
`TestAstSimplification5.test_ite` deliberately uses nonlogical BV(0,1)/BV(1,1)
conditions (`src/testers/unittests/test_ast_simplification.py:681`). Record the
same input with all four combinations of the two modes, both outcomes, raw
nonzero condition caches and symbolized conditions; do not move validation in
front of this identity path.

Without that path, ITE initializes all of the following in order: minimum three
children; logical condition; equal then/else widths; no then/else arrays; matching
then/else logical status. Only after these checks does it write result width,
selected raw evaluation, branch logical flag and other caches (`ast.cpp:2700`).
There is no same-branch identity optimization for a symbolized condition.

All ordinary binary factories inherit their first operand's context; LNOT
inherits its operand and ITE inherits the condition's context. This can differ
from the receiving AstContext, whose modes decide the ITE fast path
(`ast.cpp:1239`, `:1300`, `:1415`, `:1476`, `:1779`, `:1833`, `:1887`, `:1941`,
`:2374`, `:2428`, `:2597`, `:2693`, `:2761`, `:2865`, `:2915`, `:2967`).
Binary LAND/LOR/LXOR inherit their first operand context, while container forms
explicitly use the receiver's context (`includes/triton/ast.hpp:721`, `:760`,
`:777`; `astContext.hpp:276`, `:294`, `:306`). Their vector/list overloads are
explicitly exported (`astContext.cpp:896`, `:927`, `:940`). A singleton
container is not returned directly: empty and singleton collections both reach
the minimum-two-children error. Preserve binary/vector/list fixture coverage.

## Logic, ITE symbolization and complete child traversal

IFF checks minimum arity, then first logical child, then second logical child;
only after those checks does it write any ordinary cache. It evaluates logical
equivalence by truthiness, using the first pair; additional children contribute
to parents, symbolization, depth and ordered hash (`ast.cpp:2603`).

LAND/LOR/LXOR require two children and LNOT requires one. After that arity check
they write initial width/evaluation/level/symbolization before iterating child
slots. Every visited child must be logical before it is registered as a parent
and contributes symbolization/depth (`ast.cpp:2767`, `:2870`, `:2921`, `:2973`).
The loops validate every child even after AND/OR's accumulated concrete value
has become decisive. Logical short-circuit evaluation is not permission to
skip graph validation, parents or later symbolic inputs.

LAND accumulates boolean conjunction from 1, LOR disjunction from 0 and LXOR
boolean parity from 0. LNOT evaluates only `!children[0].evaluate()` but still
validates/registers every extra child. A late nonlogical child leaves the reset
and partly accumulated caches and earlier parent writes installed while hash
is old; LNOT has already written its first child's negation before even the
first logical-kind error. Characterize first/middle/last bad slots, repeated
init, extra children, parent counters and recovery instead of rolling failures
back (`:2772`, `:2875`, `:2926`, `:2978`).

ITE registers all children and computes maximum depth over every child, even
unselected branches and extra children. Its symbolized flag has a different
rule: if the condition is symbolized the result is symbolized; otherwise only
the selected branch controls symbolization (`ast.cpp:2724`, `:2731`). A concrete
selected branch can therefore make an ITE nonsymbolized while the unselected
branch still contains variables and remains linked for future condition/root
changes. Extra children's symbolization does not affect ITE's flag. Ancestor
factories may fold this nonsymbolized result under their own existing modes;
record those compositions as well as the standalone predicate state.

## Hashes, copies and mutation

EQUAL/DISTINCT and LAND/LNOT/LOR/LXOR multiply ordinary child hashes, producing
commutative hashes over all children even where evaluation is prefix-only
(`ast.cpp:2412`, `:2466`, `:2797`, `:2899`, `:2951`, `:3003`). The eight ordered
comparisons, IFF and ITE instead multiply positional `hash2n(hash,index+1)`
factors (table above). IFF's evaluation is commutative but its hash is ordered.
All begin with the kind multiplied by child count when nonzero and apply the
existing depth rotation. `hash2n` repeatedly squares; rotation masks depth by
511 and ORs 1 for nonzero rotation (`ast.cpp:3483`, `:3491`). Include swapped
children, repeated children, extra children and levels 511/512/513.

Every kind is present in native new-instance dispatch (`ast.cpp:3546` through
`:3558`, `:3566`, `:3567`, `:3570`, `:3572`, `:3573`, `:3575` through `:3577`).
Normal duplication and unroll must preserve the existing graph's sharing,
variable reuse and expression identity, including stale caches copied after a
failed update. `setChild` commits slot and parent changes before ancestor init
(`ast.cpp:257`). Comparison/IFF/ITE validation failures occur before ordinary
cache updates; LAND/LOR/LXOR/LNOT failures can instead expose partial caches as
described above. Dynamic logical status makes expression-root replacement and
reference chains especially important in this unit.

## Exact printers

All paths below are under `src/libtriton/ast/representations/`.

| Kind group | SMT source | Python source | Pcode source |
| --- | --- | --- | --- |
| BVSGE/BVSGT/BVSLE/BVSLT | `astSmtRepresentation.cpp:201`, `:208`, `:222`, `:229` | `astPythonRepresentation.cpp:201`, `:208`, `:222`, `:229` | `astPcodeRepresentation.cpp:201`, `:208`, `:222`, `:229` |
| BVUGE/BVUGT/BVULE/BVULT | `:264`, `:271`, `:278`, `:285` | `:264`, `:271`, `:278`, `:285` | `:264`, `:271`, `:278`, `:285` |
| DISTINCT / EQUAL | `:374` / `:381` | `:370` / `:377` | `:376` / `:383` |
| IFF / ITE | `:412` / `:426` | `:414` / `:428` | `:418` / `:432` |
| LAND / LNOT / LOR / LXOR | `:433` / `:453` / `:460` / `:473` | `:435` / `:455` / `:462` / `:474` | `:439` / `:459` / `:466` / `:478` |

SMT uses the kind-specific operator, `(= ...)`, `(distinct ...)`, `(iff ...)`,
`(ite ...)`, and n-ary `(and ...)`, `(or ...)`, `(xor ...)`. Python and Pcode use
the same bare infix signed/unsigned comparison symbols; there is no signed
conversion helper in their comparison text. Their IFF string is
`(P and Q) or (not P and not Q)` without another enclosing pair of parentheses;
ITE prints `(then if condition else elsebranch)`; LNOT prints `not P` without
an outer wrapper. N-ary XOR prints a chained `(bool(P) != bool(Q) != bool(R))`,
not nested binary parity. Preserve that exact text even though executing chained
Python comparisons is a different semantic question from native evaluation.

All fixed-arity printers use only the required prefix; LAND/LOR/LXOR printers
visit all children. Extra children may change hashes, depth and symbolization
without appearing in text for the fixed-arity kinds. These printer branches
have no selected explicit throw paths, but insufficient children can index out
of bounds, especially the Python/Pcode n-ary first slot. Keep malformed-arity
printing excluded and query its init error/state without rendering.

## Selected native errors and proposed characterization

There are 46 explicit selected init throw sites in `ast.cpp`; eleven reject
arrays, leaving 35 reachable errors in the bounded scalar domain. Observe each
reachable error without normalization and retain caches after mutation errors.

| Node | Arity error | Equal-width / argument-kind errors | Deferred array error |
| --- | --- | --- | --- |
| BVSGE | 1250 | 1253 | 1256 |
| BVSGT | 1311 | 1314 | 1317 |
| BVSLE | 1426 | 1429 | 1432 |
| BVSLT | 1487 | 1490 | 1493 |
| BVUGE | 1787 | 1790 | 1793 |
| BVUGT | 1841 | 1844 | 1847 |
| BVULE | 1895 | 1898 | 1901 |
| BVULT | 1949 | 1952 | 1955 |
| DISTINCT | 2382 | 2385 | 2388 |
| EQUAL | 2436 | 2439 | 2442 |
| IFF | 2605 | 2608 first logical; 2611 second logical | None |
| ITE | 2702 | 2705 condition; 2708 branch widths; 2714 branch logical kinds | 2711 |
| LAND | 2769 | 2780 all logical | None |
| LNOT | 2872 | 2883 all logical | None |
| LOR | 2923 | 2934 all logical | None |
| LXOR | 2975 | 2986 all logical | None |

Factory allocation failures occur at the factory table locations; collection
factories also share `Node builders - Not enough memory` at
`includes/triton/astContext.hpp:279`, `:297`, `:309`. Normal allocation is the
proposed domain, so these remain excluded rather than fabricated error cases.
Retain shared child-index/null errors, nested already ported errors and failure
precedence as additional observations, separately from the 35 selected errors.

Useful unchanged original methods are `TestAstEval.test_iff` and `test_logical`
(`src/testers/unittests/test_ast_eval.py:846`, `:856`) and
`TestAstSimplification5.test_ite` (`test_ast_simplification.py:681`). The evaluator
helper calls native evaluation before optional solver checks (`test_ast_eval.py:19`);
the retained oracle has no Z3/Bitwuzla, so do not claim solver validation.
Representation fixture rows in `test_ast_representation.py:162` through `:201`
cover this family; its whole fixture also constructs deferred kinds, so any
selected row capture must be described as fixture capture, not an unchanged
complete test method. `test_lifting` is downstream IR/lifting work (`:222`).

Recommended native workloads cover all input widths 1..512 and signed extrema,
every comparison truth outcome, logical/BV one-bit mixtures, raw cached high
bits, every logical truth table and n-ary parity, all collection overloads,
ITE logical/scalar branch types and four mode combinations, mode validation
bypass/selected identity, symbolization changes through variables/references,
receiver/operand context differences, all printers, each reachable error,
post-error caches/recovery, repeated init/extra-child parents, copies/unroll and
hash-depth boundaries. Run every case twice and assert exact agreement; add
independent native Python query checks against the C++ observation seam.

## Bounded implementation proposal

Retain finite acyclic scalar graphs with sharing, mixed contexts, ordinary
allocation, current Windows native behavior and positive scalar widths 1..512.
Logical nodes are a distinct category from BV(0/1,1), while native equal/compare
operations and ITE mode bypasses retain their permissive source behavior.
INTEGER remains the already supported metadata kind. Extend the existing shared
source and binding-free core; add only a generated verification facade for the
new adapter. Do not replace graph handles with booleans or merge context/identity
contracts into conventional functional expressions.

Width-zero scalar execution, arrays, allocation failure, raw pointer/null UB,
caller-created cycles, address-dependent parent iteration, simultaneous failing
ancestor order and insufficient-arity printing retain their established
exclusions. ASSERT/COMPOUND/DECLARE/FORALL/LET/STRING, engines, callbacks/Context,
instruction effects, IR and ARM execution, solver/LLVM and additional targets
remain downstream. No normalization, intentional behavior difference or float
tolerance is proposed. Planning approval is required before Rust implementation.
