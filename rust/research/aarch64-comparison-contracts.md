# AArch64 conditional comparisons: pinned native contracts

F4d semantic research, 2026-11-25. Primary source is retained Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb`, verified from its checkout. Native
paths below are relative to `rust/oracle-native/triton-pinned/`. This describes
the pinned implementation, including its taint and AST behavior.

## Handler ordering and supported forms

The dispatcher routes CCMN and CCMP separately in
`src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp:296-297`; the handlers are
`ccmn_s:1773-1805` and `ccmp_s:1808-1844`. Each uses three operands: scalar
W/X source register, same-width register or immediate, and NZCV immediate.
The condition is instruction metadata rather than a fourth operand.

Both handlers perform these stages, without an `isUpdateFlag` guard:

1. Read operands 0, 1 and 2, in that order, through `getOperandAst(inst,src)`.
   Operand 2 is a real immediate read effect, even when the condition is true;
   source reads also occur when the condition is false.
2. Construct `bvadd(op1,op2)` for CCMN or `bvsub(op1,op2)` for CCMP.
3. Create a volatile expression with comment `CCMN temporary operation` or
   `CCMP temporary operation`. It is not a destination-register write.
4. Set the returned expression's taint to `isTainted(src1) | isTainted(src2)`.
   This query occurs after temporary-expression simplification callbacks.
5. Construct `cond = getCodeConditionAst(inst,bvtrue,bvfalse)` exactly once.
   Consequently condition flag reads occur after temporary publication and
   before any flag write. Callbacks from temporary publication may change the
   incoming flags that this snapshot reads.
6. Publish C, N, V and Z, in that order. Each uses the same condition node.
7. Invoke `controlFlow_s`, advancing PC and clearing PC taint.

CCMP/CCMN do not set conditionTaken or push a path constraint. A false
condition chooses immediate flags; it does not skip the temporary operation.
Decoder operands, code condition and flag metadata come from Capstone in
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:419-438`. Immediate size follows
the decoder's running operand size (`:449`), so observe the decoded W/X-sized
NZCV input rather than replacing it with an invented four-bit operand.
`symbolicEngine.cpp:689-695,837-854` creates the immediate AST and records its
read effect, including applicable existing immediate shift behavior.

## Condition AST and read order

`getCodeConditionAst`, `aarch64Semantics.cpp:469-643`, returns the first node
directly for AL and unrecognized/default conditions. Other conditions create
`ite(predicate,bv(1,1),bv(0,1))` with these predicates and read orders:

| Condition | Read order | Predicate |
| --- | --- | --- |
| EQ / NE | Z | `equal(Z,1)` / `equal(Z,0)` |
| GE / LT | N,V | `equal(N,V)` / `lnot(equal(N,V))` |
| GT | Z,N,V | `land(equal(Z,0),equal(N,V))` |
| LE | Z,N,V | `lor(equal(Z,1),lnot(equal(N,V)))` |
| HI | C,Z | `land(equal(C,1),equal(Z,0))` |
| LS | C,Z | `lor(equal(C,0),equal(Z,1))` |
| HS / LO | C | `equal(C,1)` / `equal(C,0)` |
| MI / PL | N | `equal(N,1)` / `equal(N,0)` |
| VC / VS | V | `equal(V,0)` / `equal(V,1)` |

The Rust `condition_predicate_live` and `condition_registers` in
`rust/arm-context-core/src/execution_controlflow.rs:78-136,334-347` already
implement those predicates and reads. For this family, wrap that logical
predicate in the native one-bit ITE before constructing flags. Reusing just
the logical predicate changes the observable AST. AL/default yields
`cond=bv(1,1)` and no flag reads, but still retains each flag's outer ITE below
unless the active AST optimization mode simplifies it.

The condition must not be rebuilt between C/N/V/Z writes. The CCMP source
explicitly explains this invariant at `aarch64Semantics.cpp:1827-1831`:
re-evaluation would observe flags already written by the same instruction.

## Exact flag ASTs

Let `A=op1`, `B=op2`, `T` be the actual returned volatile expression,
`R=extract(high,low,reference(T))`, `w=src1.bitSize`, and `h=src1.high`.
Each flag is **always** constructed as
`ite(equal(cond,bv(1,1)),computed,extract(bit,bit,nzcv))`.
Neither a concrete false predicate nor an AL condition authorizes a manual
shortcut; preserve the source tree and use the existing AST mode machinery.

