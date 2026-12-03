# AArch64 instruction support

Ferriton distinguishes instruction identification, operand decoding and execution.
The instruction catalog covers all 1,288 valid instruction IDs in the vendored
Capstone ARM64 enum. This is a finite decoder inventory, not a claim that every
instruction in every Arm architecture revision executes in Ferriton.

## Reference material

The architectural reference is Arm's [A64 instruction set documentation,
DDI0602](https://support.arm.com/documentation/ddi0602/latest/). Arm publishes
machine-readable instruction descriptions through its [Architecture Exploration
Tools](https://support.arm.com/downloads/-/exploration-tools). A particular XML
release must be selected explicitly before using it as a coverage baseline;
Ferriton does not currently vendor or interpret Arm's complete ASL specification.

The [A64 instruction pseudocode mirror at Stanford](https://www.scs.stanford.edu/~zyedidia/arm64/)
provides readable instruction pages and shared functions. The AES pages consulted
for this implementation identify the Arm pseudocode release as `2026-03_rel`.
For AES round ordering, see [AESE](https://www.scs.stanford.edu/~zyedidia/arm64/aese_advsimd.html):
the round key is XORed before ShiftRows and SubBytes. CRC uses the reflected
IEEE or Castagnoli polynomial without adding an initial or final complement.

## Instruction identities

`ferriton_aarch64_core::aarch64_instructions()` returns the full catalog as a slice
ordered by Capstone ID. Each `Aarch64Instruction` contains its Ferriton `id`, raw
`capstone_id` and lowercase `mnemonic`. The lookup functions
`aarch64_instruction_by_capstone_id` and `aarch64_instruction_by_name` return
`None` for an invalid ID or unknown mnemonic. Name lookup is ASCII case insensitive.

Existing Ferriton IDs remain stable. Several flag-setting mnemonics intentionally
share an existing ID, such as `add` and `adds`. Newly identified instructions use
`0x10000 + capstone_id`, keeping them separate from the existing ID range and
from `INVALID`. These extended IDs identify instructions even where execution
semantics or operand classes remain unsupported.

The checked-in catalog is derived from the vendored Capstone Rust enum and C
instruction-name tables. Rebuild or check it with:

```text
python scripts/generate_aarch64_catalog.py
python scripts/generate_aarch64_catalog.py --check
cargo test -p ferriton-aarch64-core
```

The catalog tests compare every row to Capstone's runtime mnemonic table and
verify preserved IDs and aliases. The catalog does not contain the enum's invalid
and ending sentinels.

## Execution boundary

Execution handlers construct bitvector ASTs and publish concrete register or
memory values, symbolic dependencies, instruction effects and taint. Support is
specific to operand forms and arrangements: a known mnemonic alone does not
establish execution support for all its scalar, Advanced SIMD, SVE or SME forms.
Unsupported dispatch currently returns `ExecutionFault::UndefinedInstruction`;
some unsupported operand classes fail during decoding before dispatch.

The expanded integer execution covers these additional groups:

- Advanced SIMD comparisons, absolute differences, min/max, reductions, pairwise
  arithmetic, widening and narrowing arithmetic, and multiply-accumulate forms.
- SDOT/UDOT, USDOT/SUDOT and SMMLA/UMMLA/USMMLA integer dot/matrix
  operations, including indexed sources, mixed signedness and wrapping accumulation.
- Saturating arithmetic and shifts, including symbolic cumulative `FPSR.QC`,
  signed-byte register shift counts, rounding, and upper-half insertions.
- Lane duplication/insertion and signed extraction, table lookup and extension,
  ZIP/UZP/TRN permutations, bit selection, and element-wise bit transformations.
- Modified immediates, including `MSL` fill bits and destructive `ORR`/`BIC`.
- Structure `LD1`/`LD2` and their replicate forms, `ST1`–`ST4`, and single-lane
  `LD1`–`LD4`/`ST1`–`ST4`, with register lists and post-index writeback.
- The LSE CAS/CASP, SWP, LDADD/LDCLR/LDEOR/LDSET/LDSMAX/LDSMIN/LDUMAX/LDUMIN
  families, ordering/byte/halfword variants and store aliases: 172 catalog IDs.
  These use the context's sequential memory model. Acquire/release variants do
  not model inter-thread ordering, and symbolic conditional stores use ITEs.
- Limited-ordering LDLAR/STLLR forms use the same sequential memory domain.
  LD64B/ST64B snapshot one 64-byte transfer across eight consecutive registers,
  with independent register dependencies and taint ranges. They require 64-byte
  alignment and use the selected model's endian control to reverse bytes within
  each word, retaining the register order. TBI0/TBI1 and memory-array addressing preserve
  the logical pointer's symbolic dependencies. The decoder recovers
  the LS64 transfer register omitted by Capstone 5's operand detail. ST64BV
  and ST64BV0 expose a device callback that supplies a symbolic 64-bit status,
  post-access 512-bit memory and byte taint. The callback defines the device's
  status-dependent update rules; without one, status is all ones and the memory
  result is an unconstrained symbolic value. ST64BV0 snapshots ACCDATA_EL1 into
  the low half of the first word. These device callbacks follow the concrete
  callback owner selected by `set_concrete_state`.
- `LDAXP`/`STLXP`, `CLREX`, raw `BFM`/`SBFM`/`UBFM`, `UXTW`, prefetch hints,
  `HINT`, `YIELD`, `SEV` and `SEVL` in the existing sequential execution domain.

Structure-list lane selectors are normalized across every register because the
vendored Capstone detail record attaches the selector only to the last register.
The missing `PRFM`/`PRFUM` hint detail is recovered from the encoded `prfop` bits.
Neither decoder correction treats a hint as an ordinary memory load.

The crypto module implements all eight CRC32/CRC32C data-width variants, AES
round and column transformations (`AESE`, `AESD`, `AESMC`, `AESIMC`), and
`PMUL`, `PMULL`, `PMULL2` for their Advanced SIMD polynomial forms, and the ten
SHA1/SHA256 hash, rotation and schedule-update instructions. AES substitution
uses a bitvector implementation of inversion in GF(2^8), so symbolic bytes remain
symbolic through substitution. These handlers do not evaluate symbolic inputs on
the host and insert their concrete results as constants.

The execution suite includes the standard CRC check string `123456789`, FIPS197
AES intermediate round states, SHA1/SHA256 `abc` digest programs, polynomial lane
and half selection, input-variable re-evaluation and taint propagation. Their opcodes were independently assembled
with an AArch64 Clang assembler. Run the focused checks with:

```text
cargo test -p ferriton-arm-context-core aarch64_crypto
cargo test -p ferriton-arm-context-core aarch64_atomic
cargo test -p ferriton-arm-context-core aarch64_simd
cargo test -p ferriton-arm-context-core aarch64_completion
cargo test --workspace
```

## Floating-point and extended crypto execution

The bitvector floating-point core implements half, single and double arithmetic,
fused multiply-add, square root, integer/format conversions, rounding and the Arm
reciprocal/reciprocal-square-root estimates. FPCR rounding, NaNs, signed zero,
subnormal handling and sticky FPSR exception bits remain symbolic. SIMD lane,
pairwise, reduction and BF16 conversion/dot/matrix forms have separate dispatch.
BF16 dot products distinguish standard round-to-odd behavior from FPCR.EBF.
FCADD/FCMLA support complex rotations and indexed pairs. FMLAL/FMLAL2 and
FMLSL/FMLSL2 widen FP16 sources before one FP32 FMA rounding, retaining FZ16
and signaling-NaN dependencies. SIMD SQRDMLAH/SQRDMLSH saturate their fused
rounded result and update cumulative QC.
FJCVTZS uses modulo-32-bit conversion, separately records invalid/inexact events,
and writes its architectural NZCV exactness result. Input flush controls distinguish
FIZ from FZ, including AH's suppression of FZ input flushing.
The shared FP core applies AH's default-NaN sign and register-order NaN selection,
including FMA's quiet-NaN/zero-times-infinity exception rule. FPAbs/FPNeg preserve
NaN encodings under AH. Arithmetic, square root, format conversion and comparisons
apply their operation-specific input-denormal rules. AH underflow uses precision
rounding with an unbounded exponent before testing tininess; flushing an exact
subnormal output raises both UFC and IXC in this mode.
Plain AH min/max returns operand two for NaN inputs and opposite signed zeros,
while numeric variants retain their distinct NaN, zero and output-flush rules.
Reciprocal estimates and refinement steps, and widened BF16 operations, apply
their AH overrides for input/output flushing, rounding and exception suppression.
The encoded AFP tests cover all three IEEE precisions, symbolic FPCR and predicate
reevaluation, inactive SVE lanes and taint propagation. These rules follow
Arm's [shared FP pseudocode](https://www.scs.stanford.edu/~zyedidia/arm64/shared_pseudocode.html),
including `FPProcessNaNs3`, `FPRoundBase`, `FPMinNum` and `FPRecipStepFused`.
Scalar floating-point results honor symbolic FPCR.NEP with the merge source
specified by each instruction, including the addend for fused multiply-add and
the second source for register comparisons. Bits above bit 127 are cleared.
Streaming mode suppresses NEP in the current model, which does not yet expose
the optional SME FA64 enable state. Merge-source and mode taint affect the result
without introducing dependencies into floating-point exceptions.
Unsigned URECPE/URSQRTE estimates cover SIMD and SVE forms without FPCR or FPSR
effects. Their tests enumerate every architectural estimate index.
These are implemented forms, not a claim of complete floating-point coverage.

Extended crypto handlers add SHA512, SHA3 logical operations, SM3 and SM4.
Regression programs check the SM3 `abc` digest and the standard SM4 key schedule
and encryption result. SM4 substitution is a symbolic multiplexer over its
architectural substitution table.

## Scalable state and execution

`ArmContext` and `CallbackContext` expose `sve_vector_length`,
`set_sve_vector_length`, `sme_vector_length`, and `set_sme_vector_length`.
Lengths are in bits, from 128 through 2048 in multiples of 128. Streaming mode
selects the configured SME length. Z/P/FFR state shares the low vector bits with
legacy SIMD registers. The whole ZA array and its typed tile views share
canonical byte rows for concrete values, symbolic expressions and taint.
Resizing retains surviving low bits and discards removed ZA rows. Instruction
mode changes and direct public SVCR writes rebind symbolic vector owners and
retain taint even for vectors without symbolic expressions.

The AST, evaluated numeric and variable domains support bitvectors up to
524,288 bits, enough for ZA at SVL2048. Solver model values preserve scalable
variable bits above the legacy 512-bit value domain.

SVE handlers currently include integer arithmetic and reductions; predicate
construction, comparisons, logic, breaks, iteration and unpacking; configurable
and saturating counters, predicate population counts, indexed predicate selection,
vector address generation and read/write dependency predicates; predicated
contiguous, gather and scatter memory forms; and FP
arithmetic, comparisons, reductions and conversions. Inactive FP lanes suppress
exception updates. Indexed FP multiply/accumulate selects its source separately
in each 128-bit segment. Inactive FADDA elements preserve the accumulator,
including its signed zero.
SVE floating pairwise operations interleave the two sources. FLOGB returns integer
exponents and architectural sentinels; FCVTX/FCVTXNT round to odd and retain the
required lower destination elements. Ordinary odd conversion overflows to maximum
finite values, while BF16's BFRound retains its specified infinity result.

FSCALE clamps the entire signed scale element before narrowing and rounding.
FEXPA uses architectural half/single/double coefficient tables with symbolic indices.
FTMAD, FTSMUL and FTSSEL retain coefficient, sign-selector and NaN dependencies.
Floating immediate duplicate/copy forms preserve exact VFPExpandImm values and
merging predicates; tests enumerate all 256 immediates in each format. Their decoded
immediate width follows the element, including FP16, independently of VL or PL.

SVE dot products and integer/BF16 matrix operations retain per-128-bit segment
selection. Widening FP16/BF16 bottom/top FMA forms and FCADD/FCMLA preserve
rotation and indexed-pair dependencies. Complex predicates mask real and imaginary
lanes independently, including exceptions. FMMLA follows separate multiply/add
roundings; FP64 blocks contain 256 bits and incomplete final blocks become zero.

Data operations include whole-vector ZIP/UZP/TRN/REV, extract, table lookup and
extension, insertion, compact, splice and last-element selection. Symbolic table
indices and compaction predicates remain AST inputs. SVE2 widening arithmetic
selects alternating bottom/top source elements; narrowing writes alternating
bottom/top destination elements and preserves the required old elements.
SVE integer saturation does not update the Advanced SIMD cumulative QC flag.
Further SVE2 handlers implement halving arithmetic, interleaved pairwise results,
long pair accumulation, widening absolute differences and doubling saturation,
rounded multiply-high accumulation, saturating shifts and narrowing, extensions,
shift insertion/accumulation and three-input Boolean operations. Variable shifts
use the complete signed element and architectural ShiftSat bounds.
LD2/3/4 and ST2/3/4 interleave their active elements; LD1RQ/LD1RO replicate
masked 128/256-bit blocks. Replicate loads apply the predicate to the first block,
and LD1RO zero-pads an incomplete final block. Signed LD1RS forms broadcast one
sign-extended value. Non-temporal contiguous and gather/scatter memory forms
retain symbolic predicates, addresses, per-register taint and correct element widths.
SUNPKHI/LO and UUNPKHI/LO select vector halves; SCLAMP/UCLAMP follow the ordered
min/max rule even for inverted bounds. CNOT, REVD's 128-bit elements, DUPM and
reverse saturating subtraction preserve their required lanes and dependencies.

BDEP/BEXT/BGRP retain symbolic mask-dependent bit positions. HISTCNT follows
active prefix elements, while HISTSEG and MATCH/NMATCH search their 128-bit
segments. Match results update PredTest flags. ADCL/SBCL produce adjacent sum
and carry lanes; EORBT/EORTB preserve the unselected destination elements. CADD,
SQCADD, CDOT and SQRDCMLAH use complex rotation and segment index rules.
Integer CMLA implements all rotations with wrapping accumulation, including
indexed source pairs selected separately in each 128-bit segment.
SVE2 AES and SM4 transformations share their symbolic block primitives with
Advanced SIMD, applying them independently per 128-bit block. Polynomial
PMULLB/PMULLT and SHA3 RAX1/XAR use their encoded element selection and rotation.

SME execution includes streaming controls, masked ZERO, horizontal/vertical tile
moves and memory slices, integer/FP outer products, and ADDHA/ADDVA vector
accumulation. Slice indices wrap by the actual element count, including lengths
such as SVL384. Mode and tile state are explicit; architectural enable checks
and exception transitions are still incomplete.
Same-precision floating outer products force default NaNs and suppress FPSR events.
FP16 outer products fuse each pair before adding it to the FP32 accumulator;
BF16 pairs use standard or EBF dot-product rules. Row and column predicates mask
each source independently, including zero-times-infinity effects when its partner
is inactive. Wholly inactive cells retain their previous bits and symbolic state.

FlagM/FlagM2 handlers cover CFINV, AXFLAG, XAFLAG, RMIF and SETF8/SETF16.
GMI and SUBP/SUBPS retain tagged pointer and symbolic arithmetic dependencies.
ADDG/SUBG implement the `2026-03_rel` tag-selection rules, including GCR_EL1
exclusions, circular selection across sparse masks, the all-excluded zero result,
and the selected model's SCTLR_EL1.ATA0/ATA gating. Address arithmetic, carry
through tag fields, symbolic controls and taint remain independent of allocation-tag storage.
Both instructions advance through the allowed tags using the encoded positive
tag offset; SUBG subtracts the address offset. GCR_EL1 has a stable register
identity and MRS/MSR preserve its implemented Exclude/RRND bits with RES0 elsewhere.
The tests compare all 16 start tags and all 16 offsets across sparse exclusion
masks by re-evaluating symbolic inputs against Arm's bounded walk.
IRG combines explicit and GCR exclusions, advances the RGSR_EL1 seed with Arm's
four LFSR feedback steps, and updates its tag only when the selected model's tag
access is enabled and RRND is clear. RGSR_EL1 has a stable register identity; MRS/MSR preserve only
its implemented seed and tag fields. RRND selects a fresh four-bit symbolic input
for each instruction and maps it to an allowed tag. This models every permitted
outcome, with an initial concrete choice, rather than a hardware probability
distribution. This implementation leaves RGSR unchanged in RRND mode, as permitted
by the implementation-defined generator. Disabled tag access consumes no random
input and retains RGSR. Symbolic ATA/RRND, exclusions, seed and taint remain live;
the pointer address does not taint the generator state.

Allocation tags have independent concrete and symbolic memory, one four-bit tag
per 16-byte granule. `allocation_tag`, `write_allocation_tag`, `allocation_tag_ast`,
`set_allocation_tag_taint` and `is_allocation_tag_tainted` are available on both
context APIs. These APIs use flat image addresses directly. Tags survive concrete
snapshots and transplantation; resetting the CPU clears them. Data writes do not
implicitly replace allocation tags, and tag taint is independent of byte taint.
LDG/STG/ST2G/STZG/STZ2G and STGP use this storage in the selected architectural
image domain. ATA0/ATA gates tag reads/writes, while zeroing data stores still execute
with tag access disabled. TBI0/TBI1 select the image address symbolically; pre/post-index
writeback retains the logical pointer. LDG replaces only destination bits 59:56.
STGP takes its tag from the effective address, snapshots overlapping sources and
applies the model's symbolic endian control separately to each eight-byte data
source. The vendored Capstone pair decoder now handles all three STGP addressing forms.

LDGM/STGM transfer the packed tag nibbles selected by address bits 7:4, for all
GMID_EL1.BS sizes from 16 through 256 bytes. STZGM writes its source's low nibble
and zeroes every granule in the DCZID_EL0.BS block, from 16 bytes through 2 KB.
Both size registers default to BS=4 (64 bytes); GMID_EL1 has a stable register
identity, MRS masks reserved bits, and instruction MSR writes are rejected.
Direct debugger writes can configure the implementation-defined size. Invalid
sizes return an error before memory effects. Symbolic sizes record the chosen BS
as a path condition because the size changes the executed transfer count; another
size requires re-execution. Packed values, nibble selection, tag-array addresses
and ATA remain symbolic within that path. Tests enumerate all sizes and packed
tag positions, disabled ATA, SP/XZR, base/destination overlap and taint.

Unaligned tag stores and enabled SP alignment checks return `AlignmentFault`
before memory or writeback effects and retain the faulting PC. Symbolic alignment
checks record the selected path. This fault result does not yet perform exception
entry or populate syndrome/address registers. Translation, memory attributes and
additional MTE control regimes remain open.

`DC ZVA`, `DC GVA` and `DC GZVA` use the same implementation-defined
`DCZID_EL0.BS` block range. ZVA clears data, GVA writes the logical pointer tag
to every granule, and GZVA performs both effects. Symbolic pointers, pointer tags,
ATA and taint remain in the data/tag arrays; bytes outside the aligned block are
unchanged. DC system operands are decoded as operation immediates, while MRS/MSR
system-register operands remain register metadata. Tag-check faults, memory
attributes and system traps are still part of the remaining memory/system work.

MOPS implements all 120 CPY/CPYF and SET/SETG prologue, main and epilogue IDs.
The implementation selects Arm's Option A, zero prologue/epilogue transfer sizes,
and byte-sized main blocks (16-byte blocks for SETG). Prologues clamp the count
to each family's architectural maximum, encode the direction/count parameters and
clear NZCV. Main stages perform the transfers; epilogues validate completion.
CPY selects the required overlap direction and forward copying for disjoint
ranges. CPYF always copies forward, including its sequential overwrite behavior
on overlaps. SET uses the source's low byte; SETG also writes each effective
pointer's allocation tag after the data granule, with ATA gating only the tag.
Ordering and unprivileged suffixes use the current flat sequential memory domain.
Overlapping register owners select the permitted undefined constraint. Invalid
Option A parameters return `MopsException`; SETG misalignment returns
`AlignmentFault`. Symbolic addresses, values, fill bytes and tags remain ASTs;
variable transfer counts and directions record the selected execution path.

`add_aarch64_memory_fault(address, size, access)` supplies explicit synchronous
read/write abort responses for a wrapping range in the flat memory image.
Ordinary instruction memory inputs and stores return `DataAbort` with the
faulting PC retained; `aarch64_data_abort()` reports the first faulting byte,
transfer size and read/write direction. Debugger data APIs can still inspect or
populate those ranges. Fault ranges survive engine reinitialization, and reset
or architecture selection clears them. Symbolic range membership records the
chosen path. This interface supplies an external memory response; MMU translation,
permission tables, syndromes and architectural exception entry remain open.
MOPS publishes its completed count on data abort so the main stage can resume.
SETG still attempts the current tag after a data abort and advances only complete
granules. Callback errors retain their ordinary API error behavior.
An aborting store-exclusive consumes its successful monitor check while retaining
the old status register. A failed monitor check selects Arm's permitted behavior
of returning failure without issuing a faulting data access.

SVE LDFF1B/H/W/D/SB/SH/SW and LDNF1B/H/W/D/SB/SH/SW support contiguous
arrangements; first-fault forms also handle gather addresses. LDFF1 raises a data
abort on the first active element and suppresses subsequent faults; LDNF1 suppresses
all data faults. A suppressed fault clears the entire corresponding FFR element
and every following element, including inactive ones. Existing FFR zeros also
affect result validity. The implementation selects Arm's permitted zero result
constraint from the first false FFR element onward, preserving earlier data and
FFR bits. Predicate, address, old FFR and data dependencies remain symbolic, and
memory data taint affects the result without tainting FFR. Ordinary SVE/SME
predication gates injected faults; preserving a masked store uses the old AST
without issuing a fictitious architectural read. Tests cover every contiguous
arrangement at VL128, VL384 and VL2048, gather/scaled offsets, inactive lanes,
first-element exceptions, suppressed faults, symbolic state and callback failures.

### Memory execution models

`ArmContext::new()` defaults to `Aarch64MemoryModel::El0`. Select a model with
`set_aarch64_memory_model` before constructing expressions; inspect it with
`aarch64_memory_model`. It is context execution configuration, not a register value:
architecture replacement and concrete-state transplantation preserve it, while
`reset()` restores EL0. Changing it does not rewrite existing expressions.

| Model | Byte order | SP alignment | Tag access / fault mode | Address controls |
| --- | --- | --- | --- | --- |
| `El0` (default) | SCTLR_EL1.E0E | SA0 | ATA0 / TCF0 | TCR_EL1.TBI0/TBI1 |
| `El1` | SCTLR_EL1.EE | SA | ATA / TCF | TCR_EL1.TBI0/TBI1 |
| `Flat` | Little-endian | No configurable checks | No allocation-tag checks | Unchanged image address |

EL0 and EL1 also apply SCTLR_EL1.A/nAA. Both consume concrete/symbolic control
registers through normal callbacks. The CPU's system-register cells have model
defaults; a caller can validate or replace them with trace observations.
These models select data-access controls, not complete exception levels: privilege
checks, address translation and memory attributes remain outside the implementation.

All three models use the same implemented instruction families and operand forms.
`Flat` supports MTE operations, DC zero/tag operations, tagged MOPS and the other
families supported by EL0/EL1. Ordinary transfers keep their original image addresses,
including pointer tags. Configurable alignment and allocation-tag checks are outside
its contract; instruction-specific requirements such as MTE granule alignment and
LS64's 64-byte alignment remain.

Implicit configuration dependencies in `Flat` use fixed Ferriton defaults, without
reading physical registers, invoking register-read callbacks, recording those
registers as instruction inputs, or importing their symbolic dependencies or taint:

| Implicit configuration | Flat value | Result |
| --- | --- | --- |
| SCTLR_EL1 / TCR_EL1 | 0 | Little-endian; no configurable checks, TBI, PAC enable or allocation-tag access |
| DCZID_EL0 / GMID_EL1 | BS=4 | 64-byte DC and grouped-tag transfer blocks |
| FPCR | 0 | Default rounding and floating-point controls |
| PAC keys, GCR_EL1, RGSR_EL1, ACCDATA_EL1 | 0 | Fixed default key, tag-generation and LS64 configuration |

MTE tag reads therefore produce zero tags and tag writes retain the existing
allocation tags under the default disabled ATA state. Their data writes still
execute, including DC ZVA/GZVA, STZG/STZ2G/STZGM, STGP and tagged MOPS. Default
configuration is an execution assumption, not a claim about an Arm CPU's reset state.
The selected memory model does not suppress live instruction state: NZCV condition
flags, cumulative FPSR flags, SVCR streaming transitions, vector lengths, predicates
and allocation-tag storage remain ordinary context state.

Explicit MRS/MSR instructions retain their normal live-register behavior and taint.
They do not change Flat's implicit configuration defaults. For example, MRS can
observe DCZID_EL0.BS=7 while Flat DC ZVA still clears a 64-byte block; a program
using the observed value for a 512-byte loop stride would leave bytes uncleared.
Likewise, MSR FPCR does not change the controls used by Flat floating-point operations.
Use EL0/EL1 when execution must follow recorded system configuration. Flat replay
requires the caller to validate access addresses, bytes and effects against the
fixed defaults; switching models does not rewrite expressions already constructed.

### Trace replay environment

`ferriton-analysis` uses EL0 with live controls, identified in saved artifacts as
`aarch64-virtual-el0-v2`. It no longer selects Flat's fixed implicit configuration.
System-register snapshots are optional: the bank defaults to zero except
`DCZID_EL0.BS` and `GMID_EL1.BS`, which default to 4. These are explicit Ferriton
model assumptions, not universal Arm reset values; Arm specifies UNKNOWN or
implementation-defined reset state for many registers. General-purpose, SIMD,
SVE and ZA data registers do not become observed inputs through these defaults.

MRS reads the bank and MSR updates it using the implemented transfer, PSTATE and
reserved-bit semantics. An MRS post-state can establish an unsnapshotted system
input before its first use. Counter observations can refresh on later reads;
replay does not read the host clock. Imported observations are retained as frozen
sources in explanations. Explicit snapshots, prior native writes and prior uses
remain constraints, so a contradictory observation still rejects native execution.
Counter classification uses instruction encodings, including self-synchronized
CNTPCTSS/CNTVCTSS views and physical/virtual timer countdowns. NZCV uses the
modeled flag state rather than importing an MRS result over it. PMU counter-enable,
interrupt-enable and overflow SET/CLR pairs, and AMU counter-enable pairs, share
one storage owner. MSR applies write-one-to-set or write-one-to-clear semantics
while retaining the previous state's symbolic and taint dependencies.
Encoded `sN_N_cN_cN_N` names have stable bank identities, share existing named
identities where available, and default to zero otherwise. Storage for an encoding
does not establish its architectural availability, privilege rules or side effects.

All addresses belong to a sparse virtual byte image whose untouched bytes are
zero, including addresses outside the ranges mentioned by the trace. Native stores
persist without `[W]` events, and loads can consume the image without `[R]` events.
An initial recorded read can seed bytes whose real initial contents were absent
from the trace header. Present events still constrain addresses, access directions,
coverage and byte values; partial events constrain their observed bytes. Failed
native stores invalidate their possible write ranges before recorded effects
are applied, including stores interrupted before reading their data. An unbounded
write invalidates the virtual image. Unknown external effects invalidate affected knowledge: those bytes
remain unknown until observed or overwritten and never silently revert to zero.

`DC ZVA` aligns its operand down to `4 << DCZID_EL0.BS` bytes and clears that
block without requiring write events. If its native memory semantics completed
and memory evidence was validated, an unrelated recorded register mismatch does
not discard the zero block: fallback retains the native stores and address guards,
then applies the recorded register effects as unknown sources. Unknown addresses,
unknown controls, invalid BS values, DZP prohibition or conflicting memory evidence
prevent that recovery. Supported sizes remain 16 bytes through
2 KB; GVA/GZVA retain their separate allocation-tag/data effects. Other decoded DC
clean/invalidate operations, IC and TLBI consume their register operands but do
not load, overwrite or erase data in the sequential image, which has no caches or
translation cache. Barriers and supported speculation/trace hints preserve this
image. WFE/WFI and timed variants continue along the recorded execution without
blocking the host; virtual interrupt delivery and timing are outside this model.

This environment removes missing-state/evidence requirements across implemented
AArch64 semantics. It is not a full-system Arm emulator: page-table translation
and AT results, arbitrary SYS/SYSL operation effects, exception entry/return,
privilege/feature traps and OS calls still require additional semantics or trace
boundaries. Unsupported effects remain explicit unknowns, never successful no-ops.
An unsupported AT invalidates PAR_EL1, including previously observed values;
opaque SYS/SYSL effects invalidate system defaults and memory knowledge.
Adding a bank cell alone does not implement such an instruction. Saved artifacts
using the old Flat model are incompatible with this runtime identity.

In the architectural models, SVE and SME memory forms apply the selected endian
control to each element's bytes and use
`TCR_EL1.TBI0/TBI1` to form the flat logical address. This preserves byte order
for whole-vector transfers. SP-based forms check the selected SA0/SA control before data
effects, including when predicates are inactive. `SCTLR_EL1.A` enforces element
alignment on active accesses; whole-register byte transfers stay byte-aligned.
LDFF1 reports a first-active alignment fault and suppresses later ones; LDNF1
suppresses them all. Symbolic alignment controls remain in data/FFR ASTs and
recorded fault paths, following Arm's `AlignmentEnforced` and `MemNF` pseudocode.
SME LD1Q/ST1Q handle horizontal/vertical 128-bit slices, including scaled
register offsets, zeroing/preserving predicates and symbolic byte order.
Synthetic lane addresses retain
their vector-index and tag-control ASTs through no-op read callbacks. An access
callback runs before the final address is checked against injected Data Abort
ranges; explicit analysis expression writes remain available for populating or
inspecting those ranges.

Ordinary scalar and Advanced SIMD single, pair, literal, unscaled and unprivileged
data transfers use the selected memory model's endian, address and alignment controls.
Pair transfers reverse bytes within each register independently, and SCTLR.A
checks their element alignment. Exclusive pairs check aggregate alignment.
Pre-index writeback keeps the logical pointer, including its tag, separately from
the flat access address. Post-index writeback retains its existing live-base
callback behavior. `LDRSW` literals read exactly four bytes before extending to
64 bits, excluding adjacent bytes from access faults, effects and taint.

Advanced SIMD LD1..LD4/ST1..ST4 structure and lane transfers retain symbolic
element addresses, endian selection and element alignment. LD1R..LD4R read each
source element once, then replicate it across the destination. Array mode with
`SymbolizeLoad`/`SymbolizeStore` preserves pointer and TBI dependencies; pointer
control taint follows `TaintThroughPointers`, and EE taint affects multibyte data.

Acquire/release, limited-ordering and exclusive accesses, and all LSE read/modify/
write handlers share these controls. The memory model selects FEAT_LSE2 with a
16-byte `MemSingleGranule`: unaligned atomic/exclusive accesses must fit in that
block, while SCTLR.A still enforces natural alignment. Acquire/release accesses
that cross a 16-byte block fault unless SCTLR.nAA is set. Failed store-exclusive
monitor checks select the permitted failure response without issuing an access.
Successful exclusive loads/stores use the flat address for monitor lookup.
CASP compares and replaces each register's element with symbolic byte order.
`LDRAA/LDRAB` apply the selected data-access controls around the authenticated address,
preserving their authenticated logical writeback snapshot.

When the selected `SCTLR_EL1.ATA0/ATA` and `TCF0/TCF` enable allocation-tag checks,
ordinary data, ordered,
exclusive and atomic accesses compare the logical pointer tag with the symbolic
allocation-tag array after TBI selection. Mismatches raise a synchronous
`DataAbort` before publishing a load/store effect; tag-array taint and symbolic
ATA/tag controls remain in the dependency and taint paths.

SME mode transitions follow Arm's state-reset rules: changing SM clears Z, P and
FFR and sets FPSR to 0x0800009f; enabling ZA clears ZA, while disabling ZA publishes
fresh symbolic arbitrary rows. Symbolic SM/ZA transitions record explicit path
conditions, and same-mode writes preserve live vector state. Direct debugger SVCR
writes retain the existing state-edit behavior. Feature enable traps and complete
exception behavior remain outstanding.

SMT export emits zero-filled array literals consistent with both native solver
backends. An optional external Z3 check proves symbolic tag-array stores against
an independent address/tag equation, finds a permitted stored-tag witness, and
rejects a changed tag with ATA clear. Run it where Python's `z3-solver` is installed:

```text
cargo test -p ferriton-arm-context-core allocation_tag_arrays_solve -- --ignored
```
MRS/MSR NZCV share the actual N/Z/C/V state. Immediate PSTATE writes cover
SPSel, PAN, UAO, DIT and DAIFSet/DAIFClr with their architectural bit positions.

Base pointer authentication implements PACGA, PACIA/PACIB/PACDA/PACDB and
their zero/implicit-modifier forms, AUT counterparts, XPACI/XPACD/XPACLRI,
authenticated branches/calls, and RETAA/RETAB. The implementation selects
architected QARMA5 and the EL1&0 translation regime. APGA/APIA/APIB/APDA/APDB
key registers, SCTLR_EL1 key enables, TCR_EL1 T0SZ/T1SZ and TBI/TBID controls
remain symbolic. The base address-size range is 25 through 48 bits; invalid
TxSZ uses Arm's FORCE constraint to clamp into that range. Signing distinguishes
the address-range selection bit from effective TBI when the two ranges differ.
Authentication failures produce the specified poisoned pointer bits, and stripping
uses the instruction/data tag controls independently of key enables. Calls snapshot
the modifier before publishing the link; authentication taint affects the target,
while the return address has no target/key dependency.
Encoded programs cover every base PAuth instruction family, symbolic keys,
symbolic addresses and controls, and taint. Twelve QARMA5 vectors and 24 address
layout/failure vectors were cross-checked against QEMU's
[independent PAuth implementation](https://github.com/qemu/qemu/blob/master/target/arm/tcg/pauth_helper.c).
PAuth2/FPAC, additional address regimes and architectural traps remain incomplete.
LDRAA/LDRAB authenticate the base with the data A/B key and a zero modifier,
then apply the signed scaled displacement before the eight-byte load. Writeback
uses the authenticated address snapshot; prepared base/destination overlaps select
Arm's WBSUPPRESS constraint. Memory-array mode retains the authenticated symbolic
load address, keys and controls. Tests include QEMU-derived signed pointers,
extreme offsets, SP/XZR, key failures, disabled keys, content/address taint and
callback ordering, data endianness and alignment. Full architectural translation
and exception entry remain outstanding.

The floating-point model selects FEAT_RPRES. With FPCR.AH set, single-precision
FRECPE and FRSQRTE use Arm's increased-precision index and twelve-bit result
tables in scalar, Advanced SIMD and SVE forms. AH remains a symbolic selector;
half/double estimates retain eight-bit precision. The root inequality uses a
wide bitvector to preserve the 2^39 boundary. Tests compare all 2,048 reciprocal
and 3,072 root indices against Arm's bounded integer algorithm.

Run focused scalable, floating-point and system checks with:

```text
cargo test -p ferriton-arm-context-core aarch64_sve
cargo test -p ferriton-arm-context-core aarch64_sme
cargo test -p ferriton-arm-context-core aarch64_fp
cargo test -p ferriton-arm-context-core aarch64_dot
cargo test -p ferriton-arm-context-core aarch64_complex
cargo test -p ferriton-arm-context-core aarch64_flags
cargo test -p ferriton-arm-context-core aarch64_mops
cargo test -p ferriton-arm-context-core aarch64_data_faults
cargo test -p ferriton-arm-context-core aarch64_crypto_ext
cargo test --workspace
```

## Remaining requirements for complete catalog support

All 1,288 Capstone IDs are identified, but not every encoding form has full
concrete, symbolic and taint execution. Remaining work includes:

- Remaining SVE/SVE2 arithmetic and floating-point approximation forms, memory
  variants, and further SME operation forms. Tests for one mnemonic do not
  establish every arrangement or encoding of that mnemonic.
- Further FP alternate-handling instruction overrides, exception-enable traps and the precise grouped
  FP16/BF16 semantics of every matrix operation.
- Exception levels, exception entry/return, system-control validation, address
  translation, architectural memory faults and external/system effects.
  LS64 enable checks and memory attributes are part of these remaining system
  requirements; external ST64BV/ST64BV0 responses use the device callback above.
- Allocation-tag translation and attributes, additional MTE control regimes, and pointer-authentication
  extensions beyond base QARMA5 in the EL1&0 regime, including PAuth2/FPAC,
  optional LVA/TTST address sizes, other PAC algorithms and EL2/EL3 traps.
  SVC immediate-only behavior is not complete architectural exception semantics.
- Complete SME enable checks, optional extension state and exception behavior.
- An encoding-level execution inventory and independent reference comparisons
  for every instruction form, beyond the current catalog and family tests.

These are implementation requirements. Replacing unsupported execution with
no-ops or host-concretized symbolic results would not satisfy them.
