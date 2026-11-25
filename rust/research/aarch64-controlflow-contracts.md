# AArch64 conditional-path contracts (F2)

Primary source is the retained solver-free Triton source under
`rust/oracle-native/triton-pinned/src/libtriton/`. Line numbers below are
relative to that source root. This research describes native behavior;
finite differential cases remain required before claiming the Rust port.

## Dispatch and delivery domain

`includes/triton/aarch64Specifications.hpp:90-566` declares the native
instruction enumeration; `arch/arm/aarch64/aarch64Semantics.cpp:278-295`,
`:388` and `:432-434` dispatch the handlers. The coherent F2 domain is:

| Handler | Native ID | Decoded operands |
| --- | --- | --- |
| B / B.cond | 16 | immediate destination; condition metadata selects flags |
| BL | 21 | immediate destination |
| BLR | 22 | X register destination |
| BR | 27 | X register destination |
| CBNZ / CBZ | 34 / 35 | W/X register, immediate destination |
| RET | 241 | absent operand defaults to X30; one register selects it |
| TBNZ / TBZ | 381 / 383 | W/X register, immediate bit, immediate destination |
| TST | 473 | W/X register, decorated register or immediate |

Existing F1 CMP/CMN and ADD/SUB flag-setting handlers provide comparison
inputs. Pointer-authentication branch variants, conditional selects,
CCMP/CCMN, exceptions and SIMD remain separate handlers, not implicit
coverage of this domain.

## Shared publication and failure order

`engines/symbolic/symbolicEngine.cpp:1116-1124` captures the starting
expression ID, inserts the operand in its parent, allocates/simplifies,
assigns the symbolic parent, synchronizes its physical register, records
the written operand, then appends the allocated expression range. Assignment
publishes the owner before physical SET callbacks (`:1143-1165`). A callback
exception preserves all preceding changes; later taint/condition/path work
must not run. Use the existing live register/volatile factories rather than
introducing another allocator or holding an instruction borrow through
callbacks. Reentrant allocation can change the factory's returned expression
tail, as in the retained F1 contract.

The native handlers below replace ordinary next-PC generation. They must
not call the F1 `execution_pc` afterwards. Common pre/post IR still runs,
and the existing block loop rejects a control-flow instruction followed by
another stored instruction only after that handler finishes successfully.

## Branches and calls

`arch/arm/aarch64/aarch64Semantics.cpp:1316-1342` (B) reads the target operand,
builds a constant next address, obtains a condition ITE (or the target
itself), publishes `B operation - Program Counter`, and taints PC from
the condition flags only. It sets `conditionTaken=true` only when the
original constructed node is an ITE with a true predicate, then pushes the
factory-returned expression as a path. Unconditional B does **not** set
conditionTaken. False conditions never clear a pre-existing true flag.

BL (`:1447-1469`) and BLR (`:1472-1494`) construct a constant next-address LR
node and read the target **before** publishing either expression. Publish
LR then PC with comments `<BL|BLR> operation - Link Register` and
`<BL|BLR> operation - Program Counter`. Only after both factories complete,
apply `taintAssignment(LR, src)`, then `taintAssignment(PC, src)`. This matters
when the source aliases X30 or callbacks alter taint. Set conditionTaken
true and push the PC expression afterwards.

BR (`:1597-1615`) reads its operand, publishes `BR operation - Program
Counter`, assigns PC taint from that operand, sets conditionTaken true,
and pushes that expression.

RET (`:5101-5113`) selects its sole operand or X30, reads it, publishes
`RET operation - Program Counter` and assigns PC taint. Unlike BR, it
neither sets conditionTaken nor pushes a path. Preserve this behavior.

## Conditions and flag-read order

`includes/triton/archEnums.hpp:165-183` gives IDs. The exact logical forms
and operand acquisition order are in
`arch/arm/aarch64/aarch64Semantics.cpp:469-643`; taint dependencies are
`:646-716`.

| Condition ID | Predicate | Flag acquisition order / taint OR inputs |
| --- | --- | --- |
| INVALID=0, AL=1, unknown/default | target directly, no ITE | none; false taint |
| EQ=2 | Z == bv1 | Z |
| GE=3 | N == V | N, V |
| GT=4 | land(Z == bv0, N == V) | Z, N, V |
| HI=5 | land(C == bv1, Z == bv0) | C, Z |
| HS=6 | C == bv1 | C |
| LE=7 | lor(Z == bv1, lnot(N == V)) | Z, N, V |
| LO=8 | C == bv0 | C |
| LS=9 | lor(C == bv0, Z == bv1) | C, Z |
| LT=10 | lnot(N == V) | N, V |
| MI=11 | N == bv1 | N |
| NE=12 | Z == bv0 | Z |
| PL=13 | N == bv0 | N |
| VC=14 | V == bv0 | V |
| VS=15 | V == bv1 | V |

