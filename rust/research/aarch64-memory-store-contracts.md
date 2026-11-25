# AArch64 memory stores, monitor state and barriers

Primary source: pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
All paths below are relative to `rust/oracle-native/triton-pinned/`.
These are source contracts; recorded observations establish the exercised forms.

## Store families and publication order

`src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp:403-426` dispatches
STLR/B/H, STLUR/B/H, STLXR/B/H, STNP, STP, STR/B/H, STTR/B/H,
STUR/B/H, STXP and STXR/B/H. The enum also contains STLXP, but the
switch does not dispatch it; do not claim it as native support.

Single stores read the source with `getOperandAst` first, then create the
memory expression, propagate source taint, and finally publish PC.
Byte/halfword handlers explicitly extract bits 7..0 / 15..0 before publication.
The original distinguishes expression comments:

| Family | Memory-expression comment | Writeback |
| --- | --- | --- |
| STLR/B/H (`5523-5580`) | `<NAME> operation - STORE access` | None |
| STR/B/H (`5771-5930`) | `<NAME> operation - STORE access` | Post-index and pre-index |
| STTR/B/H (`5933-5990`) | `<NAME> operation` | None |
| STLUR/B/H (`5993-6050`) | `<NAME> operation` | None |
| STUR/B/H (`6053-6110`) | `<NAME> operation` | None |

STP (`5711-5768`) and STNP (`5685-5708`) read source 1 then source 2,
build `concat(op2, op1)`, and mutate the live destination memory range to
the concatenation width **after both reads**. They create a single combined
memory expression, with `<NAME> operation - STORE access`. Taint is the OR
of both source taints evaluated after publication and applied to the entire
combined memory operand. STNP has no base writeback; STP does.

Writeback follows completed memory publication and taint. With an extra
immediate operand, read the current base, read the immediate, then publish
`bvadd(baseNode, sx(baseBits - immediateBits, immediateNode))`. With pre-index
writeback and no extra immediate, publish the memory operand's existing LEA.
The comment is `<NAME> operation - Base register computation`; its expression
gets the base's current taint. Callback changes during the store can therefore
affect subsequent base reads/taint. PC follows writeback.

## Exclusive stores and monitor

STXR/B/H (`6153-6252`) and STLXR/B/H (`5583-5682`) have operands
status, source, memory. Before any source read, snapshot
`architecture->isMemoryExclusive(memory)`. Always read the source even if
the snapshot is false; byte and halfword forms still create their extraction.
Publish the status constant (0 on success, 1 on failure) first, with comment
`<NAME> operation - write status`, and explicitly clear status register taint.
Only a true snapshot publishes memory and transfers source taint, with comment
`<NAME> operation - STORE access`. Then clear monitor tags for the memory
range, on both success and failure, and publish PC. A callback error before
monitor clearing leaves the completed prior stages, including any old tags.
The success snapshot must not be recomputed after callbacks.

STXP (`6113-6150`) has status, source 1, source 2, memory. It first mutates
the memory width to `source1.bits + source2.bits`, **then** snapshots monitor
state, **then** reads source 1 and source 2 and constructs `concat(op2, op1)`.
It publishes untainted status, optionally the combined memory expression with
OR-of-source taint, clears exactly the combined range and publishes PC.
The status register may alias a source: ASTs come from before status publication,
while store taint queries occur afterwards and see the updated alias taint.

`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:1297-1321` stores monitor tags
as individual byte addresses. An exclusive query is true if **any** byte in
the requested range is tagged, not only if all are tagged. Set/clear iterates
that range; unsigned address addition wraps. Plain concrete writes
(`933-959`) do not clear monitor tags. CPU clear (`142` onward) clears concrete
memory/register storage but does not erase monitor tags; CPU copy assignment
copies them (`63`). Existing Rust CPU cores already retain these semantics
(`rust/aarch64-unit/src/port.rs:565-583`); the Context CPU enum only needs
forwarding methods, not another monitor implementation.

## Shared memory-expression effects and callbacks

`src/libtriton/engines/symbolic/symbolicEngine.cpp:979-1063` is the shared
memory publication path. In aligned non-array mode it first allocates the
aligned optimization expression. It then allocates byte expressions in
descending address order; in array mode each allocation updates the current
array with a store. It records implicit segment/base/index register reads,
adds the combined explicit store effect, writes concrete memory, allocates
the original-memory-access expression, and attaches the expression sweep.
Simplification callbacks run during each allocation. Concrete write callbacks
run before the concrete byte write (`aarch64Cpu.cpp:952-958`). Expression
comments are prefixed with `Byte reference - `, `Original memory access - `,
or `Aligned optimization - ` by this factory. Reuse the existing Rust live
factory so reentry, replacement roots and partial failures keep this order.

## Barriers and common control flow

DMB (`2268-2271`), DSB (`2274-2277`) and ISB (`2373-2376`) only call
`controlFlow_s`. They do not read their barrier metadata, fence memory,
modify monitor tags or create other effects. `controlFlow_s` (`454-466`)
publishes constant `inst.getNextAddress()` to PC with comment `Program Counter`
and explicitly clears PC taint. Do not invent ordering or barrier semantics.

## Remaining native AArch64 groups beyond the current scalar Rust domain

Compare native switch (`269-449`) with `execution.rs` and the scalar support
modules. Beyond the memory families, remaining native categories are:

- ADR/ADRP address construction (`8/9` in the native enum).
- BRK and SVC (`1702-1708`, `6286-6295`): BRK sets FAULT_BP and still
  advances PC; SVC records its immediate and advances PC without an OS action.
- Authenticated branches/calls BLRAA/BLRAAZ/BLRAB/BLRABZ and
  BRAA/BRAAZ/BRAB/BRABZ (`1497` onward, `1618` onward); the original ignores
  PAC validation but preserves its documented operand-read effects.
- PACIA/PACIB/PACIZA/PACIZB (`5031-5071`): leave the pointer unchanged;
  PACIA/PACIB read only the diversifier operand, then advance PC.
- MRS/MSR (`4807-4841`): operand AST read, direct expression assignment,
  taint assignment, PC. System-register decoding/operand forms need recording.
- FMOV (`2355-2370`), MOVI (`4619` onward), UMOV (`6588` onward), XTN
  (`6767` onward), plus vector forms of otherwise shared MOV/logical handlers
  currently excluded by scalar validation.
- LD3/LD3R/LD4/LD4R structure loads belong to SIMD as well as memory and need
  vector element metadata handling; basic scalar support is not proof of them.

NOP-like encodings with no native switch dispatch remain native undefined
instructions. This inventory is source-level, not a claim of complete decoded
form equivalence or of the whole architecture already being ported.
