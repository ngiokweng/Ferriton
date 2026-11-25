# ARM32/Thumb data-flow execution contracts

Primary-source research for F3, 2026-11-25. This records the pinned local
implementation, not a completed-port claim or a substitute for native cases.
All C++ paths below are relative to `rust/oracle-native/triton-pinned/`.

## Source map

`src/libtriton/arch/arm/arm32/arm32Semantics.cpp` supplies:

| Behavior | Starting line |
| --- | ---: |
| Dispatch, including MOVW -> MOV and ADDW/SUBW -> ADD/SUB | 147 |
| Conditional destination AST | 250 |
| Destination-PC mode exchange | 270 |
| ARM32 source read, including PC | 348 |
| Sequential and destination-aware PC | 430 / 444 |
| Condition-taint selection and spread | 620 / 693 |
| N/Z flags | 712 / 736 |
| ADD/SUB carry | 769 / 807 |
| ADD/SUB overflow | 913 / 946 |
| ADD | 1047 |
| CMP | 1729 |
| LDR | 1921 |
| LSL / LSR | 2577 / 2653 |
| MOV / MOVT | 2819 / 2874 |
| STR | 4181 |
| SUB | 4578 |
| Bitwise/immediate carry | 5359 |

The public instruction/block entry and common IR ordering remain the F1/F2
contracts in `src/libtriton/context/context.cpp:602-627` and
`src/libtriton/arch/irBuilder.cpp:65-130`. A callback error preserves all
completed effects and skips later steps; full-block decoding precedes all
block execution. The existing Rust `LiveInstruction`, pre/post IR, input,
expression, taint and block-entry helpers are reusable.

## Shared conditional destination and PC rules

`getArm32SourceOperandAst` first calls the normal instruction-aware input
factory. For PC-register inputs it then replaces the returned AST with a
constant `inst.address + (Thumb ? 4 : 8)`, at operand width, and reapplies
the register shift if present. Preserve the initial read callback and
read-set AST; do not replace the underlying read with the synthetic PC
constant. Despite its alignment comment, this helper does not round that
constant to four bytes. Memory LEA initialization is a separate service.

`buildConditionalSemantics` builds the condition first, then reads the old
destination through the instruction-aware operand factory, then returns
`ite(cond, value, old_destination)`. If the destination register is PC,
only the then value becomes `value & bv(mask - 1, width)`. For STR the old
destination is memory: conditional stores still read memory, record that
load and create a store expression even when the condition is false.
AL does not skip the old-destination read or ITE construction.

Most handlers build a *second* condition after destination expression
creation. Do not cache one condition across both calls: reads, callbacks
and expression factories make the order observable.

`spreadTaint` first checks the instruction's condition-flag taint. A
tainted condition forces the destination/expression tainted regardless of
its concrete outcome. Otherwise a true condition sets the requested taint
and sets `conditionTaken`; a false condition preserves current destination
taint. Subsequent handler code sets taken again on true but never clears
an existing true value on false. Flag taint comes from the actual parent
expression returned by the factory.

For destination-PC operations, a true condition exchanges execution mode
using the *unmasked operation value* bit zero; the stored PC's bit zero is
cleared by the conditional destination AST. The destination-aware PC tail
reads the current PC through the instruction-aware input factory when the
condition is true and dst is PC; otherwise it creates next-address bv.
It then creates another PC expression `Program Counter` and untaints it.
It does not add a path constraint for the data-flow destination-PC forms.
An unconditional PC tail always uses next-address bv.

## MOV and MOVT

MOV/MOVW order (`:2819`):

1. Read old dst with ARM32 source helper, then src with that helper.
2. Build conditional src/old-dst ITE, including its own condition/dst reads.
3. Create destination expression `MOV(s) operation`.
4. Read a new condition; spread source taint through conditional spread.
5. If updateFlag: N, Z; for immediate src with non-PC dst, bitwise C;
   for PC dst, add-style C and V using the initially read dst/src ASTs.
6. If true: set taken, update mode from raw src.
7. Destination-aware PC tail.

