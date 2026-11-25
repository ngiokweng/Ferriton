# ARM32/Thumb carry, reverse arithmetic, multiply and division contracts

Primary-source research for the coherent ARM32 integer-program capability,
against pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
This describes native source behavior; it is not a differential-validation receipt.

## Sources and supported dispatch

`oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp`
dispatches every handler below at lines 150, 181-186, 201-205, 210-211,
232 and 234-235. Native-supported enum IDs, also independently present in
`arm32-unit/data/mapping.rs`, are:

| Handler | ID | Native implementation lines |
| --- | --- | --- |
| ADC | 1 | 979-1043 |
| MLA | 80 | 2729-2774 |
| MLS | 81 | 2777-2817 |
| MUL | 91 | 2914-2956 |
| RSB | 117 | 3516-3576 |
| RSC | 118 | 3579-3644 |
| SBC | 122 | 3647-3718 |
| SDIV | 124 | 3755-3784 |
| SMLAL | 148 | 3954-4005 |
| SMULL | 173 | 4008-4064 |
| UDIV | 233 | 4991-5020 |
| UMLAL | 241 | 5074-5125 |
| UMULL | 242 | 5128-5184 |

These are decoded native handler IDs, not Capstone enum integers. S suffixes
use `isUpdateFlag` metadata. Other packed/DSP multiplication instructions have
separate native handlers and are not implied by this scalar family.

All source line references below are to that native semantics file unless
another file is named. `sx(n,x)`/`zx(n,x)` add **n bits**, not extend to width n.

## Conditional publication and shared helpers

`buildConditionalSemantics` (250-267) first reads the condition flags, then
the old destination through the instrumented operand reader, then constructs
`ite(condition,result,old)`. A PC destination masks bit zero in the true arm.
The old destination is read even for an always-true or concrete condition.
`updateExecutionState` (270-277) changes instruction set only for a PC
destination, according to the unmasked result bit zero.

`spreadTaint` (693-709) checks condition-register taint at the time it runs.
A tainted condition forces destination/expression taint. Otherwise a true
condition applies the requested source taint and marks conditionTaken; a false
condition retains destination taint. This means conditionTaken sometimes comes
from taint propagation as well as an explicit handler step.

`controlFlow_s(inst,cond,dst)` (444-468) rereads PC when condition is true and
the destination is PC, otherwise publishes nextAddress. The two-destination
overload (471-500) rereads PC when either destination is PC. The no-destination
overload (430-441) always writes nextAddress. Every overload publishes a final
`Program Counter` expression and untaints PC, after the completed handler stages.

Expression publication uses the live symbolic factory and its actual returned
expression. Thus SET/simplification callbacks, replacement roots and partial
failures must retain their exact order. Do not precompute taint across writes:
the native handlers query it after expression publication.

## Carry and reverse arithmetic

ADC/RSB/RSC/SBC accept the native four-operand modified-immediate form. Before
source reads, operand 2 is replaced by a same-sized immediate rotated right
by operand 3. If either is not immediate, native throws
`Arm32Semantics::<handler>_s(): Invalid operand type.`. Existing safe prepared
operand validation may reject malformed shapes earlier; do not broaden its
approved error domain incidentally.

Let a and b be decorated source 1 and 2, and c be the one-bit C register.
Read a, then b, then c if needed, using the ARM32 source reader. Construct:

| Handler | Result node | Comment | Flag-input pair |
| --- | --- | --- | --- |
| ADC | `add(add(a,b),zx(W-1,c))` | `ADC(S) operation` | `(a,b)`, add |
| RSB | `sub(b,a)` | `RSB(S) operation` | `(b,a)`, subtract |
| RSC | `add(add(b,not(a)),zx(W-1,c))` | **`RSB(S) operation`** | `(b,a)`, subtract |
| SBC | `add(add(a,not(b)),zx(W-1,c))` | `SBC(S) operation` | `(a,b)`, subtract |

After conditional construction and destination expression publication, each
handler reads a fresh condition with `getCodeConditionAst`, then spreads taint
from a|b (plus C for carry handlers). Updating flags publishes **C, N, V, Z**
in that order. SBC skips C when destination is PC; the other three do not.
If condition is true, mark taken and update execution mode from the unmasked
result; finish with the destination-aware PC overload.

Existing formulas are reusable without algebraic rewrites: C-add 769-804,
C-subtract 807-843, N 712-733, V-add 913-943, V-subtract 946-976,
Z 736-766. The formulas reference the actual returned destination expression;
each flag wraps its new value and a callback-capable old-flag read in an ITE.
Old flag reads are not instruction read effects. Flags inherit parent taint
through `spreadTaint`. Carry input itself is an ordinary instrumented operand
read and is included in the instruction register-read effects.

## Single-destination multiplication

MUL reads source 1 then 2; MLA/MLS read source 1, 2, then accumulator source 3.
All use the ARM32 source reader with pipeline-adjusted PC semantics.
For W=32, each source is sign-extended by **2*W=64 bits**, yielding 96-bit
arithmetic, then the low W bits are extracted:

