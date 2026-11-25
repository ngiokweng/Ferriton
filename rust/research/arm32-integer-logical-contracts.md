# ARM32 integer logical and shift contracts

Research for the coherent ARM32/Thumb integer-program capability, 2026-11-25.
Primary source is retained Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb`. Native paths below are relative
to `rust/oracle-native/triton-pinned/`. These are the pinned implementation's
contracts, including observable quirks rather than an idealized ISA model.

## Inventory

The native dispatch is in
`src/libtriton/arch/arm/arm32/arm32Semantics.cpp:154-230`. Stable Triton
instruction IDs, from `rust/arm32-unit/data/mapping.rs`, are:

| Handler | ID | Native handler lines |
| --- | --- | --- |
| AND | 8 | 1143-1202 |
| BIC | 11 | 1405-1464 |
| CLZ | 21 | 1629-1692 |
| EOR | 34 | 1765-1824 |
| MVN | 92 | 2957-2994 |
| ORR | 93 | 3030-3090 |
| TEQ | 225 | 4924-4958 |
| TST | 227 | 4825-4859 |
| ASR | 408 | 1205-1278 |
| LSL | 413 | 2577-2650; existing Rust support |
| LSR | 414 | 2653-2726; existing Rust support |
| ORN | 415 | 3003-3027 |
| ROR | 416 | 3390-3463 |
| RRX | 417 | 3466-3514 |

The decoder mapping is generated from native specifications; IDs are not
Capstone IDs. Arithmetic and flags are independent of ARM versus Thumb
encoding once the decoded operands and metadata are supplied.

## Shared live state and conditional assignment

`buildConditionalSemantics`, native `arm32Semantics.cpp:250-267`, first
reads the instruction condition, then reads the old destination through
`getOperandAst(inst,dst)`. It returns `ite(condition,value,old)`, and masks
bit zero from the true value for PC destinations. Even an unconditional
assignment contains the conditional shape; do not short-circuit old reads.

`getArm32SourceOperandAst`, `:348-376`, first performs the normal operand
read. PC sources then become `bv(instruction_address + (Thumb ? 4 : 8),32)`
and are decorated again with any shift. `getArm32SourceBaseOperandAst`,
`:329-345`, requires a register, clones its metadata with shift type zero,
and uses a normal operand read: it does not adjust PC to address+offset.
An invalid base reports exactly
`Arm32Semantics::getArm32SourceBaseOperandAst(): Invalid operand type.`

`spreadTaint`, `:699-717`, checks current condition-register taint first.
If tainted, the destination becomes tainted regardless of concrete truth.
Otherwise a true condition assigns the requested taint and sets taken;
a false condition preserves destination taint. Returned expression taint
receives that result. These queries happen after expression publication
callbacks and can see changes those callbacks made.

`updateExecutionState`, `:270-277`, only changes mode for a PC destination;
the supplied AST's bit zero determines Thumb mode. `controlFlow_s` handles
the subsequent PC expression and taint. The existing Rust methods
`arm32_conditional`, `arm32_source_at`, `arm32_spread`, `arm32_update_state`
and `arm32_finish` in `arm-context-core/src/execution_arm32.rs:106-213`
already implement these stages; reuse them without whole-context clones.

## AND, BIC, EOR, ORR and MVN

AND/BIC/EOR/ORR have destination, source1, source2. A fourth operand means
the native modified-immediate expansion: source2 and operand3 must both
be immediate; rotate the 32-bit source2 value right by operand3 and replace
source2, retaining its size. The fourth operand is metadata and does not
become an immediate read effect. Invalid types throw the named handler's
`Arm32Semantics::<and|bic|eor|orr>_s(): Invalid operand type.`

Their common execution order is:

1. Expand the immediate, when present.
2. Read source1, source2; AND/EOR/ORR use the adjusted ARM source helper.
   BIC deliberately uses raw `getOperandAst(inst,src)` for both sources,
   so PC source semantics differ from the adjusted handlers.
3. Build respectively `and(a,b)`, `and(a,not(b))`, `xor(a,b)`, `or(a,b)`.
4. Build conditional destination assignment, then publish it.
5. Read the condition again, after destination publication callbacks.
6. Query current source taint OR and spread it to destination/returned root.
7. If updateFlag: publish C, N, Z, in that order; V remains unchanged.
8. If that second condition is true: set taken and update execution mode
   from the original unconditioned operation AST, before PC processing.
9. Finish through conditional control flow, preserving completed writes
   when any later callback fails.

The exact comments are `AND(S) operation`, `BIC(S) operation`,
`EOR(S) operation` and **`OOR(S) operation`**, the native ORR spelling.
MVN follows this sequence with only destination/source, adjusted source
reads, `not(source)`, source-only requested taint and `MVN(S) operation`.
Its carry helper receives source index 1 rather than index 2.

## ORN differs materially

Native `:3003-3027` reads both sources raw and constructs
`or(a,not(b))`, then the conditional destination AST. It reads its second
condition **before** destination publication, publishes `ORN operation`,
then queries current source taint and calls spreadTaint.

There is no updateFlag branch, explicit set-taken stage, execution-mode
update or conditional destination-aware PC finalization. It calls plain
`controlFlow_s(inst)`. A true untainted condition can still set taken
inside spreadTaint. Do not make ORN follow the other bitwise handlers.

## TST and TEQ

Both have two sources, no destination. Read both through adjusted source
helpers, then read the condition, construct AND or XOR, and publish the
unconditional volatile operation (`TST operation` / `TEQ operation`).
If the captured condition is true, set the returned volatile expression
taint from current source taint OR. Otherwise leave that expression's
existing taint untouched. Publish C, N, Z unconditionally using the same
condition snapshot; N/Z range comes from source1. A true condition sets
taken, then plain PC control flow runs. These handlers do not create paths.

## Carry for bitwise handlers

`cfBitwise_s`, native `:5359-5455`, has observable reads after destination
publication, including overlap effects:

1. Reread its source with the adjusted ARM helper.
2. For immediate input, determine rotation from opcode bytes: in ARM,
   `(opcode[1] & 15) != 0`; in 32-bit Thumb,
   `(opcode[1] & 4) != 0 || (opcode[3] & 0x40) != 0`; 16-bit Thumb is
   unrotated. A rotated value produces extract(31,31,source); otherwise
   read C directly without an instruction-read effect.
3. A shifted register rereads its unshifted base, then obtains shift count
   and base type from the register's properties. An unshifted register uses
   the already reread source and the LSL zero-count case.
4. For register cases invoke Shift_C below; it eagerly reads current C,
   even for counts which ultimately ignore carry-in.
5. Read old C again without an instruction-read effect, then publish
   `ite(condition,carry,oldC)` as `Carry flag`. Spread parent taint through
   the normal condition-sensitive helper.

The bitwise source read and unshifted reread are not interchangeable and
cannot be cached from the operation's earlier source reads. The source can
overlap the written destination, and callbacks can mutate it.

Existing `arm32_mov_carry` implements the immediate encoding test, but is
hardwired to source1. Existing `arm32_shift_carry_value` implements Shift_C.
Keep immediate C reads outside instruction effects via register_ast.

## ASR, LSR, ROR and RRX

ASR/LSR/ROR follow the existing LSL/LSR Rust template. Read unshifted
source1 base **before** reading the decorated source1. For two operands,
the decorated source is already the result. For three operands, read
source2, form `zx(24,extract(7,0,source2))`, then apply ASHR, LSHR or
ROR to the decorated source1. ROR should use the existing rotation API so
the symbolic rotation mode matches native AST behavior.

Build conditional assignment, publish `ASR(S) operation`, `LSR(S) operation`
or `ROR(S) operation`, then capture condition and query current source taint
(OR source2 taint for the three-operand form). On updateFlag invoke Shift_C
using the saved base and either source1 metadata (two operands) or source2
(three operands), then N, then Z. A true condition sets taken and updates
mode using the **conditional** assignment AST, then conditional finish.

RRX (`:3466-3514`) reads unshifted source base, decorated source, then
current C through the adjusted source helper, so C is an instruction-read
effect. Result is exactly
`extract(source_width,1,ror(concat(source,C),1))`. Publish `RRX(S) operation`
conditionally, recapture condition and spread **source-only taint**; C taint
is ignored. UpdateFlag invokes Shift_C/RRX, then N and Z. True condition
sets taken and updates mode from the conditional AST, then finishes.

### Shift_C and counts

`cfShift_s`, native `:5458-5557`, uses an immediate as a 32-bit count.
A shifted register uses its encoded properties; an unshifted register is
reread with an instruction-read effect and count is its low eight bits
zero-extended to 32. For fallback type RRX, **perform this register read
but then replace the count with constant bv(1,32)**.

`getShiftCAst`, `:5592-5702`, eagerly reads C without an instruction-read
effect. A concretely zero count returns that node directly. Otherwise:

| Type | Carry AST |
| --- | --- |
| ASR | `extract(0,0,ashr(base,count-1))` |
| LSL | `extract(32,32,shl(zx(33,base),zx(33,count)))` |
| LSR | `extract(0,0,lshr(base,count-1))` |
| ROR | `extract(31,31,ror(base,urem(count,bv(32,32))))` |
| RRX | `extract(0,0,base)` |

LSL's extension adds **33** bits to a 32-bit input, yielding width 65;
retain this native AST rather than simplifying it to a 33-bit operation.
Then cfShift reads old C again, publishes its conditional flag and spreads
parent taint. Shift count queries occur after destination callbacks.

`getShiftCAmountAst`, `:5733-5776`, forms the immediate AST and, when
shift-register metadata is nonzero, reads that register even if an immediate
shift type will be used. Register counts use low eight bits. Types 1..5
use immediate count, types 6..9 the register count; RRX_REG type 10 throws
`Arm32Semantics::getShiftCAmountAst(): ID_SHIFT_RRX_REG is an invalid shift operand.`
Other types throw `Arm32Semantics::getShiftCAmountAst(): Invalid shift operand.`
Base-type errors have the distinct native method spelling
`getShiftCBasicType()` (`:5705-5730`).

## CLZ

Native `:1629-1692` reads adjusted source, then builds a 32-level nested
ITE, testing bit31 first and bit0 last: first set bit returns its leading
zero count, all zero returns bv(32,destination_width). Publish conditionally
as `CLZ operation`, recapture condition, spread source taint, explicitly
set taken if true, then conditional destination-aware control flow.
There are no flag updates or execution-mode update. Do not compute CLZ as
a concrete integer; preserve its nested AST and source symbolic dependence.

## Reuse and implementation impact

Existing `execution_arm32_dataflow.rs:356-425` supports both LSL and LSR;
the latter is already dispatched by ID414. Generalize the shift selector
for ASR/ROR instead of replacing the tested count/carry code. Its private
helpers `arm32_flag:194`, `arm32_nz:211`, `arm32_shift_carry_amount:427`
and `arm32_shift_carry_value:479` can serve the added operations. If a new
sibling module calls them, expose only the required methods to the parent
module or make that new module a child of dataflow; no new production crate
or dependency is required.

The only missing Shift_C semantic for RRX in the current helper is the
unshifted-register forced-count-one rule. Preserve its source reread.
Add one reusable unshifted-base helper and one cfBitwise equivalent;
cfBitwise's no-shift register count must be constant zero, unlike
cfShift's count obtained by rereading an unshifted register.

Validation should include source/destination overlap, mutated source after
publication, true/false/all condition flags, taint from condition versus
source versus C, register counts 0/1/31/32/33/255/256, immediate encodings
with and without rotation, PC sources and PC destinations where native
decoder permits them, callback failure at destination/C/N/Z/PC, Thumb IT
metadata and complete load/mix/shift/test/branch/store programs. Keep
explicit malformed prepared-operand and safe borrow boundaries; native
handler source assumes valid operand vectors and does not justify unsafe
indexing in Rust.
