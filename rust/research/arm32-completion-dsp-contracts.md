# Native ARM32 packed arithmetic completion contracts

Primary source: `oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp`,
revision `0ff0315021c416995e169334b25eb84f818caaeb`. These seven handlers share the
existing conditional expression, live operand, taint and program-counter services.
No dependency or hardware saturation model is needed.

## PKHBT and PKHTB

Native definitions are at lines 3092-3121 and 3124-3153. Instruction IDs are 94
and 95. Three operands decode as 32-bit registers; a shift decorates the third
register rather than appearing as a fourth operand.

1. Read source 1 and source 2 using `getOperandAst`, in that order. This retains
   the stored PC value for a PC source, unlike `getArm32SourceOperandAst` at
   lines 348-377. Existing operand services apply the decoded source shift.
2. PKHBT builds `concat(extract(31,16,source2), extract(15,0,source1))`.
   PKHTB builds `concat(extract(31,16,source1), extract(15,0,source2))`.
3. `buildConditionalSemantics` at lines 250-267 reads the condition first, then
   the old destination, and returns its ITE. A PC destination has the proposed
   result's bit zero cleared. Publish this expression with the exact comment
   `PKHBT operation` or `PKHTB operation`.
4. Recompute the condition after destination publication. A register-write or
   simplification callback can change the flags between these two observations.
   Spread the current OR of both source taints through `spreadTaint` at 693-710.
   Set `conditionTaken` when this second condition evaluates true.
5. Call plain `controlFlow_s(inst)` at 430-441. It always publishes the next
   instruction address and clears PC taint. These handlers do not preserve a
   PC destination as a branch and do not update the instruction-set state.

Neither handler updates NZCV or a saturation flag. A false predicate still
reads and publishes the destination ITE and advances PC. Callback failures keep
the completed earlier effects; do not stage an instruction-wide transaction.

## Signed halfword multiply-accumulate

SMLABB, SMLABT, SMLATB and SMLATT are defined at 3786-3825, 3828-3867,
3870-3909 and 3912-3951. Their IDs are 144, 145, 155 and 156. All four decoded
operands are 32-bit registers: destination, multiplier 1, multiplier 2,
accumulator. They intentionally follow the original's mathematical AST rather
than a replacement with a short host integer expression.

1. Read source 1, source 2 and accumulator with the pipeline-aware
   `getArm32SourceOperandAst`, in that order.
2. Select the low or high halfword of each multiplier according to the suffix.
   Each 16-bit extraction is sign-extended by `2 * destination_width + 16` bits;
   at the decoded width this creates a 96-bit value. The 32-bit accumulator is
   sign-extended by `2 * destination_width`, also to 96 bits.
3. Build `add(mul(extended_half1, extended_half2), extended_accumulator)`,
   extract bits 31..0, and build the conditional ITE. Publish using the exact
   mnemonic followed by ` operation`.
4. Recover the condition from the original ITE's first child; do not recompute
   it after publication or use a callback's replacement expression root.
5. Spread only `isTainted(source1) | isTainted(source2)`. The native handlers
   omit accumulator taint even when its AST is symbolic. Predicate taint still
   takes precedence through the common `spreadTaint` implementation.
6. Set `conditionTaken` if this retained condition evaluates true, then call
   the single-destination `controlFlow_s(inst, condition, destination)` at
   444-468. There is no `updateExecutionState` call in these handlers. A prepared
   PC destination therefore does not switch ARM/Thumb state.

The handlers do not update NZCV or the architectural Q flag on overflow. The
native source's missing accumulator taint and flag behavior are compatibility
requirements, not fixes to introduce during this port.

## UMAAL

UMAAL is defined at 5022-5072, ID 240. Four decoded operands are 32-bit
registers: low destination, high destination, source 1, source 2.

1. Read source 1, source 2, old low destination and old high destination with
   the pipeline-aware source helper, then obtain the condition.
2. Zero-extend both sources by 32 bits and multiply. Construct exactly
   `add(add(product, zx(32, old_high)), zx(32, old_low))` at 64 bits. Both old
   destinations are separate unsigned addends; this is not UMLAL's concatenated
   64-bit accumulator.
