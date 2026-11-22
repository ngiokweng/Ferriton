# Scalar bitvector AST operator extension: source research

Research checkpoint: 2026-11-21. Primary Triton sources below are relative to
the sibling `../Triton` checkout pinned to
`0ff0315021c416995e169334b25eb84f818caaeb`. Ferriton paths are relative to this
repository. This report is source research for a proposed bounded unit, not a
Rust implementation, differential result, or passing gate.

## Recommended coupled unit

Extend the existing AST model with **17 additional width-preserving scalar
operator kinds**. Keep one graph/context/reference implementation; do not
create an independent arithmetic AST whose handles cannot participate in
existing SymbolicExpression and MemoryAccess graphs. The existing BVADD/BVXOR
remain part of regression coverage, rather than being reimplemented.

| New kind / enum ID | Init / hash in `src/libtriton/ast/ast.cpp` | Factory in `ast/astContext.cpp` | Hash factors |
| --- | --- | --- | --- |
| BVAND / 13 | 544 / 576 | 136 | Child hashes |
| BVASHR / 17 | 598 / 662 | 174 | Position-sensitive `hash2n` |
| BVLSHR / 19 | 684 / 716 | 209 | Position-sensitive `hash2n` |
| BVMUL / 23 | 738 / 770 | 239 | Child hashes |
| BVNAND / 29 | 792 / 824 | 273 | Child hashes |
| BVNEG / 31 | 845 / 874 | 289 | Child hashes |
| BVNOR / 37 | 896 / 928 | 305 | Child hashes |
| BVNOT / 41 | 949 / 978 | 321 | Child hashes |
| BVOR / 43 | 1000 / 1032 | 337 | Child hashes |
| BVSDIV / 59 | 1178 / 1223 | 477 | Position-sensitive `hash2n` |
| BVSHL / 71 | 1367 / 1399 | 517 | Position-sensitive `hash2n` |
| BVSMOD / 83 | 1543 / 1586 | 565 | Position-sensitive `hash2n` |
| BVSREM / 89 | 1608 / 1651 | 581 | Position-sensitive `hash2n` |
| BVSUB / 97 | 1673 / 1705 | 597 | Position-sensitive `hash2n` |
| BVUDIV / 101 | 1727 / 1763 | 638 | Position-sensitive `hash2n` |
| BVUREM / 127 | 2001 / 2037 | 696 | Position-sensitive `hash2n` |
| BVXNOR / 131 | 2059 / 2091 | 712 | Child hashes |

Enum values come from `includes/triton/astEnums.hpp:35`, `:46`, `:49`, `:52`,
`:55`, `:60`. Rotations, extensions, extracts, concat, comparisons, logical
nodes, arrays, engine orchestration and solver/LLVM capabilities are separate
families. No new third-party dependency is required for this proposed family.

## Initialization, errors and ownership

All constructors take their context from the first ordinary child (for
example `ast.cpp:538`, `:839`, `:1172`). The factory's context can differ: its
modes control optimization/folding and newly constructed folded constants,
while the ordinary operator inherits its operand's context. Reuse the mixed
context tests established by the foundation.

BVNEG/BVNOT require **at least** one child; the other fifteen kinds require at
least two. Their evaluations and printers consume only their first one/two
children, but parent registration, symbolization, maximum depth and hash consume
**every** child (`ast.cpp:845`, `:859`, `:874`; `:544`, `:561`, `:576`). An
extra symbolic child therefore marks a constant-evaluated operator symbolic and
prevents constant folding. A third child of different width is not rejected by
the first-two-operand width check. Repeated `init()` increments parent counters
again, as in the original foundation.

