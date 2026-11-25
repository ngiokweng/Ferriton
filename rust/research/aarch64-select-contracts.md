# AArch64 conditional selection: pinned native contracts

F4c high-risk semantic research, 2026-11-25. Primary source is retained Triton
revision `0ff0315021c416995e169334b25eb84f818caaeb`; all paths below are relative
to `rust/oracle-native/triton-pinned/`. This document describes source behavior,
including surprising taint rules, rather than architectural improvements.

## Source operands, ASTs and publication

`src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`:

| Handler and source lines | Then / else AST | Source reads before flags | Expression comment |
| --- | --- | --- | --- |
| `csel_s`, 2131-2151 | `src1` / `src2` | src1, src2 | `CSEL operation` |
| `csinc_s`, 2197-2220 | `src1` / `bvadd(src2, bv(1,width))` | src1, src2 | `CSINC operation` |
| `csinv_s`, 2245-2268 | `src1` / `bvnot(src2)` | src1, src2 | `CSINV operation` |
| `csneg_s`, 2223-2242 | `src1` / `bvneg(src2)` | src1, src2 | `CSNEG operation` |
| `cinc_s`, 1847-1866 | `bvadd(src,bv(1,width))` / src | src once, reused | `CINC operation` |
| `cinv_s`, 1869-1888 | `bvnot(src)` / src | src once, reused | `CINV operation` |
| `cneg_s`, 2109-2128 | `bvneg(first src read)` / second src read | src **twice** | `CNEG operation` |
| `cset_s`, 2154-2172 | `bv(1,width)` / `bv(0,width)` | none | `CSET operation` |
| `csetm_s`, 2175-2194 | `bv(2^width-1,width)` / `bv(0,width)` | none | `CSETM operation` |

Each handler fully constructs source nodes, then calls `getCodeConditionAst`,
then publishes `createSymbolicExpression`, then computes/publishes taint,
then invokes `controlFlow_s`. Do not read taint before publication callbacks.
No handler writes NZCV, sets conditionTaken, or pushes a path constraint.
The conditions select expression values; they are not branch instructions.

`controlFlow_s`, lines 455-466, creates `bv(nextAddress,pcWidth)` with comment
`Program Counter`, publishes the PC expression, and clears PC taint. Use the
existing common dispatcher PC stage once, after destination publication.

The common symbolic register publisher first creates the new expression,
assigns it to the parent register and synchronizes its concrete value, records
the written operand, then adds expressions to the instruction
(`src/libtriton/engines/symbolic/symbolicEngine.cpp:1116-1125`, 1141-1169).
`newSymbolicExpression` allocates its ID before `simplify` and retains the
returned replacement root (same file, 393-425). Callback failures therefore
leave the stages already completed; no transaction or rollback is implied.

## Condition ASTs and flag read order

`getCodeConditionAst`, `aarch64Semantics.cpp:469-643`, returns `thenNode`
directly for AL and the default condition; it neither reads flags nor creates
an ITE in those cases. For other conditions it reads flags in the following
order and constructs the exact predicate below before `ite(p,then,else)`.

| Condition | Read order | Predicate |
| --- | --- | --- |
| EQ / NE | Z | `equal(Z,bvtrue)` / `equal(Z,bvfalse)` |
| GE / LT | N,V | `equal(N,V)` / `lnot(equal(N,V))` |
| GT | Z,N,V | `land(equal(Z,bvfalse),equal(N,V))` |
| LE | Z,N,V | `lor(equal(Z,bvtrue),lnot(equal(N,V)))` |
| HI | C,Z | `land(equal(C,bvtrue),equal(Z,bvfalse))` |
| LS | C,Z | `lor(equal(C,bvfalse),equal(Z,bvtrue))` |
| HS / LO | C | `equal(C,bvtrue)` / `equal(C,bvfalse)` |
| MI / PL | N | `equal(N,bvtrue)` / `equal(N,bvfalse)` |
| VC / VS | V | `equal(V,bvfalse)` / `equal(V,bvtrue)` |

The existing binding-free Rust `condition_predicate_live` and
`condition_registers` in `arm-context-core/src/execution_controlflow.rs`
already preserve these exact shapes and read orders. Reuse them instead of
re-evaluating a condition through concrete flags or creating a second read.
Decoder alias condition inversion is already reflected in decoded metadata;
the semantic handler must use that metadata without an additional inversion.

## Taint traps that must be preserved

The handler line ranges above and `getCodeConditionTainteSate`,
`aarch64Semantics.cpp:646-719`, establish three different policies:

- CSEL, CSINC, CSINV, CSNEG: `setTaint(dst, isTainted(src1) | isTainted(src2))`.
  This includes both alternatives regardless of the chosen value and **does
  not include condition taint**. It replaces previous destination taint.
- CINC, CSET, CSETM: `setTaint(dst, conditionFlagTaint)`. CINC intentionally
  ignores its data source taint. Condition flag sets follow the table above;
  AL/default gives false. This query happens after destination callbacks,
  so callback mutations to flag taint must be visible.
- CINV, CNEG: `taintUnion(dst,src)`. This preserves existing destination
  taint, adds source taint, and ignores flag taint. It is not assignment.
  `src/libtriton/engines/taint/taintEngine.cpp:207-229`, 328-330 and 493-499
  route to `unionRegisterRegister`, which taints destination if source is
  tainted, otherwise returns current destination taint.

W-register operands use existing parent-register taint behavior; zero-register
publication/taint must stay in the shared production primitives. Reusing a
generic "condition-or-selected-value" rule would change observable behavior.

## Domain and finite characterization

The capability covers decoded scalar W/X register forms, including their
native aliases and zero registers, under owner/scoped instruction and block
processing/prepared semantics. Existing safe handle-borrow, malformed prepared
operand and unported-domain errors remain explicit Rust boundaries. SIMD,
other instruction families, suspended aliases/active lifecycle, arbitrary
graph mutation/destruction and solver/LLVM are outside this unit.

Coverage must include every condition and all 16 NZCV combinations, W/X widths,
distinct and aliased destination/source registers, constants versus symbolic
sources/flags, flag-only versus source-only versus destination-only taint,
AST/IR modes, memory-composed min/max/absolute-value/mask programs, callback
replacement/reentry and failures at source reads/destination/PC publication.
Public tests should independently establish CINC's flag-only taint,
CINV/CNEG destination-taint preservation, and CNEG's duplicate read ordering.
Native differential recordings prove only their finite captured inputs;
they do not establish arbitrary callback graph-edit equivalence.
