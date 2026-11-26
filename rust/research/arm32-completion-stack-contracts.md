# Native ARM32 completion: stack, multiple transfers and table control flow

Pinned primary source: Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb`, under
`rust/oracle-native/triton-pinned/src/libtriton/`.
The line references below use `arch/arm/arm32/arm32Semantics.cpp` unless
another source file is named. These are implementation contracts, including
native quirks, rather than an ARM hardware specification.

## Common services and publication rules

- `buildConditionalSemantics`, lines 250-267, reads the condition before the
  old destination. It masks bit zero for a PC destination before building
  `ite(condition, value, old)`. A false condition still publishes the ITE.
- `getArm32SourceOperandAst`, lines 348-377, first calls normal operand-AST
  reading, including callbacks and read effects. For a register PC it then
  substitutes the literal instruction address plus 4 in Thumb, plus 8 in ARM,
  retaining any register shift decoration. Despite the alignment statement
  in its comment, its code does **not** align that PC literal.
- `updateExecutionState` and `exchangeInstructionSet`, lines 270-300, set
  Thumb from bit zero of a loaded PC's **unmasked** node. A masked PC write
  followed by this call therefore needs both nodes retained.
- The no-destination `controlFlow_s`, lines 430-442, publishes a fresh
  next-address register expression with comment `Program Counter`, then clears
  physical/expression PC taint. It does not read the old PC.
- Existing Rust `arm32_condition`, `arm32_source_at`, `arm32_clear_issb`,
  `arm32_spread`, `expression_live`, `input_live` and `execution_pc` provide
  these services. The multi-load/POP PC special case must **not** call
  `arm32_finish`: native skips the final PC expression completely.

## ADR (ID 3)

Source: lines 1110-1141.

1. Read explicit source with the ARM32 source wrapper.
2. Read an implicit parent-PC operand with the same wrapper.
3. Build `bvadd(source, pc)` in this operand order, then the normal
   conditional destination ITE, including old-destination read.
4. Publish `ADR operation`.
5. Read the condition again, then spread source-taint OR PC-taint to the
   destination using the existing conditional spread service.
6. Always publish generic next-PC; there is no execution-state update.

The native comment says ADR handles only the Thumb form; ARM ADR aliases
decode to ADD with explicit PC and are already handled. Keystone/native
decoder probes at address `0x4002` establish:

| Input assembly | Bytes | Native decoded form |
| --- | --- | --- |
| ARM `adr r2, #8` | `08208fe2` | ADD (2), `[r2, pc, imm32(8)]` |
| Thumb `adr r2, #8` | `02a2` | ADR (3), `[r2, imm32(8)]` |
| Thumb `adr.w r2, #8` | `aff6fc72` | SUB (215), `[r2, pc, imm32(0xffc)]` |

Thus the narrow ADR at `0x4002` uses PC `0x4006`, not an aligned `0x4004`.
These probes use the retained CPython 3.14.6 native module and Keystone from
`target/f4f-tools`; they describe the decoded inputs, not a recording waiver.

## LDM (ID 59)

Source: lines 1838-1921.

The decoded operands are `[base, destination0, destination1, ...]`, all
32-bit registers. Read `baseNode` once with plain `getOperandAst`, then read
the condition once. Each destination, in list order:

1. Reevaluate the captured base AST and use a temporary fixed-address
   4-byte `MemoryAccess(base + 4 * destination_index)`; arithmetic is native
   unsigned 64-bit address arithmetic, not a new 32-bit LEA expression.
2. Read memory first, then old destination, both through the ARM32 source
   wrapper. This means an old PC read has pipeline substitution.
3. Mask bit zero only in the new PC value. Build ITE with the previously
   captured condition and the old-destination node.
4. Publish `LDM operation - LOAD access`, then spread current base-taint OR
   current temporary-memory taint.
5. For a taken PC load, disable generic final PC and update Thumb from the
   unmasked memory node immediately after its taint publication.

Only after all destinations succeed, if writeback metadata is true, publish
`ite(cond, baseNode + 4 * destination_count, baseNode)` to the base with
comment `LDM operation - Base register computation`; spread current base
taint. This uses the original captured base AST even when the base itself
appears in the destination list. Then explicitly set condition-taken when
the condition evaluates true. Publish generic next-PC only if no taken PC
destination was encountered. There is no path-constraint push.

Decoder probes: ARM `0780bbe8` and Thumb `bbe80380` both decode LDM with
explicit `r11` base and a PC destination, writeback true, yet
`isControlFlow()` is **false**. Preserve this metadata; a block containing
subsequent instructions follows the existing native block API behavior.
ARM `ldm sp!, {r0,pc}` (`0180bde8`) aliases POP, not LDM.

## STM (ID 202) and STMIB (ID 203)

Sources: STM lines 4063-4119; STMIB lines 4122-4178.

Operands are `[base, source0, source1, ...]`, 32-bit registers. Read the
base AST once with plain `getOperandAst`, then capture the condition once.
Process sources in list order. STM fixed addresses are `base + 4*i`;
STMIB addresses are `base + 4*(i+1)`. For each transfer:

1. Read source with **plain** `getOperandAst`, then old temporary memory
   with the same service. A PC source therefore uses actual current PC,
   **not** the ARM/Thumb pipeline constant used by PUSH.