For fourteen binary operators the error order is insufficient arity, then
first-two width mismatch, then array argument (`ast.cpp:544`, `:598`, `:1178`,
`:1543`, `:1727`, and the table's other init entries). Unary operators check
arity then array. **BVOR's width test compares child zero to itself**
(`ast.cpp:1004`); its width-mismatch error is unreachable, and mixed widths
succeed. Its cached width comes from child zero and evaluation is unmasked OR
(`ast.cpp:1011`). Preserve this source quirk; rejecting it would be a behavioral
change, not validation cleanup.

The 17 arity and 14 reachable width messages are the selected init error
inventory for the positive-width, nonarray operand domain. The 17 array errors
are excluded when arrays remain out of scope. BVOR's literal width-error branch
is dead in the pinned source. Factory null-allocation errors are excluded under
the existing normal-allocation domain; they do not justify an artificial node
or test-only array flag. Existing generic setChild/pool/expression errors remain
in the foundation corpus.

Mutation must preserve committed children even if subsequent ancestor init
throws (`ast.cpp:257`). Native `initParents()` visits source ancestors before
each calls `init(false)` (`:181`); init sets cached attributes and parent
relations, then may propagate, and only afterward refreshes its hash (for example
`:556`, `:561`, `:568`, `:572`). Do not promise atomic updates or repair stale
caches. Reuse existing counted weak parents, deep release, reference ownership,
duplicate/unroll and context garbage behavior, with mixed old/new operator
graphs exercising them (`ast.cpp:44`, `:212`, `:233`, `:3578`, `:3589`, `:3611`;
`astContext.cpp:46`, `:65`). Raw parent-vector address order and arbitrary
cycles retain the foundation's deferred contract.

## Evaluation traps and reuse limits

- Multiplication/subtraction/negation and complemented bitwise operations mask
  the result to the declared left width (`ast.cpp:750`, `:854`, `:908`, `:958`,
  `:1685`, `:2071`). AND, OR and logical right shift do not add a final width
  mask (`:556`, `:1012`, `:696`). A mixed-width OR can thus feed an evaluation
  with bits above its declared width into another equal-width operator; include
  these compositions instead of testing constants only.
- Each shift narrows the right evaluated value to **u32**, independent of its
  declared width (`ast.cpp:613`, `:696`, `:1379`). Arithmetic right shift handles
  negative/positive overshifts separately, returns the raw value for shift zero,
  and otherwise masks before shifting (`:622`, `:627`, `:632`, `:636`, `:640`).
  Test counts 0, width-1, width, width+1, 511, 512, 513, 2^32 and 2^32+1.
- Unsigned division by zero returns the width mask (`ast.cpp:1743`); signed
  division by zero returns one for a negative dividend and the width mask
  otherwise (`:1200`). Remainder and modulo by zero return the raw dividend
  (`:1566`, `:1631`, `:2017`), not an exception or a freshly masked constant.
- Signed arithmetic uses `modularSignExtend()` and fixed **signed 512-bit**
  intermediates (`ast.cpp:1192`, `:1557`, `:1622`, `:3506`). Signed modulo is
  `((a % b) + b) % b`, including intermediate fixed-width overflow (`:1569`).
  Signed remainder follows the dividend; test positive/negative combinations,
  minimum signed / -1 and width 512 extremes (`:1634`).
- The existing `ferriton-numeric-core` already implements the operations and
  pinned OR quirk (`rust/numeric-unit/src/port.rs:13`, `:20`, `:122`, `:141`).
  Its public `BitVector::new()` masks inputs (`:104`). Reconstructing an AST
  child with that constructor can erase the out-of-width values above. Reuse
  the value implementation through an explicitly designed evaluated-value
  boundary if needed; do not silently normalize AST caches or duplicate the
  whole numeric evaluator. This API question must be settled in the concrete
  implementation plan and characterized with OR-fed nested operations.

## Exact hashes

Each ordinary hash starts with its enum ID times **actual child count**,
multiplies every child's factor in fixed unsigned 512-bit arithmetic, then
rotates by the node's depth. Commutative kinds and unary kinds use raw child
hashes. The table's position-sensitive kinds use `hash2n(child_hash, index+1)`
(`ast.cpp:576`, `:662`, `:1223`, `:1705`). `hash2n(x,n)` means **n repeated
squarings**, not x to power n (`:3483`). Rotation masks the count with 511,
and sets bit zero when that count is nonzero (`:3491`).

Reverse the same child handles to observe commutative/noncommutative hash
rules separately from evaluation, and add/repeat/remove extra children to
observe arity factors. Include depths around 511/512/513 and existing anchor
boundaries; source cached hash can remain stale after an ancestor error.

## Factory modes precede validation

Every listed factory initializes a new operator before constant-folding it to
a BV when nonsymbolized. `AST_OPTIMIZATIONS` has early returns **before init**
for the following factories; the others have no such optimization branch.
Thus a width mismatch may disappear through an early return, and returned
identity, context and shape are observable.

| Factory source | Early returns in source order |
| --- | --- |
| `astContext.cpp:136` BVAND | Left concrete zero -> fresh zero of left width; right concrete zero -> same; right concrete all-ones -> left handle; left concrete all-ones -> right handle; both concrete `equalTo` -> left handle. |
| `:174` BVASHR | Left concrete zero -> fresh left-width zero; right concrete zero -> left handle. |
| `:209` BVLSHR | Same two rules, then concrete right **full u512 value** >= left width -> fresh left-width zero. |
| `:239` BVMUL | Left/right concrete zero -> fresh left-width zero; left concrete one -> right handle; right concrete one -> left handle. |
| `:337` BVOR | Left/right concrete zero -> other handle; left concrete all-ones -> fresh left-width mask; right concrete all-ones -> fresh **right-width** mask; both concrete `equalTo` -> left handle. |
| `:477` BVSDIV; `:638` BVUDIV | Concrete divisor one -> left handle. |
| `:517` BVSHL | Same optimization conditions as BVLSHR, including full-u512 comparison. |
| `:597` BVSUB | Right concrete zero -> left handle; left concrete zero -> `bvneg(right)` in caller context; both concrete `equalTo` -> fresh left-width zero. |

The full-value logical-shift optimization can disagree numerically with the
node's low-u32 shift: 2^32+1 is a one-bit native shift with optimizations off,
but folds to zero when the factory's optimization is enabled. Preserve this
mode-sensitive native behavior. Test all four combinations of optimizations
and constant folding, concrete/symbolic operands, distinct equal concrete
handles, equal-valued distinct symbolic nodes, zero/all-ones/one and mixed
contexts. Do not simplify symbolic equal-valued nodes merely by their current
evaluation (`astContext.cpp:355`, `:607`).

## Printers are observable text, not evaluation engines

All three printer implementations have corresponding overloads at the same
line numbers: `astSmtRepresentation.cpp`, `astPythonRepresentation.cpp` and
`astPcodeRepresentation.cpp`, under `ast/representations/`.

| Kind | Printer overload line |
| --- | --- |
| AND / ASHR / LSHR / MUL | 117 / 124 / 131 / 138 |
| NAND / NEG / NOR / NOT / OR | 145 / 152 / 159 / 166 / 173 |
| SDIV / SHL / SMOD / SREM / SUB / UDIV / UREM / XNOR | 194 / 215 / 236 / 243 / 250 / 257 / 292 / 299 |

SMT prints the named unary/binary s-expression. Pcode prints infix arithmetic,
parenthesized negation/complement and complemented NAND/NOR/XNOR. Python adds
lowercase hexadecimal masks to MUL, NAND, NEG, NOR, NOT, SHL, SUB and XNOR;
Pcode omits those masks. Both ASHR/LSHR print `>>`, both SDIV/UDIV print `/`,
and SMOD/SREM/UREM print `%` in Python and Pcode. Those strings do not establish
that evaluating them in the target language reproduces signed native
arithmetic. Compare exact strings, including spaces and masks. A short child
vector below required printer arity remains outside the native-defined
printing domain; snapshot malformed structure/caches without rendering.

## Existing tests and implementation extension points

`src/testers/unittests/test_ast_eval.py` has architecture-independent method
bodies for sub (:37), OR (:100), AND (:121), NAND (:142), NOR (:163), XNOR
(:184), MUL (:205), NEG (:250), NOT (:285), SDIV (:320), UDIV (:393), ASHR
(:466), LSHR (:532), SHL (:578), SMOD (:700), SREM (:773), and reference
propagation with subtraction (:876). Its fixture selects x86 (:17); the same
documented AArch64 fixture substitution used by earlier evidence is needed on
the ARM-only oracle. Its `check_ast` (:20) invokes native evaluation but only
asserts against a solver when that solver is present (:26, :32); on this
solver-disabled oracle, capture the evaluated calls and independently compare
the native seam. Successful execution alone is not arithmetic proof. UREM
needs additional explicit cases; it has no standalone method in this file.

`test_ast_simplification.py:146` begins symbolic identity tests with factory
optimizations disabled; `:337` repeats identities with optimizations enabled
(`:345`). Both classes use solver-backed `proof()` (`:155`, `:347`), logical
nodes and equality, so they cannot run unchanged as a scalar-only suite on this
solver-disabled oracle. Their scalar constructions supply useful explicit
inputs, with their observations captured independently instead of claiming
the original proof assertions passed. Keep callback/Context simplification
classes (:10, :99) and later extract/concat/ITE tests (:536 onward) outside
this unit. Conversion
tests in `test_ast_conversion.py:147`, `:393` require optional backends and are
not native-core equivalence evidence on this oracle. Representation tests
include whole lifting output; preserve their scope rather than presenting
them as isolated printer captures.

The existing single shared `rust/ast-foundation-unit/src/port.rs` owns node
enum/kind (:63, :73), iterative formatting (:900 onward), factory binary
dispatch (:1461), initialization (:1571), hash dispatch (:1756), and adapter
snapshot/printing guards (:2100, :2177). Extend these in place after approval,
add unary construction, and retain the plain core sharing the file. The current
binary API explicitly accepts only Add/Xor (:1467). Generic duplicate/unroll
and lifetime machinery should handle additional kind tags but must be tested
with the new kinds and references.

## Required observations before calling the extension done

Record each width 1..512; canonical and extreme values; every new kind; the
four mode combinations; exact three-mode printer strings; parent membership,
count and ordered child slots; all 31 selected reachable init errors;
construction errors versus committed mutation errors and recovery; extra
children; duplicate/unroll/reference replacement; variable propagation;
mixed contexts; new-kind deep traversal, rendering and release. Include the
OR-fed unmasked and huge-shift examples above, fixed-512 signed overflow and
all defined zero-divisor outcomes. Run original methods through the native
capture where feasible, twice with exact agreement. Fingerprint source and
retain all prior Rust sources/corpora as the planning baseline.

Recommended domain remains finite acyclic graphs with sharing, normal
allocation, positive-width scalar operands and explicit supported malformed
arity/width states. INTEGER stays a supported payload/size node, but arbitrary
width-zero INTEGER operands for these operators must be separately probed
before widening the domain (signed helpers shift by width-1). Arrays,
arbitrary caller cycles, null-pointer undefined behavior, raw parent-vector
order, partial propagation among multiple simultaneously failing ancestor
branches and unsupported node families retain explicit exclusions.

After implementation: retain the original 879 foundation cases, add the new
recording, require exact diff and gate, verify numeric/core consumers and
dependency closure, exercise shadows, and report bridge benchmark overhead
without presenting it as a direct typed-library speedup.
