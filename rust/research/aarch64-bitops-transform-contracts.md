# AArch64 scalar bit-transform contracts

Primary source is the pinned Triton checkout at
`rust/oracle-native/triton-pinned`, revision
`0ff0315021c416995e169334b25eb84f818caaeb`.
This document covers scalar W/X forms for F4a; SIMD REV64 is not included.

## Dispatch and observable order

Native IDs are ASR=15, CLS=39, CLZ=40, EXTR=73, LSL=200, LSR=201,
RBIT=240, REV16=242, REV32=243, REV64=244, REV=245 and ROR=246.
The enum is in `src/libtriton/includes/triton/aarch64Specifications.hpp:91`;
dispatch is in `src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp:277`,
`:300`, `:315`, `:362`, `:387` and `:389`.
REV64 and REV share `rev_s`, but that does not establish scalar decoding
for every ID or permit vector registers in the scalar capability.

Every handler reads its explicit sources in operand order, constructs its
AST, publishes the destination expression/physical write, then updates
destination taint, then calls `controlFlow_s`. No handler updates flags,
condition-taken or paths. `controlFlow_s` creates the next-address PC
expression with comment `Program Counter`, then untaints PC
(`aarch64Semantics.cpp:455`). A failing destination-write or simplification
callback therefore prevents later taint/PC work; a failing PC write occurs
after destination publication and taint. Operand aliases must preserve
read-before-write. Taint is queried after expression callbacks, rather
than snapshotted with the source AST.

## Exact algorithms and comments

| Handler and source | AST and destination-expression comment |
| --- | --- |
| ASR, `aarch64Semantics.cpp:1289` | Read src1 then src2; mask src2 with `bv(src2.bitSize - 1, src2.bitSize)`, then `bvashr(src1, masked)`. `ASR operation`. |
| LSL, `:4489` | Same mask, then `bvshl`. `LSL operation`. |
| LSR, `:4516` | Same mask, then `bvlshr`. `LSR operation`. |
| ROR, `:5230` | Read src1 then src2, pass them directly to the AST node-count overload `bvror(src1, src2)`. `ROR operation`. |
| EXTR, `:2331` | Obtain `lsb` by casting src3 immediate metadata to u32, read only src1 and src2 as ASTs, concatenate `[src1, src2]`, extract `[lsb + dst.bitSize - 1 : lsb]`. Src3 is not an immediate-read effect. `EXTR operation`. |
| CLS, `:1891` | `diff = xor(extract(N-1,1,src), extract(N-2,0,src))`; start `node=bv(N-1,N)` and for ascending `i=0..N-2`, replace with `ite(extract(i,i,diff)==bvtrue, bv(N-2-i,N), node)`. `CLS operation`. |
| CLZ, `:1921` | Source size must be 4 or 8 bytes. Start `node=bv(N,N)` and for ascending `i=0..N-1`, replace with `ite(extract(i,i,src)==bvtrue, bv(N-1-i,N), node)`. This matches the native explicitly nested tree, with the highest source bit outermost. `CLZ operation`. |
| RBIT, `:5073` | Concatenate one-bit extracts in ascending source-bit order `[bit0, bit1, ..., bitN-1]`. `RBIT operation`. |
| REV, `:5116` | Source size must be 4 or 8 bytes; concatenate bytes from least-significant source byte to most-significant source byte. `REV operation`. |
| REV16, `:5156` | Source size must be 4 or 8 bytes; preserve halfword order and swap bytes inside each. For X: extract bytes `[6,7,4,5,2,3,0,1]`, highest result byte first. `REV16 operation`. |
| REV32, `:5197` | Concatenate source bytes `[4,5,6,7,0,1,2,3]`, highest result byte first. Source must be 64 bits for all eight extracts to succeed. `REV32 operation`. |

ASR/LSL/LSR/ROR taint is the OR of src1 and src2 taint; EXTR includes
src3 too even though its AST is never read; unary transforms use
`taintAssignment(dst, src)`. Immediate taint is false under current taint
services. Preserve the count-operand width in the mask; substituting the
destination width happens to work on valid decoded forms but changes
prepared metadata behavior.

## Existing Rust helpers and rotation traps

All necessary AST operators already exist; no dependency or bespoke
concrete evaluator is needed. `AstContext::binary` supports And, Xor,
Shl, Lshr and Ashr (`rust/ast-foundation-unit/src/port.rs:5712`), and
`concat_many`, `extract`, `equal` and `ite` supply the other transforms.

Use `AstContext::bvror_node` (`port.rs:5829`) for ROR. Native
`src/libtriton/ast/astContext.cpp:443` concretizes the rotation-count AST
to an integer when SYMBOLIZE_INDEX_ROTATION is disabled. When enabled,
it constructs `(src >> smod(count,N)) | (src << (N-smod(count,N)))`.
The existing Rust helper already preserves this mode, signed-modulo
choice and MSVC nested-factory order (`port.rs:5851`). Calling the u32
overload or always masking the count would lose symbolic-count behavior
and change the AST. Constant folding also belongs to the existing AST
factory; do not reconstruct its policy in the handler.

Native shift nodes reject mismatched widths (`src/libtriton/ast/ast.cpp:598`,
`:684`, `:1367`). Rotation-node initialization/evaluation is at `ast.cpp:1120`.
Use existing factories to retain their large-count and error behavior.

## Prepared operands, callbacks and acceptance cases

The native implementations index operand vectors directly and use
unchecked kind getters. The current Rust execution boundary already rejects
unsupported/malformed prepared operands before common pre-IR. Extend that
boundary to require scalar W/X matching widths, three operands for shifts,
four for EXTR with an in-range immediate index, two for unary transforms,
and 64-bit sources for REV32. Do not turn out-of-range metadata into a
successful modulo operation. Safe checked operand access must also survive
callbacks that shrink the live operand vector. This is a Rust safety
boundary, not a native fault-equivalence claim for malformed C++ inputs.

Characterize W and X forms, immediate and variable shifts, count values
0/1/N-1/N/N+1/255/all-ones, sign-bit inputs, zero/all-ones, source/destination
aliases, and EXTR offsets 0 and N-1. Exercise symbolic and tainted source
and count registers, rotation-symbolization and AST-optimization modes,
callbacks failing each publication stage and returning replacement roots,
and complete load/mix/transform/store or branch workloads. Unary count
tests need zero, all-ones, highest/lowest bit and adjacent sign changes.
Retain complete AST/hash/effect observations; equal concrete answers do
not establish equivalent symbolic behavior.