| Handler | Wide node | Comment |
| --- | --- | --- |
| MUL | `mul(sx(64,a),sx(64,b))` | `MUL(S) operation` |
| MLA | `add(mul(sx(64,a),sx(64,b)),sx(64,acc))` | `MLA(S) operation` |
| MLS | `sub(sx(64,acc),mul(sx(64,a),sx(64,b)))` | `MLS operation` |

Each then uses conditional destination construction and publishes its expression.
MUL rereads the condition afterwards. MLA/MLS take the condition from
`node1->getChildren()[0]`, the constructed ITE's first child, rather than reread
flags. This distinction is observable with callbacks or expression optimization.

Taint includes **only sources 1 and 2**, even for MLA/MLS; the accumulator is
read into the AST but ignored by the taint request. MUL/MLA update N then Z
when isUpdateFlag is true; MLS updates no flags. All explicitly mark taken
when condition is true, but none calls updateExecutionState. Finish uses
the one-destination PC overload. Thus unusual prepared PC destinations do
not inherit arithmetic mode-switch behavior automatically.

## Paired long multiplication and accumulation

Operands are `[dstLo,dstHi,src1,src2]`. All read src1 then src2 using the ARM32
source reader. SMLAL/UMLAL additionally read old dstLo then dstHi through that
source reader before reading the condition. SMULL/UMULL do not read those
accumulators here.

Long multiply uses `mul(sx(64,a),sx(64,b))` for SMULL and
`mul(zx(64,a),zx(64,b))` for UMULL, so its internal width is 96 bits.
Long accumulation uses 64-bit arithmetic instead:
`add(mul(sx(32,a),sx(32,b)),concat(hi,lo))` for SMLAL, with zx for UMLAL.
The product stays on the left of the add.

Extract low bits 31:0 and upper bits 63:32. Construct both destination ITEs
before either write, reading generic old dstLo then generic old dstHi.
These ITEs do not use buildConditionalSemantics and therefore do not mask
PC bit zero. Publish low expression, then high expression, with comments
`<NAME>(S) operation - Lower 32 bits of the result.` and
`<NAME>(S) operation - Upper 32 bits of the result.`.

SMULL/UMULL query source taint separately before each destination spread,
so the first spread or overlapping destinations can affect the second query.
SMLAL/UMLAL compute one combined source|old-destination taint after both
expression publications, then spread the same Boolean to low followed by high.
When updating flags, publish N then Z via the paired helpers (846-910).
N references the high returned expression's high bit. Z uses logical AND
of separate zero comparisons of the two returned expression ranges; it is
not a concat equality. Both flag expressions inherit low|high parent taint.

When condition is true, mark taken, update mode from upper/dstHi **first**,
then lower/dstLo. Finish with the two-destination-aware PC overload. This
ordering matters if either or both destinations are PC or overlap.

## Division

SDIV/UDIV read dividend then divisor using **generic instrumented operand
reads**, not the ARM32 source helper: a prepared PC source observes its current
stored value rather than instruction address+8/+4.
Result is `ite(equal(b,bv(0,W)),bv(0,W),sdiv(a,b))`, or udiv. Preserve the
zero-divisor ITE even for concrete inputs. Signed overflow evaluation is
already handled by the numeric bitvector implementation.

Build the conditional destination and publish `SDIV operation` or
`UDIV operation`, reread the condition, spread source1|source2 taint, then
call the **unconditional next-PC overload**. Division has no explicit
conditionTaken step, no flag update and no mode switch. In particular,
a tainted true condition can leave taken unset because spreadTaint's
tainted-condition arm does not set it.

## Existing Rust seams and implementation gaps

- `arm-context-core/src/execution_arm32.rs:86-169` already provides condition,
  condition taint, spread, conditional destination and pipeline-aware source
  helpers with the required callback staging.
- `execution_arm32.rs:183-209` provides mode switching and single-destination
  PC finishing. Paired finish can choose an actual PC destination and reuse
  the same final publication semantics, retaining both-destination precedence.
- `execution_arm32_dataflow.rs:86-191` has add/sub/compare structure and modified
  immediates. Extend or reuse this infrastructure for carry/reverse arithmetic;
  preserve the exact native flag pair and SBC PC carry exception.
- `execution_arm32_dataflow.rs:194-330` already implements flag publication,
  N/Z, C add/sub and V add/sub with the native reference formulas. Paired
  long N/Z requires a small dedicated helper because zero tests both parents
  and taint is their union.
- `execution_arm32.rs:12-65` currently rejects these IDs before common IR.
  Add deliberate operand-shape/width validation together with dispatch;
  don't accidentally accept vector or packed forms through scalar handlers.
- Existing `execution_arithmetic.rs` has AArch64 multiplication/division
  primitives, but its source, conditional, flags and control-flow conventions
  differ. Reuse numeric/AST services rather than reuse its handler wholesale.

Characterization should include ARM/Thumb forms, conditional false/true and
condition-tainted cases, source/accumulator/destination overlaps, S flags,
zero divisors/signed overflow, modified immediates, callback partial failures,
replacement roots and complete mixed arithmetic programs. Prepared-only
odd/PC destinations require explicit domain decisions and do not follow
architectural expectations by assumption.
