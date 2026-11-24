# Context single-instruction decoder contracts

Research for ADR-098 after completed ADR-097. Native paths are relative to
`rust/oracle-native/triton-pinned/`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. This document describes source
contracts; measured evidence is linked from the [plan](../context-disassembly-plan.md).

## The integration gap

`context/context.cpp:506-509` checks architecture and delegates the caller's
existing `Instruction` to `Architecture::disassembly`. The latter dispatches
to the current CPU (`arch/architecture.cpp:238-242`). There is no symbolic
execution, IR cleanup, solver or taint update at this boundary.

Ferriton already has the native instruction data model in
`ast-foundation-unit/src/port.rs:3575`, both CPU converters in
`aarch64-unit/src/port.rs:917` and `arm32-unit/src/port.rs:810`, and a typed
snapshot facade in `concrete-cpu-core/src/lib.rs:24-107,327-345`. ArmContext
does not yet expose disassembly. Calling the existing snapshot facade and
copying its final result is insufficient: errors discard intermediate
instruction writes, AArch64's facade supplies a fresh false Thumb field,
and the Context's actual CPU/callback owners must remain authoritative.
Creating a second CPU or resetting the existing decoder would also lose IT
state and concrete PC ownership.

## Early changes, PC and callback timing

Both native CPU methods reject size zero before clearing operands or reading
PC (`arm/aarch64/aarch64Cpu.cpp:369-387`,
`arm/arm32/arm32Cpu.cpp:249-270`). A nonempty request clears operands first.
Only address zero triggers a concrete PC read. Explicit nonzero addresses,
including maximum u64, skip that read. The PC value returned after successful
callbacks becomes the instruction address, including a literal zero value;
there must be no second fallback read when that value is zero.

ARM32 selects its Capstone handle from Thumb **before** the PC callback
(`arm32Cpu.cpp:258-259`). The callback can write PC and change Thumb. Decoding
still uses the saved handle, whereas the instruction's Thumb setter later
reads the live CPU flag (`:293`). Its postprocessing also uses the live
instruction flag (`:555`). Do not temporarily flip the owning CPU to select
a decoder: doing so would destroy observable callback state.

PC callback failure leaves operands cleared, the prior address and decoder
metadata intact, and committed concrete mutations visible. The register
suppression flag remains set because native clears it only after the callback
returns normally (`callbacks/callbacks.cpp:246-255`). Subsequent requests
still read the physical PC but suppress that callback. The new observer
catches decoder failures at the operation boundary, so a surrounding memory
callback returns normally and clears its own suppression. This is not a
measurement of a decoder exception escaping a memory callback or of LEA
refresh during that callback.

## Successful writes and errors after decoding starts

AArch64 sets disassembly, size, type/alias correction, condition, writeback,
update flag and architecture before converting operands
(`aarch64Cpu.cpp:390-432`). It does not set Thumb and does not replace the
opcode buffer. ARM32 first refines the opcode prefix and size, then type,
condition, writeback, update flag, live Thumb, architecture and disassembly
(`arm32Cpu.cpp:272-308`). Prefix bytes beyond the first decoded instruction
remain in the fixed 16-byte buffer. Never clear or replace its tail.

ARM32 checks nested IT only after these metadata writes (`:311-325`). Its
own IT condition sequence advances before operand conversion (`:328-344`).
Nested IT errors therefore retain updated instruction metadata and the old
pending IT sequence. Both decoders can append earlier operands before a later
unsupported operand throws (`aarch64Cpu.cpp:433-578`,
`arm32Cpu.cpp:346-503`). Preserve the actual appended prefix. The finite
matrix reaches ARM32's invalid-operand error and Thumb's nested-IT error;
it does not newly establish every AArch64 conversion error path.

Branch and control-flow setters only set true when applicable; they do not
clear previous true flags (`aarch64Cpu.cpp:581-592`,
`arm32Cpu.cpp:506-516,580-587`). AArch64 RET sets control flow independently
of branch. ARM32 postprocessing preserves the ADC/RSC/SBC flag correction,
Thumb destination duplication and POP-PC control-flow rule (`:530-587`).
The existing converters already contain these algorithms; extend their
output mechanism rather than write another Capstone parser.

Disassembly does not clear thread/prefix, condition-taken, taint, effect
collections, undefined registers or symbolic expressions. Existing expression
objects and their AST roots retain identity and their previously written
address/disassembly. Only the explicit instruction-data clear operation
resets its documented subset (`arch/instruction.cpp:519-545`); invoking it
before decoding would be a behavior change.

## Verification and bounded inputs

The new observer directly snapshots the native Instruction before and after
each request, including all 16 allocated opcode bytes, scalar metadata,
active/inactive operand payloads, ARM properties, full seeded effect values
and anchored node/expression identity comparisons. CPU PC/Thumb queries are
actual observations with callbacks disabled. No raw pointer address or
indeterminate copy-constructed Thumb field enters output. There is at most
one seeded entry per effect family, so no tied-pointer ordering is hidden.

Source-derived assertions cover sequencing, PC mutation/suppression,
address/size/buffer rules, unchanged seeded effect/expression observations,
early errors and selected successful/sticky metadata. Complete decoded IDs,
text, operands and late-error metadata remain native regression evidence,
not an independent Capstone implementation. All rows stay unprojected and
must match exactly during a future Rust diff.

The original buffer is 16 bytes; independently mutable size metadata can be
larger. This matrix only constructs safe sizes 0..8. The proposed safe Rust
method must reject size greater than 16 before slicing, with a documented
Rust safety boundary and no native equivalence claim for out-of-bounds reads.
Do not probe those native reads. Callback mutation/aliasing of the same
suspended instruction, arbitrary enum/range changes, active reset/reselection,
donor CPU routing, complete destructor lifetimes, memory/block decoding and
instruction execution remain separate.