3. Extract bits 31..0 and 63..32. Read the old low destination again with raw
   `getOperandAst` for its ITE, then the old high destination for its ITE.
   Neither ITE uses `buildConditionalSemantics`, so no PC low-bit mask is added.
4. Publish the low expression and then the high expression before either taint
   operation. Comments are `UMAAL operation - Lower 32 bits of the result.` and
   `UMAAL operation - Upper 32 bits of the result.`. A failure during the high
   publication leaves the low publication intact.
5. Observe the OR of both source taints and both destination taints after both
   publications, and use that one snapshot for both `spreadTaint` calls.
6. If the retained condition evaluates true, set `conditionTaken` and update
   execution state using the high result first, then the low result. The low
   PC destination wins if both prepared destinations name PC.
7. Use two-destination control flow at 471-498: preserve the current stored PC
   when the condition is true and either destination is PC; otherwise publish
   the next address. Clear PC taint in either case. No flags are updated.

## Rust reuse and fixture encodings

`arm-context-core/src/execution_arm32_multiply.rs` already has long multiplication
with the same source/old-destination read order, paired publication and taint,
high-before-low state updates and final PC handling. Adding UMAAL as a separate
accumulation shape can reuse those mechanics, retaining its comment spelling
and lack of flag updates. SMLAxx can reuse the short-multiply conditional
publication path while extracting halfwords before extension and reading the
third source. PKH should use `input_at` rather than `arm32_source_at`.

The retained CPython 3.14.6 runtime, pinned native decoder and Keystone were
queried directly. With destination `r2`, sources `r0,r1` and accumulator `r3`:

| Instruction | ARM bytes | Thumb bytes |
| --- | --- | --- |
| PKHBT, no shift | `112080e6` | `c0ea0102` |
| PKHBT, LSL 16 | `112880e6` | `c0ea0142` |
| PKHTB, ASR 16 | `512880e6` | `c0ea2142` |
| PKHTB, ASR 32 | `512080e6` | `c0ea2102` |
| SMLABB | `803102e1` | `10fb0132` |
| SMLABT | `c03102e1` | `10fb1132` |
| SMLATB | `a03102e1` | `10fb2132` |
| SMLATT | `e03102e1` | `10fb3132` |
| UMAAL r2,r3,r0,r1 | `902143e0` | `e0fb6123` |

Keystone rejects the Thumb PKH assembly forms in this environment. The listed
exact Thumb encodings were decoded and successfully executed by pinned native
Triton; use the bytes directly rather than dropping Thumb coverage. These finite
decoded forms do not establish arbitrary prepared-operand conformance.

## Native optimized-overlap crash boundary

Native-only isolated probes found an access violation (`0xc0000005`) when
SMLAxx writes a symbolic register that is also the accumulator and optimization
reduces the computed result to that register's existing reference. This is an
original-process crash during `processing`, not an observation serialization
error or Rust-port mismatch. The new characterization corpus excludes
`AST_OPTIMIZATIONS` combinations for the overlapping SMLAxx fixtures; other
recorded modes and nonoverlapping optimized forms remain covered.

The minimal reproducer initializes `r0 = 0`, symbolizes `r1`, enables
`AST_OPTIMIZATIONS`, and processes `smlabb r1,r0,r1,r1` (`801101e1`). A native
simplification callback observes `ref!0`, node type 229, zero children immediately
before the process crashes. The source explains the failure: `AstContext::ite`
at `ast/astContext.cpp:869-876` returns the true expression for a concrete true
condition; zero-product and zero-add simplifications at 110-119 and 239-255,
followed by extract simplification, can collapse the arithmetic to the existing
reference. The SMLA handler then indexes `node1->getChildren()[0]` at
`arm32Semantics.cpp:3813` (and 3855/3897/3939 for the other forms), without
checking whether the optimized node has any children.

`arm32-completion-dsp-crash-root.json` preserves this isolated root observation
and exit status. `arm32-completion-dsp-crash-probes.json` preserves 56 native-only
probes: every tested nonoverlapping form succeeded; the overlapping forms failed
for a subset of seeds. The narrower finite input boundary avoids relying on
undefined behavior and does not prescribe a successful Rust result for a native
process crash. No existing recording, expected result, source or verifier was
changed by this investigation.