2. Build `ite(cond, source, old_memory)` and publish
   `STM operation - STORE access` or `STMIB operation - STORE access`.
3. Spread current base-taint OR source-taint to the memory operand.

Optional final writeback for **both** handlers is
`ite(cond, baseNode + 4*source_count, baseNode)`, with comment
`STM operation - Base register computation` or
`STMIB operation - Base register computation`. Spread current base taint,
explicitly mark a true condition taken, then publish generic next-PC.
The base must not be reread for final writeback. There is no path push.

## Stack alignment helpers

Sources: `alignAddStack_s` lines 380-402; `alignSubStack_s` lines 405-427.

Both make an implicit SP operand, read its plain operand AST, build
`ite(captured_cond, sp +/- bv(delta,32), sp)` and publish `Stack alignment`.
Then native calls `taintUnion(sp,sp)` **before** conditional `spreadTaint`;
do not elide that mutation based on the predicate. The helper returns
the evaluation of its original node **after** expression publication, not
the possibly replaced expression AST or a fresh concrete-SP read.
Simplification replacement and register-write callbacks can distinguish
these values, especially in PUSH transfer address selection.

## PUSH (ID 424)

Source: lines 3215-3249. Decoded operands contain only the explicit list,
without SP, and native writeback metadata is false.

Capture condition once, then process registers in **reverse** operand order:

1. Read source with ARM32 source wrapper (pipeline PC substitution applies).
2. Run decrement-stack helper with delta 4; it publishes SP before memory.
3. Use the helper's returned address for temporary `MemoryAccess(addr,4)`.
4. Build `ite(cond, source, bv(addr, source_width))`. The false branch is
   the stack address literal, **not old memory**. Do not introduce an old
   memory-AST read to make this look like an ordinary conditional store.
5. Publish `PUSH operation - Push register`, then spread source taint.

Finally publish generic next-PC. Reversing source iteration is observable
through callbacks and SP-in-list forms, not only memory order.
Native accepts ARM PUSH including SP/PC list forms such as `00a02de9`.

## POP (ID 423)

Source: lines 3156-3212. Capture condition once; process explicit destination
registers in forward order. Each iteration:

1. Read the **current concrete SP with callbacks enabled**; construct a
   fixed-address 4-byte memory operand. No symbolic SP AST is used for this
   address read. A callback can change SP before the returned value is read.
2. Read old destination first with ARM32 source wrapper, then memory.
   This read order is the reverse of LDM's per-transfer order.
3. Clear bit zero only for PC's new value, and publish conditional ITE with
   comment `POP operation - Pop register`.
4. Spread temporary-memory taint only (SP taint is not ORed into it).
5. Run add-stack helper with delta 4, including its expression/taint effects.
6. For a true condition and PC destination, skip final generic PC and set
   Thumb from the original unmasked loaded-memory node.

There is no explicit final `setConditionTaken` beyond `spreadTaint` calls,
no path push and no duplicate PC expression. A later failure leaves all
completed destination/SP effects in place. Decoder-specific POP-with-PC
control-flow marking is in `arm32Cpu.cpp:580-589`; POP without PC is not
marked by that fixup. Probe Thumb `03bd` gives `[r0,r1,pc]` and control-flow
true. Native assembled ARM POP including SP was rejected by Keystone in
the probe; do not silently assume an arbitrary prepared-SP form is covered.

## TBB (ID 419) and TBH (ID 420)

Sources: TBB lines 4860-4889; TBH lines 4892-4921.

Each decodes to exactly one memory operand: 8 bits for TBB, 16 for TBH
(`arm32Specifications.cpp:1950-1961`). Thumb samples `dbe803f0` and
`dfe813f0` decode respectively `tbb [r11,r3]` and
`tbh [pc,r3,lsl #1]`. The latter index carries LSL 1 decoration.

1. Build literal next-address node, then read the memory operand through
   the ARM32 source wrapper.
2. Build `bvadd(next, bvmul(bv(2,32), zx(32-memory_width, memory)))` in this
   nesting/operand order. Do not replace multiplication with a shift.
3. Publish `TBB operation - Program Counter` or
   `TBH operation - Program Counter` to PC.
4. Set expression taint to `taintAssignment(pc, memory)`; do not add base,
   index, PC or condition taint beyond that service.
5. Set condition-taken true unconditionally, then push a path constraint
   using the actual expression returned by publication/simplification.

There is no condition AST read, ITE, generic next-PC, ISSB clearing or
execution-state exchange. Native IT/condition metadata does not add an
instruction predicate here. Both are decoded as control flow. The
PC-relative LEA decoder deliberately skips alignment for TBB/TBH
(`arm32Cpu.cpp:422-438`), so address `0x4002` uses table base `0x4006`.

## Error and migration boundary

These eight handlers have no new intentional explicit throw/error branch;
callback errors and common AST/operand/publication failures retain existing
partial-state semantics. Every new operand validator should keep the
characterized decoded-form boundary; arbitrary manually mutated operands,
unimplemented LDM addressing variants and native-unsupported handler IDs
are not established by static routing coverage. Existing pre/post IR,
instruction taint retention, mode filters and callback borrowing rules remain
the shared services of the already delivered execution capabilities.
