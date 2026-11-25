# Context in-place BasicBlock disassembly contracts

Planning research for the next bounded unit after ADR-103. Native paths below
are relative to `rust/oracle-native/triton-pinned/`, pinned commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Rust paths are relative to the
repository root. This document records primary-source contracts and proposed
verification boundaries; it does not approve or implement the port.

## Entry point and production seam

The native overload is `Context::disassembly(BasicBlock&, uint64 addr=0)`
(`src/libtriton/includes/triton/context.hpp:257-258`). It first calls
`checkArchitecture`, then delegates the caller's existing block to the
architecture object (`src/libtriton/context/context.cpp:512-515`). The guard
throws `Context::checkArchitecture(): You must define an architecture.`
(`context.cpp:192-195`) even when the supplied block is empty. A configured
empty block succeeds without reading PC, decoding or invoking callbacks.

`Architecture::disassembly(BasicBlock&, uint64)` validates its CPU, iterates
the block's live vector, sets each current instruction's address to its local
cursor, decodes through that same CPU, and advances the cursor by the decoded
instruction size (`src/libtriton/arch/architecture.cpp:243-251`). There is no
memory fetch, filter callback, control-flow stop, new instruction construction,
vector replacement or symbolic execution in this overload. Branch and return
instructions do not stop the loop.

Propose one documented owning API,
`ArmContext::disassemble_block(&mut self, block: &mut BasicBlock, address: u64)
-> Result<(), String>`, and the same method on `CallbackContext` delegating to
its owner. An explicit zero argument represents the native default; no hidden
inference from the block's first stored address should occur. Existing owning
single-instruction disassembly lives at
`rust/arm-context-core/src/lib.rs:212-246`; the scoped delegate pattern is at
`:1476-1480`. The verified live block accessor is
`rust/ast-foundation-unit/src/port.rs:3961-3969`. Reuse these APIs and the
Context's actual CPU rather than clone a Context or reconstruct a block.

## Cursor semantics, including PC fallback and wrapping

Every visited element receives the caller cursor before the CPU's size
validation. Supplied element addresses, including a nonzero first address,
are overwritten. The first cursor is exactly the supplied argument, including
zero (`architecture.cpp:247-250`). Successful CPU decoding may reduce an
input buffer containing several instructions to the first instruction's
decoded size (`arch/arm/aarch64/aarch64Cpu.cpp:390-403`,
`arch/arm/arm32/arm32Cpu.cpp:272-280`). Cursor advancement uses that resulting
size, not the original metadata size or opcode-buffer length.

Crucially, `addr += inst.getSize()` advances the local cursor, not the final
instruction address (`architecture.cpp:248-250`). At cursor zero the CPU
reads concrete PC and assigns that value as the instruction's label
(`aarch64Cpu.cpp:382-385`, `arm32Cpu.cpp:264-267`), but the block cursor still
starts from zero. For example, first-PC fallback to `0x4000` and a four-byte
decode labels the first instruction `0x4000` and the second instruction `4`.
Using `instruction.next_address()` would silently change this behavior.
The same zero-fallback rule can recur if unsigned cursor arithmetic wraps
to zero later in the block. Native cursor arithmetic is uint64; Rust must
use wrapping u64 addition, including on ARM32 above the 32-bit address range.

There is no instruction execution or automatic PC increment here. The native
block loop itself only writes instruction addresses and calls decoding
(`architecture.cpp:247-250`); explicit callback mutations may change CPU PC.
Distinguish that physical PC from both the block cursor and each final label.

## Failure leaves partial mutation in place

The loop has no catch or rollback (`architecture.cpp:247-251`). A failure
retains all prior successful instruction updates, the failing element's
newly assigned cursor, any decoder writes committed before failure, callback
effects and CPU decoder state. Later elements remain unvisited and retain
their old addresses and metadata. Retrying the whole block starts with the
new caller cursor and the existing mutated instructions/CPU state.

Both CPUs reject size zero before clearing operands or reading PC
(`aarch64Cpu.cpp:375-385`, `arm32Cpu.cpp:255-267`). In block decoding the
outer loop has already assigned the failing instruction address before this
guard. Nonzero-size requests clear operands, then optionally read PC, then
decode. A PC callback failure consequently leaves the outer cursor assignment
and operand clearing committed, without later decoded metadata updates.

Preserve the existing incremental single-instruction implementation rather
than copying a successful final snapshot. Metadata and earlier operand writes
may already exist when later conversion fails. The unchanged primary-source
inventory in [the single-instruction research](context-disassembly-contracts.md)
details this order. Effects, expression owners and unrelated sticky scalar
fields are not cleared by this block loop. Iterating actual stored values
also preserves their retained graph identities.