Every predicate wraps `ite(predicate, target, next)`. Read flags through
the instruction-aware operand path, preserving recorded read effects and
callbacks; do not evaluate flags early in concrete CPU code. Constants
above have one-bit width. The existing decoder maps NV/default to INVALID
(`rust/aarch64-unit/src/port.rs:1006-1024`).

## Compare and test branches

CBNZ (`arch/arm/aarch64/aarch64Semantics.cpp:1711-1739`) and CBZ
(`:1742-1770`) read src1 then src2, zero-extend both to PC width even when
extension is zero, compare against a PC-width zero and build an ITE.
CBNZ uses `lnot(equal(...))`, CBZ uses `equal(...)`. Publish
`<CBNZ|CBZ> operation - Program Counter`, set PC/expression taint to
`taint(src1) | taint(src2)`, set conditionTaken true only when the original
test passes, then push the returned expression.

TBNZ (`:6360-6393`) reads src1, src2 and src3 without initial extension.
Its predicate is `equal(extract(0,0,bvlshr(op1,op2)), bv1)`. Only src3
is zero-extended to PC width for the target. TBZ (`:6396-6429`) first
zero-extends **all three** operands to PC width, then uses the same
shift/extract with bv0; it also wraps the target in another zero extension
of zero bits. Preserve these different AST shapes, including ZX(0).
Publish `<TBNZ|TBZ> operation - Program Counter`, taint PC from src1 OR
src2 (not src3), set conditionTaken only when the original extracted bit
passes, then push the returned expression. Read operands in source order.

## TST and flags

`arch/arm/aarch64/aarch64Semantics.cpp:6432-6459` reads both operands,
builds BVAND, creates volatile `TST operation`, and assigns its taint from
both inputs. If update-flags metadata is true, publish in order:

1. constant zero C, comment `Clears carry flag`, untainted;
2. N from `extract(src1.high, src1.high, reference(parent))`, comment
   `Negative flag`, taint from the live parent;
3. constant zero V, comment `Clears overflow flag`, untainted;
4. Z from the standard zero helper, comment `Zero flag`, parent taint.

Then publish the ordinary next PC. Helper sources are `:719-728` (clear),
`:743-760` (N) and `:789-816` (Z). Rebuild each helper's reference after
preceding callbacks, retaining the F1 live-parent behavior. TST does not
assign a general register or alter its input's taint.

## Paths and existing Rust mapping

`engines/symbolic/pathManager.cpp:155-230` first skips non-symbolized PC
when PC_TRACKING_SYMBOLIC is enabled (the existing default), then skips an
untainted expression under ONLY_ON_TAINTED. It captures evaluated target
and width before unwrapping one outer ZX node. ITE paths preserve then,
else order and use destination equality to mark each branch taken; if both
destinations coincide, both can be marked taken. Direct paths use
`equal(pc, bv(destination, original_width))`. Preserve thread ID and source
address. Post-IR filtering does not undo an already pushed path.

Reuse `SymbolicRegistry::path_manager_mut().push_expression` in
`rust/ast-foundation-unit/src/port.rs:980-1066`; it already implements these
rules. Acquire the live Instruction only for the call, after all callback
work finishes. Use existing `AstContext::{bitvector,zx,extract,equal,ite,
land,lor,lnot,binary}` and `BinaryOp::{And,Lshr}`, and `flag_live` for
parent-taint propagation.
No new solver, AST implementation, dependency or engine is required.

## Acceptance and coverage risks

Run bounded multi-block programs using actual PC to select the next block,
including conditional both-outcome splits and a call/return. Record
concrete and symbolized/tainted inputs, W/X widths, all condition codes,
test bits near width edges, equal target/fallthrough, backwards offsets,
default/explicit RET, X30 call targets, PC_TRACKING_SYMBOLIC and IR filters.
Check paths/predicate ASTs, conditionTaken, LR/PC owners, ordered callback
traces and partial exceptions at operand reads, LR/PC writes and
simplification. Repeat through prepared, decoded, block and scoped APIs.
This bounds tested behavior; it does not claim all encodings, suspended
aliases, arbitrary callback graph mutation or complete destructor lifetimes.
