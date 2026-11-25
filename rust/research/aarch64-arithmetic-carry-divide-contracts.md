# AArch64 carry arithmetic and division contracts

Research for F4b against pinned Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb`. This is source research,
not differential validation. The instruction domain is scalar W/X registers;
SIMD, arbitrary malformed prepared operands and newly invented error behavior
are outside this research claim.

## Primary sources

- `oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`:
  dispatch at 272, 378-379, 394, 397 and 437; ADC at 1143-1174,
  NGC/NGCS at 4942-4972, SBC at 5253-5284, SDIV at 5350-5376,
  UDIV at 6531-6557. Flag helpers are at 742-760 (N), 789-815 (Z),
  853-884 (addition C), 888-920 (subtraction C), 1009-1035
  (addition V), and 1039-1065 (subtraction V). Common PC publication
  is at 455-465.
- `oracle-native/triton-pinned/src/libtriton/includes/triton/aarch64Specifications.hpp`:
  enum starts at 90; entries ADC at 93, SBC at 355, SDIV at 358,
  UDIV at 492, NGC at 557 and NGCS at 584. Their numeric IDs are
  respectively **2, 264, 267, 401, 464, 491**.
- `oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Specifications.cpp`:
  325-332 maps ADC/ADCS to ADC; 1398-1405 maps SBC/SBCS to SBC.
  Flag-setting is decoded metadata, not another arithmetic handler.
- `oracle-native/triton-pinned/src/libtriton/ast/ast.cpp`: signed division
  evaluation at 1178-1220; unsigned division evaluation at 1727-1760.
- `oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp`:
  operand dispatch at 689-697; register-expression factory at 1116-1125;
  register assignment at 1144-1169.
- Existing Rust: `arm-context-core/src/execution.rs`, live readers at
  318-360, expression factory at 363-381, arithmetic at 463-523,
  exact native flag construction at 525-621, flag publication at 624-638,
  PC publication at 295-304. `numeric-unit/src/port.rs:197-209` already
  implements the native bitvector division evaluation rules. The plain
  `numeric-core` crate compiles this same source via its Cargo manifest.

## AST and read order

Use the exact nesting below, where `a` and `b` are decorated source operand
ASTs, `c` is the one-bit C-register AST, and `W` is destination width.
Every carry read is an instruction register-read effect. It must use the
live register reader, not a callback-free concrete value lookup.

| Handler | Read order | Destination AST | Expression comment |
| --- | --- | --- | --- |
| ADC/ADCS | source 1, source 2, C | `bvadd(bvadd(a,b),zx(W-1,c))` | `ADC(S) operation` |
| SBC/SBCS | source 1, source 2, C | `bvadd(bvadd(a,bvnot(b)),zx(W-1,c))` | `SBC(S) operation` |
| NGC/NGCS | source, C | `bvadd(bvnot(b),zx(W-1,c))` | `NGC(S) operation` |
| SDIV | dividend, divisor | `ite(equal(b,bv(0,W)),bv(0,W),bvsdiv(a,b))` | `SDIV operation` |
| UDIV | dividend, divisor | `ite(equal(b,bv(0,W)),bv(0,W),bvudiv(a,b))` | `UDIV operation` |

NGC additionally constructs a zero-width-matched `a` for flag formulas;
it does **not** read a zero-register operand or record an immediate zero
read. SBC and NGC deliberately use addition/complement ASTs. Replacing
them with subtraction preserves some integers but changes the observed AST.

## Flags and parent expressions

ADC, SBC and NGC update flags only if `inst.isUpdateFlag()` is true.
Each publishes **C, N, V, Z**, in this order, after destination-expression
creation and destination taint. All four flags take the actual expression
returned by the factory as parent. This matters when simplification replaces
the expression root, including a W-register parent extension or callback
replacement. Rebuild each flag after preceding publication callbacks finish.

Let `r = extract(high,low,reference(parent))` and `msb` select bit `W-1`.
The native formulas are:

- ADC C: `msb((a & b) ^ (((a ^ b) ^ r) & (a ^ b)))`.
- SBC/NGC C: `msb((a ^ (b ^ r)) ^ ((a ^ r) & (a ^ b))) ^ bv(1,1)`.
- N: `extract(high,high,reference(parent))`.
- ADC V: `msb((a ^ ~b) & (a ^ r))`.
- SBC/NGC V: `msb((a ^ b) & (a ^ r))`.
- Z: `ite(equal(r,bv(0,W)),bv(1,1),bv(0,1))`.

Carry-in is incorporated through `r`; do not fold carry-in into `b` in
these formulas. SBC passes **src1**, rather than dst, as the flag helper's
width/high/low operand. They agree for decoded scalar W/X forms, but a
prepared metadata mutation could distinguish them. ADC and NGC pass dst.
Existing `arithmetic_flags` has precisely these formulas and publication
order and can be reused with this operand-selection rule.

Each flag's expression comment is respectively `Carry flag`, `Negative flag`,
`Overflow flag`, `Zero flag`. Each flag's taint is set from the parent's
current `isTainted` after that flag is published. Division never updates flags.

## Division edge cases

The instruction-level ITE returns **zero** on divisor zero. It must remain
in the AST even though the underlying bitvector operation can evaluate zero
divisors safely. Native bare UDIV by zero evaluates all ones; bare SDIV by
zero evaluates one for a negative dividend and all ones otherwise. Removing
the ITE is therefore a behavior change, both concrete and symbolic.

Signed nonzero division truncates toward zero. At W=32/64, signed minimum
divided by negative one wraps to the same minimum bit pattern; it does not
trap or return a Rust error. The native signed intermediate has 512 bits
and masks back to W, and the existing arbitrary-precision Rust numeric
implementation uses signed division followed by wrapping. Use those AST
operations rather than native Rust signed `/`, which can panic here.

## Taint, callbacks and partial progress

Every handler creates the destination expression **before** querying source
taint and setting destination taint. ADC/SBC union both sources and C;
NGC unions its one source and C; division unions both sources. Therefore
source/destination aliasing, nested execution and callbacks that change
taint must observe the post-publication live state. Do not cache taint
before input reads or before the expression factory.

The native register factory inserts a subregister node into its parent,
creates the expression, assigns the symbolic register, synchronizes its
concrete value (including register-write callbacks), records the instruction
write effect and returns its added expressions. Preserve this order using
the existing live factory. A failure in an input read stops subsequent
reads; a destination publication failure prevents taint/flag/PC stages;
a flag publication failure retains completed destination and earlier flag
changes, and prevents later flags and PC. These are retained partial states,
not transactions to roll back.

After successful destination/taint/optional-flags stages, the ordinary
control-flow helper publishes constant `inst.getNextAddress()` to the
parent PC register with comment `Program Counter`, then untaints PC.
No path constraint is introduced by these arithmetic instructions.
Reuse shared dispatch's `execution_pc` exactly once and common pre/post IR.

## Suggested characterization

Cover W/X, S/non-S aliases, C=0/1, carry-only symbolization and taint,
destination aliases and zero destination, result wraparound and signed
overflow boundaries, signed minimum/-1, positive/negative division and
zero divisors, block/prepared/scoped entry points, symbolized and tainted
modes, simplification replacements, and errors at source reads, destination,
each flag and PC. Include carry chains and quotient/remainder workloads so
handlers are exercised with their existing callers and stores.