The existing safe Rust opcode-size boundary remains necessary: reject an
individual visited instruction whose metadata size exceeds its allocated
16-byte buffer before slicing. Do not prevalidate all block elements, since
that would prevent defined earlier successful mutations. The loop's address
assignment precedes that per-instruction Rust rejection. Native overreads,
allocator exhaustion and invalid enum construction are not characterization
inputs.

## Callbacks, mode selection and hidden IT state

Only a zero cursor requests the decoder's PC read; this overload does not
fetch opcodes from concrete memory (`architecture.cpp:247-250`). PC callbacks
may mutate physical PC and Thumb, write unrelated concrete state, or decode
a separate local instruction/block through the owning Context. Native ARM32
selects the Capstone ARM/Thumb handle before PC callbacks, but stores the live
Thumb flag into a successfully decoded instruction afterward
(`arm32Cpu.cpp:258-267,293`). Do not flip the owner mode temporarily to select
the saved handle. Subsequent block elements use whatever live mode remains.

GET_CONCRETE_REGISTER_VALUE dispatch sets its recursion-suppression flag
before invoking a callback and clears it only on normal return
(`src/libtriton/callbacks/callbacks.cpp:240-255`). A thrown PC callback leaves
that suppression sticky. A later retry still reads physical PC but suppresses
the callback. A nested separate decode during that callback shares the real
CPU and suppression state. Scoped entry from an already active concrete
memory callback must also share the same owner; exception-catching placement
determines whether the surrounding memory suppression clears normally.

ARM32 IT state belongs to the CPU, not the block. An IT instruction installs
pending conditions; non-IT instructions consume them before operand conversion
(`arm32Cpu.cpp:310-344`). Nested IT throws after writing current decoded
metadata while preserving the earlier pending sequence (`:311-325`). Thus
IT conditions continue between elements, across block calls, through scoped
nested calls and after errors. Merely setting Thumb assigns its flag without
resetting IT (`arm32Cpu.cpp:780-787`). Native complete decoded observations
and follow-up probe instructions are needed to characterize hidden state;
a separate handwritten decoder is not an independent oracle.

## Initialized Thumb and borrow boundaries

Native Instruction copy construction does not initialize Thumb
(`src/libtriton/arch/instruction.cpp:52-54,74-100`). BasicBlock construction
copies instructions (`src/libtriton/arch/basicBlock.cpp:20-27`); never inspect
the copied flag before explicitly initializing every stored slot or before
a successful ARM32 decoder write. Native AArch64 decoding does not initialize
it (`aarch64Cpu.cpp:390-432`). A robust observer should finish block
construction, explicitly set each stored Thumb flag, and avoid vector
reallocation thereafter before any Thumb observation. The loop itself does
not copy or resize its vector. Direct Rust tests should establish that
AArch64 preserves these initialized flags and ARM32 writes its live flag.

ADR-029/ADR-103 copied-false policy remains valid for Rust construction.
It does not justify clearing existing slot Thumb during in-place decoding.
Use the actual mutable instruction values without cloning/replacing them.
The shared mutable Vec accessor retains the approved Rust move/allocation
boundary; this unit adds no new container-copy promise.

Callbacks may operate on a separate block or instruction through the scoped
owner. Mutating or resizing the same suspended native block, aliasing the
currently borrowed element, active CPU replacement/reset and donor routing
are excluded from this bounded unit. Safe Rust cannot provide overlapping
mutable borrows of those values; native vector invalidation also must not be
probed as defined behavior. Arbitrary destructor/graph lifetimes and existing
pointer-tie ordering boundaries remain outside this plan.

## Dependency fit and later units

BasicBlock, Instruction, callback dispatch and both current CPU converters
already exist. `rust/arm-context-core/Cargo.toml:9-15` already depends on their
binding-free cores. The block loop requires only std and these current
types; no additional external production crate, unsafe code, solver or LLVM
is required. Existing Capstone remains a partial fit: retain its accepted
Rust/native version boundary and require exact replay of the bounded native
corpus instead of promising equivalence for arbitrary instruction bytes.
PyO3/JSON/native observer code are verification transport only.

The separate memory/filter overload fetches concrete bytes and permits a
mutable result-vector filter (`architecture.cpp:274-289`). The one-address
memory overload stops after including a control-flow instruction
(`:293-294`). Neither is implemented or approved by this proposed in-place
block unit. ARM execution/IR, solver backends, LLVM, arbitrary callback edits
to LEA/opcode-size data and full graph/destructor lifetimes remain later
decisions.
