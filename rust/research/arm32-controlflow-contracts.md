# ARM32 / Thumb control-flow contracts for F3

Primary source: pinned Triton commit
`0ff0315021c416995e169334b25eb84f818caaeb` in
`../oracle-native/triton-pinned`. This note describes source behavior;
it is not differential evidence or a claim of complete ISA coverage.

## Conditional execution and taint

`src/libtriton/arch/arm/arm32/arm32Semantics.cpp:251-267` constructs
`ITE(condition, result, old_destination)`. It obtains the condition before
the old destination because original flag values must survive flag writes.
For PC destinations only the true arm is ANDed with `0xfffffffe`.
The condition helper at `:501-619` has the same EQ/GE/GT/HI/HS/LE/LO/LS/
LT/MI/NE/PL/VC/VS ASTs and flag-read order as the existing AArch64 helper.
AL and every default/invalid condition produce
`equal(bv(1,1),bv(1,1))`; they do not omit the condition or ITE.

Condition taint at `:622-692` reads these register groups in source order:
EQ/NE Z; GE/LT N,V; GT/LE Z,N,V; HI/LS C,Z; HS/LO C; MI/PL N;
VC/VS V; AL/default false. These are taint queries, not concrete reads.
`spreadTaint` at `:695-714` then:

1. If condition taint is true, set the destination taint true and update
   the returned expression taint, without marking condition-taken here.
2. Otherwise, if the condition evaluates true, set destination taint to
   the already evaluated requested taint and mark condition-taken true.
3. Otherwise leave physical taint unchanged and copy its current value to
   the expression.

Requested taint is evaluated before entering `spreadTaint`; callers using
`taintAssignment`/`taintUnion` can therefore mutate taint even on a false
condition. Branch handlers also mark a true condition explicitly. False
conditions never clear an existing taken bit. Keep the returned expression
handle: a simplification callback can replace its AST, which affects the
later path-manager operation.

## PC source, assignment and interworking

`arm32Semantics.cpp:349-377` always invokes ordinary operand-AST acquisition
first, retaining its callbacks and read effect. For a PC source it then
replaces that result with `bv(inst.address + (thumb ? 4 : 8), 32)`, and
applies the PC operand's shift again if present. Despite the prose comment
mentioning alignment, this helper does not AND the value to 4-byte alignment.
Use the live architecture Thumb flag sampled before operand acquisition.

The mode helper at `:270-310` acts only for PC destinations. Immediate
exchange toggles the current architecture Thumb flag; register exchange
sets it from bit zero of the supplied source AST's current evaluation.
`adjustISSB` (`:313-321`) ORs current Thumb into bit zero; it never clears
a pre-existing one. `clearISSB` (`:324-329`) clears only bit zero.

