# AArch64 integer data-flow contracts

Primary-source research for F1 (2026-11-25), not a completed-port claim.
All C++ paths below are under `rust/oracle-native/triton-pinned/`.
The local pinned source, including its existing MOV decoder corrections,
is the oracle; do not replace its semantics with architectural intent.

## Source map and shared ordering

`src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp` supplies:

| Behavior | Starting line |
| --- | ---: |
| Dispatch | 273 |
| Sequential PC | 455 |
| N/Z flags | 743 / 789 |
| Add/sub carry | 853 / 888 |
| Add/sub overflow | 1009 / 1039 |
| ADD | 1176 |
| CMN/CMP aliases | 2053 / 2081 |
| LDR | 3690 |
| MOV | 4591 |
| MOVK/MOVN/MOVZ | 4704 / 4768 / 4789 |
| NEG/NEGS aliases | 4912 |
| STR | 5771 |
| SUB | 6255 |

`src/libtriton/arch/irBuilder.cpp:65-110` initializes each memory
operand's LEA before pre-IR clears old expression/effect lists, dispatches
by the active Context architecture, then runs post-IR. An exception skips
later stages and preserves earlier effects. Its block overload at
`:113-130` executes instructions in order, returns the first nonzero
fault, and checks an instruction's control-flow flag *after* successful
semantics; a control-flow instruction followed by another throws
`IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction.`

`src/libtriton/context/context.cpp:602-627` decodes an entire BasicBlock
before IR processing; prepared-semantics entry points skip decoding.
These entry differences are observable on late decode errors.

The sequential-PC helper creates a canonical-width next-address constant,
creates the register expression with comment `Program Counter`, then
untaints PC and the expression returned by the factory. It does not push
a path constraint. Every F1 handler calls it last.

## Moves and arithmetic

MOV reads the decorated source AST. If its width exceeds the destination,
extract the low destination width (`:4599-4607`); then create destination
expression `MOV operation`, apply taint assignment, and update PC. This
handles sign-extended immediate aliases and vector-lane sources according
to the actual native operand decoration.

MOVZ uses the decorated immediate AST directly and comment `MOVZ operation`.
MOVN complements that decorated AST and uses `MOVN operation`. Both apply
taint assignment and update PC. MOVK first reads the old destination AST,
then the decorated immediate. Its raw immediate shift selects which 16-bit
piece to replace using extract/concat in high-to-low order:

- 0: old `[high:16]`, immediate `[15:0]`.
- 16: old `[high:32]` only for 64-bit destinations, immediate `[31:16]`,
  old `[15:0]`.
- 32: old `[high:48]`, immediate `[47:32]`, old `[31:0]`.
- 48: immediate `[63:48]`, old `[47:0]`.

The immediate AST is already shifted. Other positions throw
`AArch64Semantics::movk_s(): Invalid pos (hw field) encoding.` after both
reads but before expression creation. MOVK's comment is `MOVK operation`;
it applies taint union, preserving previous destination taint, then PC.
Do not replace this tree with a numeric mask when matching observable ASTs.

ADD/SUB read src1 then src2, create bvadd/bvsub, create destination
expression `ADD(S) operation` / `SUB(S) operation`, set destination and
returned expression taint to src1 OR src2 taint, then, if updateFlag is
true, create flags in **C, N, V, Z** order, finally PC. Reads and writes
must use the existing operand/symbolic factories so decoration, callback
order, W/X insertion and instruction effects remain native-shaped.

For an expression `e`, let `r = extract(dst.high, dst.low, reference(e))`
and `msb` extract bit `dst.bit_size - 1`. Flag ASTs are:

- C(add): `msb((a & b) ^ (((a ^ b) ^ r) & (a ^ b)))`.
- C(sub): `msb((a ^ (b ^ r)) ^ ((a ^ r) & (a ^ b))) ^ bv1(1)`.
- N: `extract(dst.high, dst.high, reference(e))`.
- V(add): `msb((a ^ ~b) & (a ^ r))`.
- V(sub): `msb((a ^ b) & (a ^ r))`.
- Z: `ite(equal(r, bv(0, dst.bit_size)), bv1(1), bv1(0))`.

Preserve expression-reference tree shape and factory order; each flag is
created through the symbolic factory with `Carry flag`, `Negative flag`,
`Overflow flag`, `Zero flag`, then tainted from the *returned parent
expression's* current taint. Parent callbacks can change that tail.

Capstone aliases need coherent coverage: CMN/CMP have two operands and
create **volatile** `CMN operation` / `CMP operation` expressions; they
do not write a dummy zero register. They always update C,N,V,Z using src1
width, then PC. NEG/NEGS read a zero constant then src, subtract, create
`NEG(S) operation`, apply taint assignment, update flags according to
updateFlag, then PC. Treating every ADD/SUB encoding as three operands
misses these legal aliases.

## Memory operations

LDR's two-operand immediate form replaces its source operand in place with
`MemoryAccess(immediate.value, destination.size)` for literal loads.
Then read that source AST, create `LDR operation - LOAD access`, apply
taint assignment, perform any base writeback, then PC. The changed operand
must remain visible even on a later failure.

STR reads the source register AST, creates
`STR operation - STORE access` at the memory destination, applies taint
assignment, performs base writeback, then PC. Memory expression creation
must retain the existing byte-expression ordering and physical-store
callback behavior; no direct concrete-store shortcut is equivalent.

For either handler, a third operand means post-index: read the live base
AST **after** load/store, then the immediate AST; compute
`base + sx(base.width - immediate.width, immediate)` and create
`LDR operation - Base register computation` or the STR equivalent. A
two-operand writeback form uses the memory operand's retained LEA AST.
Writeback expression taint is queried from the base after its factory,
without separately setting base taint. Thus a load into the base register
can affect the subsequent post-index computation. Do not precompute the
base update before performing the access.

Decoded LDUR/STUR are distinct native handlers, not aliases sharing the
LDR/STR ID. If included, their simple load/store bodies have different
comments (`LDUR operation`, `STUR operation`) and no writeback. The F1
instruction inventory must state this explicitly.

## Decoder and implementation reuse

`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:408-426` restores MOVN/MOVZ
IDs when Capstone's ID is MOV but its mnemonic is movn/movz, then carries
writeback/update_flags metadata. At `:438-447`, immediate operands after
memory use qword width so post-index offsets are not truncated to the
access width. Register shifts/extensions and memory index properties are
set at `:472-535`. Existing Rust decoder corrections are in
`rust/aarch64-unit/src/port.rs:1088-1090`.

Reusable Rust implementation APIs are in `rust/arm-context-core/src/lib.rs`:
`operand_ast`, `register_ast`, `immediate_ast`, `memory_ast`,
`create_expression`, `create_register_expression`,
`create_memory_expression`, `create_volatile_expression`,
`set_register_taint`, `set_memory_taint`, and existing NOP pre/post-IR.
`TaintEngine::taint_assignment`, `taint_union`, `set_taint`, `is_tainted`
already exist in `rust/ast-foundation-unit/src/port.rs`; propagation takes
the live SymbolicRegistry so memory expression taint stays synchronized.
`AstContext::binary/unary/reference/extract/concat_many/ite/equal/sx`
cover all required trees.

The main missing orchestration is live-instruction operand reads that
publish effects without holding an Instruction RefCell borrow across
callbacks. Existing `*_ast_for_instruction` methods take `&mut Instruction`;
use staged handle edits for execution, preserving load publication before
implicit base/index reads and any completed effects on error. No whole
Instruction clone or alternate evaluator is needed. This research does
not change production or recordings and runs no full regression.
