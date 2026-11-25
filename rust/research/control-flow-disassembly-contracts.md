# Context memory disassembly through control flow contracts

Primary-source planning research after completed ADR-105. Native paths below
are relative to `rust/oracle-native/triton-pinned/`, pinned commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Rust paths are relative to the
repository root. This research does not approve an implementation, generate
a bridge, or claim new Rust validation.

## Public overload and proposed Rust seam

The one-address overload `Context::disassembly(uint64 addr)` returns a
BasicBlock (`src/libtriton/includes/triton/context.hpp:266-267`). It first
checks the configured architecture, then delegates to Architecture
(`src/libtriton/context/context.cpp:530-532`). The same Context guard used
by earlier units reports exactly
`Context::checkArchitecture(): You must define an architecture.`
(`context.cpp:192-195`), even when no first byte is defined.

`Architecture::disassembly(addr)` invokes the filter overload with the
fixed predicate `ret.back().isControlFlow()`
(`src/libtriton/arch/architecture.cpp:293-294`). Its implementation is the
source of truth: the header's description of the general filter as running
until false contradicts the actual `while (!filterCallback(ret))`
(`includes/triton/context.hpp:263-264`, `arch/architecture.cpp:274-289`).
The mutable user-supplied filter overload remains a separate future unit.

Propose documented owning and scoped methods:

```rust
pub fn disassemble_until_control_flow(
    &mut self,
    address: u64,
) -> Result<BasicBlock, String>
```

The scoped CallbackContext method delegates to its existing owner, following
the current block/count-bounded/single-instruction delegates
(`rust/arm-context-core/src/lib.rs:1486-1507`). The implementation uses the
actual current CPU, callbacks and hidden IT state. Existing
`disassemble_memory(address, count)` and `disassemble_block(block, address)`
are separate APIs, not substitutes for this unbounded stopping condition
(`rust/arm-context-core/src/lib.rs:175-225`).

## Exact loop and stopping condition

The source order is (`arch/architecture.cpp:274-289`): create an empty local
vector; enter the do-loop; test whether the cursor's first concrete byte is
defined; fetch 16 bytes; construct a fresh Instruction at that cursor;
decode through the current CPU; copy the successful instruction into the
local vector; wrapping-add its decoded size to the local cursor; then test
the last copied instruction's control-flow flag. Finally construct a
BasicBlock from the vector. There is no instruction-count parameter or
reservation proportional to a caller count in this overload.

An undefined first byte returns a successful empty BasicBlock without a
fetch or PC read. An undefined later start returns the completed prefix.
The predicate is not invoked for an undefined start and never inspects an
empty vector. An error during fetching or decoding returns an error rather
than a partial block; Context mutations already committed remain.

Include the control-flow instruction in the returned block. Stop only after
its successful decode and copy. Fetch no subsequent start and invoke no
later memory/PC callback. The loop neither follows a branch target nor
executes the instruction. It does not evaluate the instruction's condition
against physical flags before stopping. `Instruction::isControlFlow()`
simply returns its stored flag (`src/libtriton/arch/instruction.cpp:372-373`).

The flag is broader than `isBranch()`. AArch64 RET sets control flow alone;
the Capstone JUMP group sets both branch and control flow
(`arch/arm/aarch64/aarch64Cpu.cpp:581-590`). ARM32's JUMP group sets both
(`arch/arm/arm32/arm32Cpu.cpp:506-513`), while POP containing PC additionally
sets control flow in postprocessing (`arm32Cpu.cpp:576-587`). Regression
fixtures should include a return/control-flow-only instruction, ordinary
branches, conditional control flow, and an invalid next instruction that
must remain unvisited after a successful stop. Do not infer universal
instruction classification from these examples: the current native decoder
and its complete defined observations establish the finite corpus.

## Memory fetch, wrapping and PC labels

The defined-start test consults concrete memory only, without callbacks
(`arch/arm/arm32/arm32Cpu.cpp:822-827`,
`arch/arm/aarch64/aarch64Cpu.cpp:1329-1334`). Undefined later bytes do not
prevent the current fetch. Missing bytes return zero without inserting
memory cells (`arm32Cpu.cpp:592-600`, `aarch64Cpu.cpp:603-611`).

Each fetch performs all 16 ascending byte reads before decoding or checking
control flow, including for a two-byte Thumb return
(`arm32Cpu.cpp:625-631`, `aarch64Cpu.cpp:636-642`). A terminal instruction's
fetch can therefore trigger callbacks for bytes past that instruction;
stopping suppresses only later instruction fetches. Every read callback
precedes that byte's concrete lookup, so a later callback cannot retroactively
change already captured bytes. A callback that removes the current start
does not cause the loop's first-byte test to run again. Changes to future
start definitions affect subsequent iterations.

The address overload looks up the captured address after dispatching a
temporary one-byte MemoryAccess (`arm32Cpu.cpp:592-600`,
`aarch64Cpu.cpp:603-611`). Descriptor address/size changes do not redirect
the physical lookup. Reuse the existing Rust captured-address helper
`read_concretization_byte` (`rust/arm-context-core/src/lib.rs:678-683`), as
the approved count-bounded method does (`:208-223`), while retaining any
explicit narrower callback-edit boundary in the submitted plan.

Both the fetch's `baseAddr + index` and loop cursor `addr += inst.getSize()`
use uint64 arithmetic (`arch/architecture.cpp:282-286`, CPU area loops
above). Preserve modulo-2^64 wrapping, including for ARM32 explicit memory
addresses above its physical PC register width. The resulting decoded size
controls advancement, not the 16-byte buffer length.