Physical PC writes in
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:738-751` clear bit zero. An odd
write can enter Thumb from ARM, but an even write never exits Thumb.
Explicit exchange is therefore required to leave Thumb. This existing
Rust CPU behavior should be reused.

`controlFlow_s` (`arm32Semantics.cpp:430-498`) creates a final `Program
Counter` register expression and clears physical and expression PC taint.
Its ordinary form uses `inst.next_address`; its destination-aware form
reads the already written PC if condition is true and destination is PC,
otherwise uses next-address. This extra PC expression/read is observable
after arithmetic/MOV/LDR-to-PC and must not be replaced by an early return.

## Branch handlers, in statement order

| Handler | Source order and behavior |
| --- | --- |
| B (`arm32Semantics.cpp:1281-1306`) | Read target through ARM source wrapper; build next-address constant; read condition; create PC expression `ITE(cond,target,next)` with comment `B operation - Program Counter`; spread condition taint; mark true condition taken; push returned PC expression. Even AL retains the ITE and marks taken, unlike existing AArch64 B. No explicit exchange or target-bit clearing is performed. |
| BL/BLX (`:1467-1518`) | Read target through wrapper, then old LR and raw PC through ordinary operand reads, then next-address constant, then condition. LR is `ITE(cond, (raw_PC + inst.size) OR current_Thumb_bit, old_LR)`; it uses raw PC, not inst.address/next-address. PC is `ITE(cond, target AND 0xfffffffe, next)`. Publish LR expression (`BL(X) operation - Link Register`), then PC expression (`BL(X) operation - Program Counter`), then spread LR taint, then PC taint. On true condition set taken; only BLX performs exchange using original target operand/node. Finally push returned PC expression. |
| BX (`:1521-1554`) | Read target and next constant, then condition; publish `ITE(cond, target AND 0xfffffffe, next)` with `BX operation - Program Counter`; spread condition taint; on true condition mark taken and exchange using original source; push returned PC expression. This includes BX LR returns and still records a path. |
| CBZ (`:1557-1590`) | Read tested register and target through ARM source wrappers, then next constant. Publish `ITE(equal(test,0),target,next)` with `CBZ operation - Program Counter`; directly set PC/expression taint to OR of both operand taints; mark taken when test is zero; push returned PC expression. Ignores instruction condition code. |
| CBNZ (`:1593-1628`) | Same acquisition order; AST is deliberately `ITE(equal(test,0),next,target)` with `CBNZ operation - Program Counter`. Taint OR as CBZ. Native quirk: condition-taken is also set when test equals zero, although the branch target is taken when nonzero. Preserve it. Ignores condition code. |

Register-expression creation itself is observable. The source factory
`src/libtriton/engines/symbolic/symbolicEngine.cpp:1116-1125` reserves an
expression id, creates/simplifies/inserts, assigns through the parent,
then records the written-register effect and attaches live id results.
Assignment at `:1145-1165` publishes the symbolic register entry before
the physical SET callback/write. Use the existing live factories so nested
callbacks and partial errors preserve this order. BL SET failure can leave
only the LR completed or both expressions completed but no taint/path.

`src/libtriton/engines/symbolic/pathManager.cpp:155-230` reads the returned
expression's current AST, skips unsymbolized nodes under
PC_TRACKING_SYMBOLIC and untainted expressions under ONLY_ON_TAINTED,
evaluates the concrete destination, then unwraps ZX. ITE makes two path
alternatives with the condition and its negation; both can be marked taken
when their destinations coincide. Direct ASTs make one equality path.
The existing PathManager is suitable; do not reconstruct paths separately.

## IT and decoder state

IT semantics at `arm32Semantics.cpp:1827-1835` perform only ordinary
`controlFlow_s`; no flags/condition effects or independent IT state belong
in the execution handler. Decoder behavior is in `arm32Cpu.cpp:282-345`:
write decoded header first; for IT, reject nested IT while an old block has
remaining instructions; otherwise retain the t/e mnemonic suffix, count,
index, original condition and inverse. Each subsequent non-IT decode takes
the next original/inverse condition. A 16-bit instruction in IT suppresses
update_flags except CMP/CMN/TST. Decrement count/advance index before operand
conversion. Thus state survives later decode/semantics errors. Prepared
semantics alone do not advance IT; processing/block decoding does.

Existing Rust `arm32-unit/src/port.rs:970-1023` already implements this
decoder state and partial-update order. `ArmContext::disassemble_live`
in `arm-context-core/src/lib.rs:393-439` samples the decoder mode before
the optional zero-address PC read, preserving callback mode changes without
reselecting the decoder. Reuse it. Existing Context/scoped `set_thumb` and
`is_thumb` operate on the actual owner. Common IR, block traversal, live
instruction factories and PathManager are already shared dependencies.

`src/libtriton/arch/irBuilder.cpp:113-128` executes a block in storage order
and rejects a successful control-flow instruction with a later instruction
only after its effects complete; it does not follow PC inside a BasicBlock.
Program traversal/interworking belongs in the acceptance driver around the
public APIs. Whole-block processing decodes the full block first, so IT
consumption is a decoder effect before execution, including later errors.

## Required characterization traps

Record AL/default/false conditions, both branch outcomes with symbolized
and tainted flags, sticky taken state, CBNZ's inverted taken quirk,
equal target/fallthrough alternatives, raw PC differing from instruction
address for BL, odd PC writes, BLX immediate toggles and register selection,
BX LR returns, PC-relative operands, 16/32-bit Thumb IT flag behavior,
nested IT errors/remaining state and callback failures before/after each
LR/PC publication. Prepared and decoded routes need separate observations.
These are coverage requirements, not permission to change native quirks.