| Flag | Computed node | Fallback bit | Native helper |
| --- | --- | --- | --- |
| C, CCMN | `extract(w-1,w-1,bvxor(bvand(A,B),bvand(bvxor(bvxor(A,B),R),bvxor(A,B))))` | 1 | `cfCcmn_s:924-963` |
| C, CCMP | `bvxor(extract(w-1,w-1,bvxor(bvxor(A,bvxor(B,R)),bvand(bvxor(A,R),bvxor(A,B)))),bv(1,1))` | 1 | `cfCcmp_s:966-1005` |
| N | `extract(h,h,reference(T))` | 3 | `nfCcmp_s:764-786` |
| V, CCMN | `extract(w-1,w-1,bvand(bvxor(A,bvnot(B)),bvxor(A,R)))` | 0 | `vfCcmn_s:1069-1103` |
| V, CCMP | `extract(w-1,w-1,bvand(bvxor(A,B),bvxor(A,R)))` | 0 | `vfCcmp_s:1106-1140` |
| Z | `ite(equal(R,bv(0,w)),bv(1,1),bv(0,1))` | 2 | `zfCcmp_s:819-851` |

All helper paths are in `aarch64Semantics.cpp`. Result references must be
constructed from `T`, not the raw add/sub AST: simplification can replace the
temporary root, and native expression attachment can return another final
expression after reentrant callbacks. Construct each later flag only after
the preceding flag's publication and callbacks complete; live expression
edits must remain visible. The existing `arithmetic_flags` and `flag_live` in
`rust/arm-context-core/src/execution.rs:539-646` implement the corresponding
unconditional formulas and publication order and are useful source-level
guidance, but do not silently add conditional behavior to their existing users.

## Taint, publication and partial failure

Each helper sets its returned flag expression's taint by
`setTaintRegister(flag,T.isTainted)` **after** publishing the flag expression.
The data-source OR from the temporary is the entire default taint policy.
Condition-flag taint and NZCV immediate taint are not combined with it. Thus
false-condition constant flag values can remain tainted from unused data
sources, while a symbolic/tainted condition can influence the flag AST without
making its taint true. Existing callback edits to `T.isTainted` before each
flag's taint query remain visible.

`src/libtriton/engines/symbolic/symbolicEngine.cpp:393-425` allocates an
expression ID before simplification and retains the replacement root. Its
volatile factory (`:1129-1133`) attaches newly created expressions and returns
the instruction's final attached expression. The register factory
(`:1116-1125`) creates the expression, assigns it to its parent register and
synchronizes concrete state (`:1141-1169`), then records the raw written node
and attaches expressions. Callback failures therefore retain completed IDs,
registry assignment, concrete writes and earlier instruction effects as
applicable; no transactional rollback occurs. Reuse the live Context
factories in `rust/arm-context-core/src/lib.rs:899-913,933-985`.

`controlFlow_s`, `aarch64Semantics.cpp:455-466`, publishes
`bv(inst.nextAddress,pcWidth)` with comment `Program Counter`, then clears PC
taint. Use the existing dispatch PC stage once after all four flags. Common
pre/post-IR mode filtering and instruction taint remain in their existing
shared implementation; concrete fallback selection does not bypass them.

## Independent assertions and finite coverage

Use executable native assertions and public Rust tests in addition to
serialized differential observations:

- For each handler and width, cover all 16 encoded conditions, all 16 initial
  flag combinations and all 16 fallback immediates; include same-register and
  zero-register sources, register/immediate second operands and immediate
  boundaries 0/31. Validate decoder metadata before treating a byte pattern
  as the intended instruction.
- Snapshot trap: CCMP `0-1`, HI, initial C=1/Z=0 and fallback NZCV=0 must
  produce C=0/N=1/V=0/Z=0. Recomputing HI after publishing C would incorrectly
  choose fallback N=0. Apply a corresponding CCMN carry-changing example.
- False-condition fallback must match NZCV's N/Z/C/V bits independently, but
  still attach one volatile temporary, four flags and PC in that order.
- Test signed overflow, unsigned carry/no-borrow, equal subtraction, zero
  addition, wraparound and W-register truncation with values computed by an
  independent fixed-width mathematical model.
- Flag-only symbolic conditions must appear in flag ASTs, and condition-only
  taint must not taint outputs. Source taint must taint all four flags even
  when the condition is false; verify temporary taint independently too.
- Record data reads before condition reads, C/N/V/Z/PC callback ordering,
  replacement temporary roots, callback-mutated incoming flags before the
  snapshot, and failures at temporary simplification and flag/PC writes.
- Compose CMP;CCMP/CCMN;CSET/CSEL and conditional-branch workloads, including
  symbolized/tainted inputs, owner/scoped instruction/block and prepared
  routes. Selection adds no path; only the subsequent branch adds one.

Existing approved malformed-operand, safe borrowing and migration-domain
boundaries remain explicit. This research does not approve arbitrary prepared
metadata, graph/destructor equivalence, solver/LLVM, SIMD, new targets or any
behavior differences. All finite coverage must be reported with its actual
recorded domain rather than claimed as full ISA equivalence.