MOVT (`:2874`) first changes the live immediate's bit range to `[15:0]`,
then reads dst/src, concatenates `src16` above `extract(15,0,dst)`, builds
conditional destination, creates `MOVT operation`, rereads condition and
spreads *source-only* taint. Do not union the old dst taint merely because
its low half survives. Optional flags are N then Z. It sets taken on true
and calls the destination-aware PC tail, but does not call mode exchange.

MOVS immediate carry (`:5359`) rereads src through the ARM32 source helper.
For ARM, `opcode[1] & 0x0f != 0` means rotated. For four-byte Thumb,
rotation is bit 10 of the first halfword OR bit 14 of the second; two-byte
Thumb immediates are unrotated. The new carry is expanded src bit 31 when
rotated, otherwise an instructionless old-C read. It then unconditionally
reads old C again, creates `ite(cond,new_c,old_c)`, publishes `Carry flag`,
and applies conditional spread. This helper is reached by MOV only for
immediate sources; MOV with a register source does not invoke it.

## ADD, SUB and CMP

ADD/SUB accept four-operand modified-immediate forms: when operands 2 and
3 are immediates, replace live operand 2 with a same-byte-size immediate
holding 32-bit rotate-right(value, rotation). Keep operand 3 in the live
instruction. An invalid fourth form throws the exact handler-specific
`Arm32Semantics::add_s(): Invalid operand type.` or `sub_s()` message.

Then read src1/src2 using ARM32 source semantics; create add/sub AST;
build conditional dst AST; publish `ADD(S) operation` / `SUB(S) operation`;
reread condition; conditional-spread OR of source taints. If updateFlag,
publish C,N,V,Z in order, except SUB-to-PC skips C. If condition is true,
set taken and update mode from the *raw* arithmetic result. Finally run
the destination-aware PC tail.

CMP reads two ARM32 source ASTs, then condition, then creates raw subtract
as volatile `CMP operation` without a conditional destination. Only a
concretely true condition copies source OR-taint to the volatile
expression. It always creates C,N,V,Z using the condition, sets taken on
true, and runs the unconditional sequential-PC tail. Unlike ordinary
destination spread, its volatile expression is not forced tainted solely
by tainted condition flags.

Flag formulas use `r = extract(dst.high,dst.low,reference(parent))`:

- C(add): `msb((a & b) ^ (((a ^ b) ^ r) & (a ^ b)))`.
- C(sub): `msb((a ^ (b ^ r)) ^ ((a ^ r) & (a ^ b))) ^ bv1(1)`.
- N: `extract(dst.high,dst.high,reference(parent))`.
- V(add): `msb((a ^ ~b) & (a ^ r))`.
- V(sub): `msb((a ^ b) & (a ^ r))`.
- Z: `ite(equal(r,bv(0,dst.width)),bv1(1),bv1(0))`.

For *each* flag, build its new value, perform an instructionless old-flag
read, wrap `ite(cond,new,old)`, create the flag expression with native
comment, then conditional-spread parent taint. Rebuild parent references
and inspect its current taint at each step; earlier callbacks may mutate
it. F1 arithmetic AST formulas are reusable, but its direct flag write
and unconditional taint assignment are insufficient for ARM32.

## LDR and STR

LDR (`:1921`) reads src memory, builds conditional dst, creates
`LDR operation - LOAD access`, rereads condition, spreads src taint, then
handles writeback. Three-operand post-index forms read base then offset,
sign-extend an immediate to base width (or use register AST), choose
add/sub from the offset's subtraction property, then create
`ite(cond,new_base,old_base)` as
`LDR operation - Post-indexed base register computation`. Two-operand
writeback reads base and uses `ite(cond,lea,old_base)` with comment
`LDR operation - Pre-indexed base register computation`. Both spread
current base-only taint. Finally true condition sets taken, updates mode
from the raw loaded value if dst=PC, then destination-aware PC.

STR (`:4181`) reads src register, builds conditional memory destination,
creates `STR operation - STORE access`, rereads condition, spreads source
taint, then writes back base similarly. Its post-index path explicitly
uses an immediate; register-post-index STR is not covered by that native
handler's valid operand assumptions. Both STR writeback comments are
`STR operation - Base register computation`. Finally set taken on true
and run the *unconditional* sequential-PC tail.

