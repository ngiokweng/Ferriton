# Native AArch64 SIMD contracts

Ground truth is `oracle-native/triton-pinned` revision
`0ff0315021c416995e169334b25eb84f818caaeb` and its retained Python 3.14 build.
Source file below is `src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`.
The frozen input/decoder inventory is `aarch64-simd-fixtures/inventory.json`.

- Dispatch at 269-452 has eight remaining dedicated handlers: FMOV 124,
  LD3R 155, LD3 156, LD4 157, LD4R 158, MOVI 205, UMOV 415 and XTN 449.
  REV64 244 uses the same handler as scalar REV. Instruction enums alone do
  not imply dispatch; LD1/LD2, DUP, floating arithmetic, XTN2 and most NEON
  instruction families remain unsupported by the pinned source itself.
- FMOV (2355-2370) copies the source bitvector and assigns source taint.
  The decoder converts FP immediates into IEEE bits (`aarch64Cpu.cpp:552`).
  MOV (4591-4616) extracts low destination bits only when source is wider.
  Decorated source lane reads and destination parent construction remain
  the existing symbolic-engine rules; no hardware lane insertion is added.
- MOVI (4619-4718) reads its decorated immediate first, validates VAS, then
  concatenates low 8/16/32/64-bit slices for each lane. LSL uses the existing
  immediate AST decorator; the pinned decoder drops MSL metadata, leaving
  the bare immediate. A decoded
  scalar `movi d2` has invalid VAS and throws after linking the immediate.
- UMOV (6588-6609) zero extends its decorated lane by destination bits minus
  VAS size. Its source uses the overload **without** Instruction: callbacks
  run but no register read effect is linked. The expression comment is empty.
  Some S/D encodings decode as MOV and must retain MOV's distinct effects.
- XTN (6767-6802) supports source VAS 8H/4S/2D, keeps each source lane's low
  half with nested two-argument concats, then zero extends by 64 bits. Other
  VAS returns FAULT_UD before reading or advancing PC. The shared owner fault
  latch still follows F4h callback reentry rules.
- LD3/LD3R/LD4/LD4R (2379-3375) capture the pre-IR initialized memory address.
  For each lane they read all channels, then sample each channel's memory
  taint. Replicate forms repeat the actual memory read on every lane, retaining
  callbacks and AST changes. Each access is a fresh undecorated MemoryAccess;
  load effects are retained without an implicit base read. Reverse per-channel
  input order for the concat. Construct all nodes, publish every destination,
  then set only expression taint. Register-taint engine state is unchanged.
  Short arrangements zero extend through the existing parent factory.
- Structure post-index reads the **live** base after vector publications.
  Register offsets are input-linked; implicit immediate offsets are not.
  Writeback expression taint is the current base OR current offset state;
  base taint engine state is unchanged. Comments are `<OP> operation - Post
  Index`. LD3/LD4 lane forms throw Invalid VAS; full arrangements support
  16B/8B/8H/4H/4S/2S/2D, replicate forms additionally support 1D.
- Shared ADD/SUB/MUL/NEG/SMULL/UMULL, logical and bit-transform source handlers execute
  over the packed operand, without per-lane arithmetic. Preserve cross-lane
  carry, full 128-bit writes for most short arrangements and exact AST shape.
  Only AND/EOR/ORR explicitly extract bits 63:0 for eight-byte VAS (1265,
  2315, 5015). BIC/ORN/MVN and packed MOV retain their source behavior.
  RBIT reverses all 128 bits; CLS counts the packed vector's leading sign
  bits. REV32 builds a 64-bit result even for a vector. CLZ/REV16/REV64 read
  the source, then throw Invalid operand size for 128-bit register operands.
- SMULL and UMULL (5497/6699) extend each input by a fixed 32 bits, multiply
  the resulting packed vectors and publish through the common destination
  factory. They do not widen per lane. Source lane-selector forms of MUL,
  SMULL and UMULL can produce unequal AST widths and return the native
  `BvmulNode::init(): Must take two nodes of same size.` error after reads.
  A second native-only supplemental recording preserves every earlier
  program and expected observation while covering these forms and scalar D
  ADD/SUB/NEG before their additional dispatch routes are wired.

Native intentional errors, six public routes, eight execution modes, thirteen
hook configurations, memory read mutation/failure and nested execution are
recorded before dispatch wiring. The characterization adapter catches native
errors into its observation, preserving partial concrete/symbolic state and
effects. Exact matching covers these finite bytecodes and requests, not all
possible prepared metadata mutations or a hardware NEON conformance suite.
