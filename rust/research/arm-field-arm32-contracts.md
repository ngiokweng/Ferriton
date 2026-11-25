# ARM32 field, extension and permutation contracts

Primary source is the pinned Triton commit
`0ff0315021c416995e169334b25eb84f818caaeb`, under
`rust/oracle-native/triton-pinned/`. All semantics references below are to
`src/libtriton/arch/arm/arm32/arm32Semantics.cpp`; instruction IDs are from
`src/libtriton/includes/triton/arm32Specifications.hpp:87` onwards.
These are source contracts to characterize, not a claim that every decoded
form has passed differential tests.

## Inventory and AST shape

| Native ID | Handler/source line | Value before conditional wrapping |
| --- | --- | --- |
| 9 | `bfc_s:1309` | Optional old-destination upper extract, `bv(0,width)`, optional old-destination lower extract; use the single chunk directly, otherwise concatenate. |
| 10 | `bfi_s:1356` | Same chunks, with `extract(width-1,0,src)` in the middle. Read source before old destination. |
| 123 | `sbfx_s:3723` | `sx(dst_bits-width, extract(lsb+width-1,lsb,src))`. |
| 231 | `ubfx_s:4959` | Same extract with `zx`. |
| 222 / 224 | `sxtb_s:4745`, `sxth_s:4800` | `sx(dst_bits-8/16, extract(7/15,0,src))`. |
| 259 / 261 | `uxtb_s:5279`, `uxth_s:5334` | Same shape with `zx`. |
| 223 / 260 | `sxtb16_s:4770`, `uxtb16_s:5304` | Concatenate extended `src[23:16]` and extended `src[7:0]`, each extended by eight bits. |
| 219 / 221 | `sxtab_s:4649`, `sxtah_s:4713` | `bvadd(src1, sx(24/16, extract(7/15,0,src2)))`. |
| 256 / 258 | `uxtab_s:5183`, `uxtah_s:5247` | Same shape with `zx`. |
| 220 / 257 | `sxtab16_s:4681`, `uxtab16_s:5215` | Concatenate two **separate 16-bit adds**: `src1[31:16]+extend(src2[23:16])` and `src1[15:0]+extend(src2[7:0])`. No carry crosses lanes. |
| 109 | `rbit_s:3248` | Concatenate single-bit extracts with indices ascending from zero to source width minus one. |
| 110 | `rev_s:3320` | Concatenate `src[7:0], src[15:8], src[23:16], src[31:24]`. |
| 111 | `rev16_s:3280` | Concatenate `src[23:16], src[31:24], src[7:0], src[15:8]`. |
| 112 | `revsh_s:3360` | `sx(16, concat(src[7:0],src[15:8]))`. |

Native dispatch explicitly includes these handlers at lines 157-158,
195-198, 204, 221-226, 231 and 236-241. They are scalar ARM32 handlers;
the paired extension forms operate on two halfword lanes in a scalar word.
Decoder/form availability must be measured in both ARM and Thumb modes.

## Read, callback and publication ordering

All handlers except REV read sources using
`symbolicEngine->getOperandAst(inst, operand)`, preserving decorated shifts
but reading the actual PC register rather than the pipelined ARM PC value.
REV uniquely uses `getArm32SourceOperandAst` (`:3325`, helper `:348`): the
helper first records the ordinary source read, then replaces PC value with
instruction address plus 8 in ARM or plus 4 in Thumb and reapplies a shift.
Do not substitute this helper for every instruction.

Bitfield bounds metadata is obtained with immediate getters, **without**
`getOperandAst` immediate-read effects (`:1309-1317`, `:1356-1365`,
`:3723-3732`, `:4959-4968`). BFC reads old destination once while constructing
the chunks. BFI reads source then old destination. Both read destination
again in `buildConditionalSemantics`. Extract handlers read only source
before that shared conditional stage. Extend-and-add handlers read src1
then src2 before creating their AST.

`buildConditionalSemantics:250-267` reads the condition first, then always
reads old destination, even for AL and even when condition is false; it
returns `ite(condition, value, old_dst)`. For PC destinations it clears bit
zero of the true value first. It is not an optional optimization to skip
condition/old-destination reads.

Most handlers publish their destination expression and only **then** call
`getCodeConditionAst` again, followed by taint queries/spread. RBIT and REV16
instead capture this second condition **before** publication (`:3266-3270`,
`:3306-3310`). Thus callbacks that mutate flags during publication can
affect the second condition in BFC/BFI/extract/extend/REV/REVSH, but not
RBIT/REV16. Initial conditional AST and later condition may differ.

Expression comments are the uppercase mnemonic followed by ` operation`.
Use the expression returned by the live factory and preserve completed
effects on callback failure. Native ordering is part of the characterization
contract; do not reduce these to concrete writes followed by metadata.

## Taint, conditionTaken and PC

`spreadTaint:693-710` first queries **current** condition-flag taint. If
tainted, it taints destination regardless of concrete condition and does
not itself set `conditionTaken`. Otherwise a true second condition assigns
the requested taint and marks the instruction taken; false preserves current
destination taint. Expression taint is the result of that operation.

Requested taint for unary transforms/extracts/extensions and BFI is current
source taint; extend-and-add uses the union of src1 and src2. BFC unusually
uses taint of operand 1, the **lsb immediate**, so a taken untainted-condition
BFC clears destination taint despite retaining destination bits. BFI likewise
ignores retained destination bits when selecting requested taint. Preserve
these native rules rather than computing taint from AST dependencies.

SXTAB/SXTAH/SXTAB16 and unsigned equivalents, SXTB16/UXTB16, REV and REVSH
explicitly set `conditionTaken` whenever the second condition evaluates true,
even when condition flags are tainted. Plain SXTB/SXTH/UXTB/UXTH, bitfields,
RBIT and REV16 rely only on `spreadTaint` and therefore differ for tainted
conditions.

All these handlers except REV end with the no-destination
`controlFlow_s(inst):430`, which publishes constant next PC and clears PC
taint. They do not change execution mode. REV, when its second condition
is true, calls `updateExecutionState(dst,node1):270` on the **unmasked**
computed value and uses `controlFlow_s(inst,cond,dst):444`. A taken PC
destination therefore changes Thumb mode from bit zero of node1 and
republishes the already assigned PC via a register read. False condition
advances normally. Preserve this special handling and its partial-state order.

These handlers do not update NZCV or add path constraints themselves.
Common pre/post IR and decoder IT-state behavior still apply.

## Errors and coverage risks

BFC/BFI/SBFX/UBFX explicitly reject `lsb + width > dst_bits` **before any
source AST read**, with exact messages
`Arm32Semantics::<handler>(): Invalid lsb and width.`. The native operands
are cast to u32 first; do not infer arbitrary wider prepared-immediate
semantics without an oracle case. Width zero is not caught by that explicit
guard and can fail later in `bv` or `extract`; preserve source order when
characterizing intentional prepared errors.

REV16 reads source before rejecting a non-dword operand with the exact
spelling `Arm32Semantic::rev16_s(): Invalid operand size.` (`:3285-3301`).
Ordinary decoded forms are dword; prepared malformed operands retain the
existing accepted Rust boundary unless that scope is deliberately expanded.

Useful differential traps: lsb zero/top bit, full width and narrow sign bits;
source/destination aliases; source-only and destination-only taint; BFC
taint clearing; rotated extension sources; lane overflow without cross-lane
carry; PC source versus destination; true/false/tainted conditions; IT
consumers; callbacks mutating flags/source taint at destination publication;
replacement roots and failure before versus after PC publication.
