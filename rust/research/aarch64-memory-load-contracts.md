# AArch64 memory load contracts

Primary-source research for the AArch64-first memory capability (2026-11-25),
not a completed-port claim. Oracle revision:
`0ff0315021c416995e169334b25eb84f818caaeb` plus the retained local source pins.
All source paths below are relative to `rust/oracle-native/triton-pinned/`.
`S` means `src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`, `E` means
`src/libtriton/engines/symbolic/symbolicEngine.cpp`, and `C` means
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp`.

## Native inventory

The dispatch at S:318-361 contains 44 load handlers, including the existing LDR.
Instruction mnemonic spelling alone does not establish the decoded operand width.
The byte/halfword acquire handlers and ordinary unsigned LDRB/H deliberately
have different AST construction from LDURB/H and LDTRB/H.

| Handlers | Starting source lines | Native value AST | Comment |
| --- | --- | --- | --- |
| LDAR, LDARB, LDARH | S:3370,3388,3406 | `getOperandAst(inst, src)` | `<NAME> operation - LOAD access` |
| LDAPR, LDAPRB, LDAPRH | S:3424,3442,3460 | same | `<NAME> operation - LOAD access` |
| LDAXR, LDAXRB, LDAXRH | S:3478,3499,3520 | same; exclusive tag afterward | `<NAME> operation - LOAD access` |
| LDNP, LDP | S:3541,3569 | widened aggregate memory; low/high extracts | `<NAME> operation - LOAD access` |
| LDPSW | S:3631 | `sx(32, extract(31,0,op))`, then `sx(32, extract(63,32,op))` | `LDPSW operation - LOAD access` |
| LDR, LDRB, LDRH | S:3690,3746,3798 | `getOperandAst(inst, src)` | `<NAME> operation - LOAD access` |
| LDRSB, LDRSH, LDRSW | S:3850,3905,3960 | `sx(dst.bits-N, extract(N-1,0,op))`; N=8,16,32 | `<NAME> operation - LOAD access` |
| LDTR | S:4020 | direct operand AST | `LDTR operation` |
| LDTRB, LDTRH | S:4038,4059 | `zx(dst.bits-N, op)`; N=8,16 | `<NAME> operation` |
| LDTRSB, LDTRSH, LDTRSW | S:4080,4101,4122 | `sx(dst.bits-N, op)`; N=8,16,32 | `<NAME> operation` |
| LDAPUR | S:4143 | direct operand AST | `LDAPUR operation - LOAD access` |
| LDAPURB, LDAPURH | S:4161,4182 | `zx(dst.bits-N, op)`; N=8,16 | `<NAME> operation - LOAD access` |
| LDAPURSB, LDAPURSH, LDAPURSW | S:4203,4224,4245 | `sx(dst.bits-N, op)`; N=8,16,32 | `<NAME> operation - LOAD access` |
| LDUR | S:4266 | direct operand AST | `LDUR operation` |
| LDURB, LDURH | S:4284,4305 | `zx(dst.bits-N, op)`; N=8,16 | `<NAME> operation` |
| LDURSB, LDURSH, LDURSW | S:4326,4347,4368 | `sx(dst.bits-N, op)`; N=8,16,32 | `<NAME> operation` |
| LDXP | S:4389 | widened aggregate memory; low/high extracts | `LDXP operation - LOAD access` |
| LDXR | S:4420 | direct operand AST | `LDXR operation` |
| LDXRB, LDXRH | S:4441,4465 | `zx(dst.bits-N, op)`; N=8,16 | `<NAME> operation` |
| LD3, LD3R, LD4, LD4R | S:2379,2602,2846,3096 | per-element concrete-address memory reads, concat | `<NAME> operation - LOAD access` |

All scalar handlers take destination operand 0 and source operand 1.
Pair handlers take destinations 0/1 and source 2. There is no acquire barrier
or memory ordering state beyond the actual read/publication operations in these
handlers. Replicate loads perform repeated reads; they do not read once and clone.

## Shared ordering, effects and callbacks

`src/libtriton/arch/irBuilder.cpp:65-110` initializes every existing memory
operand's LEA before pre-IR cleanup and dispatch. `E:1262-1307` computes
`bvadd(bvadd(base, bvmul(index,scale)),disp)` (or subtraction for a subtracted
index), using decorated register ASTs. The AST is replaced even when the
numeric address is already nonzero; the numeric address is replaced only when
zero or when forced. Base and index reads can therefore call back before
the handler starts. Literal operands replaced inside a handler do not pass
through that earlier LEA initialization.

`E:859-910` always obtains the concrete memory value first, including in
symbolic/aligned/array modes. `C:615-632` runs the single memory-read callback
for the aggregate access before validating its size or reading bytes. The
byte reads then suppress callbacks. Native memory values are little endian.
The symbolic memory AST uses descending byte-address order in concat; a
single byte returns its node without concat. Aligned-memory mode can return
the recorded aligned AST after the concrete callback. Array mode performs
descending indexed selects and obeys SYMBOLIZE_LOAD.

`E:914-924` publishes the load access only after constructing its AST, then
records implicit segment/base/index reads in that order (`E:292-307`).
These reads call `getRegisterAst(inst,reg)` again; they are not satisfied by
the LEA snapshot. Register concrete reads call back before obtaining the
value (`C:646-650`). Thus a memory-read callback can change the values seen
by subsequent implicit address-register reads, while the numeric memory
address already selected by the handler remains the original address.

Scalar handlers create the destination expression, then assign taint from
the source memory operand, then optionally tag exclusivity/write back the
base, and finally create PC. `E:1116-1125` inserts the operand into its
parent, allocates/simplifies the expression, assigns it to the parent,
synchronizes the concrete parent register, records the operand write, and
returns `addSymbolicExpressions`' result. The concrete-register callback
precedes the actual write (`C:977-983`). `E:309-319` returns the last
expression attached since the factory's starting ID, which can differ from
the initially allocated expression under callback reentry. Handler taint
must be applied to that actual returned expression.

Parent insertion (`E:1051-1107`) zero-extends W-register and most vector
assignments according to the *node width*, not merely the destination width.
It preserves high parent bits for byte/halfword subregisters. Do not add an
extra handler-level zero extension where none exists in the native source;
that changes observable ASTs even when the final concrete value agrees.
AST_OPTIMIZATIONS can allocate `Extended part - <comment>` expressions before
the main expression (`E:393-425`); preserve factory use and expression IDs.

`src/libtriton/engines/taint/taintEngine.cpp:426-434` assigns destination
register taint according to whether *any* byte of the source memory operand
is tainted, overwriting previous destination taint. Address-register taint
does not enter these scalar load assignments. The query occurs after
destination publication callbacks and therefore observes their mutations.

Sequential PC (`S:455-467`) is an instruction-next-address constant with
comment `Program Counter`, followed by register and returned-expression
untainting. No load creates a path constraint or updates conditionTaken.
Exceptions preserve completed stages; do not make pair loads transactional.

## Literal loads and writeback

LDR (`S:3694-3697`) and LDRSW (`S:3964-3967`) replace an immediate source
operand with `MemoryAccess(absoluteImmediateValue, dst.getSize())` when
there are exactly two operands. This mutation is visible on the Instruction.
LDRSW therefore reads the destination's byte width (normally eight), then
extracts/sign-extends the low 32 bits. Its taint assignment also considers
the entire mutated memory operand, including the otherwise discarded half.
Do not reduce that literal access to four bytes in a faithful port.

LDR/B/H/SB/SH/SW support optional writeback (`S:3708-3740`, repeated in the
following handlers). After destination publication and taint:

1. Three operands mean post-index: read the *current* base register AST,
   then decorated immediate AST (recording its read), create
   `bvadd(base, sx(base.bits-imm.bits,imm))`, publish base with comment
   `<NAME> operation - Base register computation`, then set the returned
   expression's taint to the base register's current taint.
2. Two operands plus writeback mean pre-index: publish the stored source
   memory LEA AST directly with the same comment, then query base taint.
   No additional base AST read occurs at this stage.
3. Finally update PC.

Native code tests the operand count before the writeback flag, so a prepared
three-operand instruction takes the post-index path even when writeback is
false. A destination/base overlap influences the post-index base read because
the loaded destination was already published. A publication callback can
likewise affect base taint. LDAR/LDAPR/LDAXR, LDTR, LDAPUR, LDUR and LDXR
families do not implement this optional writeback path.

## Pairs and exclusivity

LDNP, LDP and LDXP mutate source memory bits to
`(dst1.bits+dst2.bits)-1:0` *before* reading it (`S:3546-3550`, `3574-3578`,
`4394-4398`). They read once, construct low `dst1.bits` and high
`dst2.bits` extracts, publish destination 1 then destination 2, and only
then perform taint assignment 1 followed by taint assignment 2. Both use
the whole widened memory range. A tainted byte in the second half taints
the first destination as well. Failure during the second destination
factory leaves the first publication without either later taint update.

LDPSW (`S:3631-3686`) does **not** widen the decoded memory operand. It reads
it as supplied and extracts its low and high words, extending each by 32
bits. It otherwise publishes both destinations before applying either
taint assignment. LDP and LDPSW support four-operand post-index or
three-operand pre-index writeback, after the two taint assignments, using
the same current-base/decorated-immediate or stored-LEA rules as LDR.
LDNP and LDXP do not write back.

LDAXR/B/H (`S:3478-3538`), LDXR/B/H (`S:4420-4486`) and LDXP
(`S:4389-4417`) set the source memory's exclusive tag after all their
publication and taint steps and before PC. They do not clear other tags.
`C:1310-1322` inserts every byte address in the access into the exclusive
set; `C:1297-1307` considers an access exclusive if *any* addressed byte
is in the set. These are byte-range tags, not architectural granule or
thread reservations. Preserve wraparound address arithmetic.

## Structure and replicate vector loads

LD3/LD4 use N=3/N=4 vector destinations followed by memory at operand N.
Let element byte size be E, vector byte size be V, lane L and destination
index J. LD3 (`S:2379-2599`) and LD4 (`S:2846-3093`) create fresh undecorated
`MemoryAccess(baseAddress + (L*N+J)*E,E)` values. For each lane in increasing
order they read J=0..N-1, then query each corresponding element's taint.
Each read node is pushed to the front of its destination list, yielding
high-to-low concat after the loop. Valid VAS values are
16B,8B,8H,4H,4S,2S,2D; 1D is rejected. All reads and all taint queries
finish before destination expression 0..N-1 publication.

LD3R (`S:2602-2843`) and LD4R (`S:3096-3367`) use the same VAS set plus
1D. They select `MemoryAccess(baseAddress+J*E,E)` once but call
`getMemoryAst(inst,access)` afresh for **every lane**, J=0..N-1 each time,
then query taint each time. A read callback can change the replicated
value between lanes; replacing this with one read per source changes
semantics. Derived element accesses have no base/index/LEA decorations,
so they do not add implicit source-base reads and array mode uses concrete
addresses for these element ASTs.

After constructing all concats, publish all destination expressions in
order, then set their returned expression `isTainted` fields from the
accumulated lane booleans. These four handlers **do not call taintAssignment
or update the taint engine's destination-register state**. Existing vector
register taint is consequently retained even when expression taint differs.
Do not normalize this asymmetry to the scalar load rule.

For N+2 operands with a register at N+1, read current base then offset
register AST, publish `bvadd(base,offset)` with `<NAME> operation - Post Index`,
then set the returned expression's taint to current base OR offset taint.
For N+1 operands and writeback true, read current base AST and add a
constant post-index; publish with the same comment and set returned
expression taint to current base taint. Neither form explicitly changes
the taint engine's base-register state. LD3/LD4 constants are N*V bytes
(24/48 or 32/64); LD3R/LD4R constants are N*E bytes (3/6/12/24 or
4/8/16/32). Update PC last.

Unsupported VAS throws exactly
`AArch64Semantics::<lowercase-handler>_s(): Invalid VAS encoding.`
before any element reads/publications, after the IR builder's LEA stage.
The native comments mentioning LD3 inside LD4 are source comments only;
the published expression comments correctly say LD4/LD4R.

## Characterization priorities

Record widths and full AST/effect traces rather than inferring widths from
assembly names. Include literal LDRSW upper-half taint, signed minima,
post/pre-index destination/base overlaps, aggregate pair read callbacks,
only-one-half pair taint, second-publication errors, source-memory mutation
from destination callbacks, exclusive overlap and range tags, and
AST_OPTIMIZATIONS expression allocation. Structure loads need callbacks
that mutate each repeated read and tests separating expression taint from
taint-engine register state. These facts come from the pinned implementation;
architectural intent is not a license to change them.