The shared input/expression factories retain memory LEA changes,
read/write metadata, symbolic byte splitting/array/aligned behavior,
pointer taint and failure timing. Do not implement false conditional
load/store as an early return: it removes observable callbacks and
symbolic expressions. LDR base/dst aliases read writeback base after the
load destination publication, retaining the native alias behavior.

## Shifts and practical coverage

`src/libtriton/engines/symbolic/symbolicEngine.cpp:700-791` defines shifts:
immediate ASR/LSL/LSR/ROR use the node-width count; RRX uses carry via a
33-bit concat/rotate/extract; register counts read a register, extract its
low byte and zero-extend. RRX_REG throws its native invalid-operand error.
These extra carry/count reads are instructionless. Existing
`ArmContext::register_ast` and `immediate_ast` already use
`SymbolicRegistry::decorate_register_ast_with_reader` for these callbacks;
the execution input helper should remain the single place adding the
explicit decorated operand to instruction read metadata.

A coherent F3 data-flow domain can include MOV/MOVW/MOVT, ADD/ADDW,
SUB/SUBW/CMP, word LDR/STR, immediate/register decorated arithmetic inputs,
condition outcomes, IT-decorated Thumb instructions, and supported
immediate/pre-index/post-index memory addressing. Characterize PC inputs,
PC destinations, aliasing, symbolization/taint and callback failures before
claiming them. Do not infer byte/halfword, multi-register, exclusive,
other standalone shift instructions, arbitrary malformed prepared operands
or the remaining native handlers from this domain.

## Decoded LSL/LSR aliases included by the sealed corpus

The sealed F3 fixtures for shifted MOVS decode natively as standalone LSL
and LSR (`ID_INS_LSL=413`, `ID_INS_LSR=414`), requiring these related
handlers without changing the fixture or expected result. Sources are
`arm32Semantics.cpp:2577-2727`, `cfShift_s:5456-5540`,
`getShiftCAst:5593-5683`, and shift amount/type helpers `:5687-5772`.

Both handlers first read src1 with its shift type cleared, retaining its
other decorations and an instruction read. They then read decorated src1.
Two-operand forms use that decorated source directly; three-operand forms
read src2 and explicitly shift src1 by `zx(24,extract(7,0,src2))`, including
when src2 is an immediate. Publish conditional destination with comment
`LSL(S) operation` / `LSR(S) operation`, reread condition, spread src1 taint
OR optional src2 taint, then if updateFlag create **C,N,Z**. Set taken on
true and update execution state using the *conditional destination node*,
which has already cleared destination-PC bit zero. Retain this difference
from MOV/ADD/SUB's use of their raw operation values. Finish with the
destination-aware PC tail.

Carry uses the original unshifted src1. A raw immediate count becomes a
32-bit bv without another immediate input record. A decorated register
count uses its shift decoration: immediate count bv, or instructionless
read of count register followed by low-byte extract/zero-extension. An
undecorated register count rereads through the ARM32 source helper and
uses its low byte. Even immediate shift decorations first read a stored
nonzero shift-register field when present, matching the helper's eager
evaluation order. Register shift IDs 6..9 normalize to base IDs 1..4;
RRX_REG retains the explicit native error.

`getShiftCAst` always makes an instructionless old-C read before checking
whether the evaluated count is zero. Zero count returns that old node;
this native decision is concrete even for symbolized counts. Nonzero:

- LSL: `extract(32,32,bvshl(zx(33,src),zx(33,count)))` for 32-bit src.
  Here zx's argument is the number of *additional* bits: the native tree
  is 65 bits, not 33. Preserve it rather than simplify the formula.
- LSR: `extract(0,0,bvlshr(src,bvsub(count,bv(1,count.width))))`.
- The decoration-driven shared helper also defines ASR analogously to
  LSR, ROR carry from bit31 of rotate-right by `count % 32`, and RRX
  carry as src bit zero; these do not imply standalone handler support.

After computing carry, read old C again and create the usual conditional
flag expression/spread. An early return for zero count would omit the
second old-C read and the C,N,Z expression publications.
