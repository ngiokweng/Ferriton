# Native ARM32 packet memory contracts

Pinned source: `oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Semantics.cpp`,
revision `0ff0315021c416995e169334b25eb84f818caaeb`. F4j uses the existing
live instruction, conditional AST, expression, taint and CPU memory services.
No new production dependency or hardware atomic model is needed.

- LDRB/LDRH zero-extend; LDRSB/LDRSH sign-extend before reading the old
  destination and building the conditional ITE. Destination publication precedes
  the separate condition/taint observation and optional live-base writeback.
  Both signed handlers use `LDRB` in their pre-index writeback comment.
- STRB/STRH extract the low 8/16 bits before conditional old-memory reads.
  False predicates still publish an ITE memory expression and writeback ITE.
  Memory reads and writes retain their normal callback and partial-failure order.
- LDRD reads memory word 0, old register 0, memory word 1, old register 1;
  it builds both ITEs and publishes both registers before spreading either taint.
  The second execution-state update receives old register 0 in the native code.
  Pair accesses use fixed-address temporary MemoryAccess objects without the
  decoded base's LEA. Base memory taint is ORed with each transfer's taint.
- STRD reads and publishes each word in sequence. Post-index register offsets
  contribute their taint to base writeback; load writeback only uses base taint.
  STRH also accepts a post-index register and includes its taint in base writeback.
  Base reads occur after transfer publication and can see callback updates.
- LDREX sets the existing byte-tag monitor after expression/taint publication,
  even when its ARM condition is false. STREX observes the tag before the
  old-status read, observes it again afterwards, publishes status then memory,
  spreads source taint to memory even on failure, clears the tag unconditionally,
  then advances PC. Its status expression receives no separate spreadTaint call.

The initial immutable corpus contains 140 programs and 8,120 structured requests
plus 211 generated invalid inputs, recorded and repeated before dispatch wiring.
Native-only supplemental batches add 720 requests for STRH register post-index
forms before that route is enabled. A recovered setup attempt left three duplicate
input aliases; all six additional entries and every recorded expected byte are
retained, with their procedural receipts and immutable prefix snapshots.
Six complete caller programs finish on all six public routes. Thirteen hook
configurations cover reads, writes, simplification, reentry, predicate changes,
replacement roots, memory failures, memory mutation and live-base mutation.
Independent native-only models cover packet/pair/exclusive and post-index results; public
Rust tests additionally check every byte value's signed/unsigned extension.

Finite decoded forms establish this boundary. LDM/STM/STMIB/PUSH/POP, ADR,
TBB/TBH, PKHBT/PKHTB, SMLABB/SMLABT/SMLATB/SMLATT and UMAAL remain unported.
Other exclusive widths and general hardware atomicity
are outside the pinned source contract. Arbitrary prepared-operand mutation is
not covered; malformed shapes keep existing migration-domain diagnostics.