At cursor zero, decoding reads physical PC and changes the instruction's
label (`arm32Cpu.cpp:264-267`, `aarch64Cpu.cpp:381-384`). Fetch remains at
memory zero, and the next cursor remains zero plus decoded size rather than
the label plus size (`arch/architecture.cpp:282-286`). The same rule applies
after u64 wrapping. The loop does not advance physical PC or re-fetch memory
at the PC-derived label.

## BasicBlock construction and copied Thumb

The return expression constructs `BasicBlock(ret)`
(`arch/architecture.cpp:289`); that constructor copies the vector without
rebasing addresses (`src/libtriton/arch/basicBlock.cpp:20-22`). Do not build
the Rust result with repeated `BasicBlock::add`: native and Rust add replace
later addresses with the preceding labeled next address
(`basicBlock.cpp:41-46`, `rust/ast-foundation-unit/src/port.rs:3935-3941`).
That silently changes later labels when the first cursor zero fell back to
a nonzero PC. `BasicBlock::from_instructions` preserves supplied addresses
(`rust/ast-foundation-unit/src/port.rs:3917-3921`). A locally constructed
BasicBlock with copied values pushed through its mutable vector also
preserves addresses if the plan explicitly chooses this allocation seam
(`:3966-3969`).

Native Instruction copy construction invokes `copy` without invoking its
default constructor (`arch/instruction.cpp:52-54`). `copy` preserves the
control-flow flag and defined payloads but omits Thumb (`:74-100`); both
the local-vector append and returned block's vector copy leave destination
Thumb indeterminate. Never inspect copied `isThumb()`, including transient
vector reallocation copies, and never freeze or normalize its output.

The fresh local instruction's Thumb is initialized false by the default
constructor (`instruction.cpp:20-48`); ARM32 subsequently assigns live mode
(`arm32Cpu.cpp:292-293`). Native local decoder postprocessing is defined;
returned copied Thumb remains unobservable. Rust already adopts ADR-029's
safe `Instruction::clone` policy of false (`rust/ast-foundation-unit/src/port.rs:3597-3625`).
Use that policy for returned values and verify it directly in Rust, without
claiming native equivalence for the undefined field. Defined returned
operands, disassembly, opcode tail, flags and scalar/effect collections
remain exact. BasicBlock endpoints and printing follow its verified
constructor/getter/display behavior, including the exact empty endpoint
errors (`basicBlock.cpp:68-90`).

## Reentry, errors and pending IT after stopping

Memory reads set the callback recursion-suppression flag before invoking a
callback and clear it only after normal callback/LEA completion
(`src/libtriton/callbacks/callbacks.cpp:211-225`). Register reads use a
separate flag with the same normal-return rule (`:237-248`). An escaping
error leaves that callback kind suppressed. A nested decode inside a memory
callback shares memory suppression but can still invoke a zero-label PC
register callback. A nested decode inside a register callback shares
register suppression but may dispatch memory reads. Whether an outer
callback catches or propagates the nested error determines whether its own
suppression clears. Preserve this state across retries.

All 16 memory reads precede ARM32 decoder selection. A fetch callback can
change live Thumb before selection; the later PC callback occurs after the
handle has already been selected (`arm32Cpu.cpp:258-270`). The decoded local
Instruction nevertheless receives the current live Thumb value (`:292-293`).
Reuse existing incremental decode rather than cloning/resetting the CPU.

IT state belongs to the CPU. IT installs a pending sequence, a nested IT
fails before replacing that sequence, and a non-IT instruction consumes a
pending condition before operand conversion (`arm32Cpu.cpp:310-344`). A
successful stop at control flow does not clear remaining pending IT slots:
subsequent decode/call must observe them. A later read, PC or decode failure
does not roll back earlier IT progression, physical mutations or callback
effects. Native retry and separate probe instructions should observe both
successful-stop and failure state. Full decoder observations are regression
evidence, not an independently implemented ARM decoder.

## Allocation policy, dependency fit and exclusions

The native loop has no count cap; it continues while starts remain defined
and successful instructions remain non-control-flow
(`arch/architecture.cpp:278-287`). Callbacks can extend that stream. Do not
add a silent hard count limit, timeout, or truncation. Characterization
fixtures should deliberately terminate at a finite stop, undefined start,
or defined failure, without probing nontermination or allocator exhaustion.

A suitable explicit Rust boundary is fallible one-slot result-vector growth
with `try_reserve(1)` after successful decode and before the append, returning
a documented capacity diagnostic. This preserves prior decode/Context
effects if capacity growth fails. It is not native allocation-message
equivalence, and does not make every internal String/operand clone allocation
fallible. If choosing direct BasicBlock-vector construction, append cloned
values without address rebasing; if choosing from_instructions, state its
additional standard allocation boundary. Exact vector capacities and number
of allocations are outside this finite defined-value contract.

Production needs std, the verified BasicBlock/Instruction foundation, and
the current Context/CPU cores already listed in
`rust/arm-context-core/Cargo.toml:9-15`. No additional external production
crate, unsafe code, solver or LLVM is required. Existing Capstone remains a
partial fit: Rust uses 5.0.6 while the pinned native library uses 5.0.7, as
recorded in the prior [single-instruction checkpoint](../context-disassembly-unit/CHECKPOINT.md).
Require exact finite replay rather than promise arbitrary instruction-byte
equality. PyO3, JSON and the native observer remain verification transport.

Mutable user filters, mutation of a suspended result/vector/current local
instruction, active CPU lifecycle/reset/donor routing, arbitrary callback
opcode/LEA/size edits, full graph/destructor lifetimes, arbitrary opcode
families, ARM execution/IR, solver and LLVM remain separate decisions.
Native undefined behavior, allocator exhaustion and unbounded callbacks are
not parity probes. This planning research introduces no activation or
performance claim.
