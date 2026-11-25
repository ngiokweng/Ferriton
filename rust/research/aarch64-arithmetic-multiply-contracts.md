# AArch64 multiplication contracts for F4b

Primary reference: pinned Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb`, under
`rust/oracle-native/triton-pinned`. The source locations below refer to that
local tree. These are source-derived requirements, not measured equivalence
or a claim of exhaustive ISA coverage.

## Handlers and ASTs

All locations in this table are in
`src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`. Let `a`, `b`, `c`
denote ASTs read from operand indexes 1, 2, 3 in that order; operand 0 is
the destination. `sx(n,x)` and `zx(n,x)` add `n` bits, rather than setting
the final width. Every expression comment is the exact mnemonic followed
by ` operation`.

| Handler | Native ID | Source line | Operand count | Exact destination AST |
| --- | --- | --- | --- | --- |
| MADD | 202 | 4543 | 4 | `bvadd(c, bvmul(a,b))` |
| MNEG | 455 | 4568 | 3 | `bvneg(bvmul(a,b))` |
| MSUB | 211 | 4843 | 4 | `bvsub(c, bvmul(a,b))` |
| MUL | 212 | 4868 | 3 | `bvmul(a,b)` |
| SMADDL | 286 | 5377 | 4 | `bvadd(c, bvmul(sx(32,a),sx(32,b)))` |
| SMNEGL | 457 | 5408 | 3 | `bvneg(bvmul(sx(32,a),sx(32,b)))` |
| SMSUBL | 299 | 5436 | 4 | `bvsub(c, bvmul(sx(32,a),sx(32,b)))` |
| SMULH | 300 | 5467 | 3 | `extract(127,64,bvmul(sx(64,a),sx(64,b)))` |
| SMULL | 302 | 5497 | 3 | `bvmul(sx(32,a),sx(32,b))` |
| UMADDL | 404 | 6558 | 4 | `bvadd(c, bvmul(zx(32,a),zx(32,b)))` |
| UMNEGL | 456 | 6610 | 3 | `bvneg(bvmul(zx(32,a),zx(32,b)))` |
| UMSUBL | 416 | 6638 | 4 | `bvsub(c, bvmul(zx(32,a),zx(32,b)))` |
| UMULH | 417 | 6669 | 3 | `extract(127,64,bvmul(zx(64,a),zx(64,b)))` |
| UMULL | 419 | 6699 | 3 | `bvmul(zx(32,a),zx(32,b))` |

IDs come from the sequential `instruction_e` enum in
`src/libtriton/includes/triton/aarch64Specifications.hpp:90`; relevant
entries are at lines 293, 302-303, 377, 390-393, 495, 507-510 and 548-550.
Dispatch is explicit at semantics lines 364-374, 398-402 and 438-443.
SIMD SMULL2/UMULL2 are separate IDs and are outside this scalar contract.

## Observable stage order

Each handler performs these stages without flag updates or path pushes:

1. Obtain source ASTs using `getOperandAst(inst, src)` in operand-index
   order. Three-input handlers read the accumulator after both factors.
2. Build exactly the nested AST in the table. In particular the accumulator
   is the **left** argument of add/sub, even for commutative addition.
3. Call `createSymbolicExpression(inst,node,dst,"<MNEMONIC> operation")`.
4. Query current source taint, OR it across the actual source operands,
   call `setTaint(dst,...)`, and assign the returned boolean to the actual
   expression returned by the expression factory.
5. Call `controlFlow_s(inst)`.

This sequence is visible directly in each handler above. Do not snapshot
taint before expression publication: simplification or concrete-write
callbacks can mutate sources, including aliases of the destination.
`createSymbolicExpression` dispatches register writes at
`engines/symbolic/symbolicEngine.cpp:968`; register publication creates the
parent-shaped expression, assigns it, records the written-register effect,
then attaches returned expressions at lines 1116-1126. Parent assignment
publishes the symbolic register before synchronizing concrete state at
lines 1146-1170. A callback error can therefore preserve a partial write
and skip later taint/PC stages. Reuse the existing live expression factory
to retain these semantics.

`controlFlow_s` at semantics lines 455-467 creates the canonical PC-width
constant `inst.getNextAddress()`, publishes a register expression with
comment `Program Counter`, then clears PC taint. It does not consult the
arithmetic result and does not push a path. Shared dispatcher PC advancement
must run once, after destination taint. None of these handlers writes NZCV.

Taint assignment is parent-register based; `setTaint` and
`setTaintRegister` are at `engines/taint/taintEngine.cpp:133-168`.
The returned flag is attached to the returned expression even when
destination zero-register mutability prevents physical publication.
Register AST reads record native read effects through
`engines/symbolic/symbolicEngine.cpp:960-963`.

## Scalar widths and aliases

Ordinary MADD/MSUB/MUL/MNEG take uniform W or X operands. Long signed and
unsigned forms take W factors and an X destination; an explicit
accumulator is X. High forms take X factors and destination. The native
handler's extension counts are literal constants (32 for long, 64 for
high), so deriving all widths from the destination is insufficient.

Decoded MUL/MNEG and SMULL/SMNEGL/UMULL/UMNEGL have their own native IDs,
shorter operand lists, AST shapes and comment strings. Preserve those
identities rather than forcing a four-operand MADD/MSUB shape with a
synthetic zero operand. Capstone-to-Triton ID mappings are explicit in
`arch/arm/aarch64/aarch64Specifications.cpp:1148-1149`, 1184-1189,
1492-1493, 1544-1557, 1970-1971, 2018-2031 and 2178-2187.
The decoder records the mapped type at `aarch64Cpu.cpp:405` and populates
actual register operands, shifts/extensions and vector metadata at
lines 513-537. Its MOV-specific adjustment at lines 407-417 is unrelated
to these arithmetic aliases.

## Characterization traps

Record both W/X widths, destination/source/accumulator overlap, zero
registers, zero/all-one operands, signed minimum/maximum, the top factor
bit set, and high products where low and high halves differ. Long signed
versus unsigned factors need cases such as `0xffffffff * 1` and
`0x80000000 * 0xffffffff`; high products need negative X values. Include
load/compute/store workloads and multi-instruction accumulation so that
source read order, W-parent clearing and state dependencies are observed.

The retained scenario inputs use two initially equal factors for x0/x1,
so explicitly materialize unequal factors in some input-only bytecode
programs. Retain all source AST/effect payloads, callback errors and
replacement roots; matching only concrete final integers is insufficient.
No floating-point tolerance, known-difference exception or flag semantics
change is required by these handlers.
