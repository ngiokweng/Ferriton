# Context count-bounded concrete-memory disassembly contracts

Research for ADR-100 after completed ADR-099. Native source paths below are
relative to `rust/oracle-native/triton-pinned/`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. They describe primary-source
contracts; measured cases and their finite coverage belong to the
[unit plan](../memory-disassembly-plan.md).

## One independent overload

`context/context.cpp:518-520` first calls `checkArchitecture`, then delegates
`disassembly(addr, count)` to Architecture. Its algorithm is
`arch/architecture.cpp:255-270`: reserve `count` instruction slots; at each
cursor stop if its first byte is undefined; read 16 bytes; construct a fresh
Instruction at that cursor; decode it through the current CPU; copy it into
the result; advance the cursor by its decoded size. It performs no symbolic
execution, PC update, branch following, IR construction or taint update.

This overload returns `std::vector<Instruction>` and does not require
BasicBlock. Decoding an existing BasicBlock and the filter/control-flow
overloads are separate contracts (`arch/architecture.cpp:243-251,274-294`).
The filter declaration's wording says until false, while its implementation
continues while `!filterCallback(ret)`; do not import that documentation into
this count-bounded unit. A branch or return does not stop the count loop.

Propose documented owner/scoped methods:

```rust
pub fn disassemble_memory(
    &mut self,
    address: u64,
    count: usize,
) -> Result<Vec<Instruction>, String>
```

They return at most `count` fresh decoded instructions; an undefined next
start returns the completed prefix, whereas a read/callback/decode error
returns an error and retains already committed Context state. The scoped
method delegates to the owning Context and shares its actual CPU and IT
state. This name avoids Rust overloading and the implication of a byte count.

## Guards, cursor arithmetic and fetch timing

The public Context architecture check precedes all work, including zero
count (`context/context.cpp:192-194,518-520`). An unconfigured Context
therefore fails for zero count; a configured zero-count request returns an
empty list without memory or PC callbacks. Architecture's lower-level
zero-count behavior is different because its guard resides inside methods
called by the loop. The proposal targets Context, not that lower-level API.

`isConcreteMemoryValueDefined(addr)` has default size one
(`includes/triton/architecture.hpp:215-219`) and examines only the concrete
map, without callbacks (`arm/arm32/arm32Cpu.cpp:822-827`,
`arm/aarch64/aarch64Cpu.cpp:1329-1334`). A callback cannot populate an
undefined first byte because no fetch callback runs for that cursor. The
remaining 15 bytes need not be defined. Missing bytes return zero without
being inserted into memory (`arm32Cpu.cpp:592-600`,
`aarch64Cpu.cpp:603-611`). Explicitly defined zero remains defined.

Each fetch uses 16 ascending address-overload byte reads, regardless of the
first instruction's eventual two- or four-byte size
(`arm32Cpu.cpp:625-631`, `aarch64Cpu.cpp:636-642`). Each callback runs before
the lookup of its byte. Earlier bytes are already captured when a later
callback changes memory, while future byte reads see the change. Reads are
neither an atomic snapshot nor one 16-byte MemoryAccess callback. Removing
the first byte during its callback does not rerun the precheck; the current
read sees zero and decoding continues or fails accordingly. Adding or
removing future starts changes later loop iterations.

The cursor is a native unsigned 64-bit integer, including for ARM32. Both
fetch `baseAddr + index` and loop `addr += inst.getSize()` wrap modulo 2^64
(`arch/architecture.cpp:263-267`; CPU area loops above). ARM32's physical PC
has its own register width; it does not truncate explicit memory addresses
to 32 bits. Rust must use `wrapping_add`, not debug-overflowing addition.

When cursor zero reaches decoding, native single-instruction disassembly
relabels the local instruction from the callback-aware PC read
(`arm32Cpu.cpp:264-267`, `aarch64Cpu.cpp:381-384`). Fetches still came from
address zero. The next loop cursor is **old cursor plus decoded size**, not
`instruction.next_address()` (`arch/architecture.cpp:267` versus
`arch/instruction.cpp:119-120`). Thus a decoded instruction labeled with a
nonzero PC can be followed by a fetch at address two/four. No memory re-fetch
occurs after PC fallback, and physical PC is not automatically advanced.

## Callbacks, descriptor mutation and decoder state

Memory-byte callbacks receive a temporary one-byte MemoryAccess, but the
native address overload looks up its captured `addr` afterward
(`arm32Cpu.cpp:592-600`, `aarch64Cpu.cpp:603-611`). Mutating the temporary's
address must not redirect the physical byte read. Native callback dispatch
can refresh a supplied LEA and fail before clearing suppression
(`callbacks/callbacks.cpp:211-226`), so captured-address reads still need the
existing callback/LEA machinery.

This matters to the integration choice: existing Rust `read_memory_area`
uses `read_byte`, which reaches `read_memory_with_lea` and reads a possibly
mutated descriptor (`arm-context-core/src/lib.rs:578-595,973-995`). It is not
automatically the correct native address-overload seam for arbitrary
descriptor-mutating callbacks. The existing private
`read_concretization_byte` dispatches a temporary but then reads the captured
address (`:625-630`). Reuse it for the 16 fetches, or factor that exact
semantics into a named private helper; do not silently change all previous
area/read APIs as part of this bounded unit. Its BigUint result is exactly
one byte. Direct tests should cover address/size edits to the temporary and
successful/failing LEA refresh, or retain an explicit narrower fixture domain.

Native `mload` suppresses nested memory callbacks of the same kind and is
cleared only after a callback and any LEA refresh return normally
(`callbacks/callbacks.cpp:214-225`). An escaping callback error leaves memory
reads suppressed for retry. Register reads have independent sticky `mget`
state (`:237-249`). A count decode inside a surrounding memory callback
therefore fetches memory without recursively dispatching memory callbacks,
while zero-address PC reads can still dispatch register callbacks. If the
surrounding callback catches a nested error and returns normally, its own
suppression clears; if the error escapes it, suppression remains set.

All 16 fetch callbacks precede CPU decoder selection. A memory callback can
change live Thumb before ARM32 selects its Capstone handle. ARM32 selects
that handle before its subsequent zero-PC callback
(`arm32Cpu.cpp:258-270`), so the PC callback may change live Thumb without
changing the saved selected decoder. ADR-099 already implements that split.
Use the current CPU rather than a temporary decoder or CPU copy.

Thumb IT state persists across iterations, separate calls and failed later
operations. Nested IT raises after decoded metadata has been installed;
normal pending-IT advancement precedes operand conversion
(`arm32Cpu.cpp:307-344`). A later failure destroys the local return vector,
but does not roll back earlier IT progression or physical/callback changes.
Retry scenarios must observe that state through subsequent valid decoding.

## Native copied Thumb is outside defined behavior

The loop uses `ret.push_back(inst)` (`arch/architecture.cpp:266`). Native
Instruction's copy constructor calls `copy` without delegating to its
default constructor (`arch/instruction.cpp:52-54`). `copy` copies all listed
scalar fields and collections except `thumb` (`:74-100`), so returned
elements contain an indeterminate Thumb bool. Querying their `isThumb()`
(`:499-500`) does not provide a deterministic contract and must never be
part of the observer. This applies to ARM, Thumb and AArch64 result copies.
Do not normalize a queried value or freeze allocator-dependent output.

ADR-029 already adopts an explicit safe copy policy: Rust
`Instruction::clone` initializes Thumb false
(`ast-foundation-unit/src/port.rs:3597-3625`). Propose `result.push(inst.clone())`
so this API follows that established rule. A move would instead preserve
the decoded local flag and needs a different explicit decision. Require a
direct Rust test of the copied-false policy. There is no native equivalence
claim for this one undefined field; its exclusion and deterministic Rust
value must be stated in the plan submitted for approval. The CPU's live
Thumb remains fully defined, observable and exact.

Other queried native instruction getters read copied defined fields.
Instruction printing reads only address and disassembly
(`arch/instruction.cpp:548-551`); it does not transitively call `isThumb`.
The CPU's Thumb-dependent operand postprocessing operates on the initialized
local instruction before the copy (`arm32Cpu.cpp:555-573`). Observe those
actual operand results rather than recomputing them from returned Thumb.
Fresh instructions have empty effect/expression collections and initialized
scalar defaults (`arch/instruction.cpp:20-49`); preserve the full physical
16-byte fetched buffer, including the tail left after decoded-size refinement.

## Allocation boundary, dependency fit and remaining scope

Native reserves `count` slots before checking memory
(`arch/architecture.cpp:256-260`), with `usize` equal to `std::size_t`
(`includes/triton/tritonTypes.hpp:105-106`). Huge requests can raise standard
vector length/allocation exceptions even when the start is undefined. Do
not probe memory exhaustion, silently cap count or claim exact allocator
failure behavior from small fixtures. The proposal must state the finite
recorded-count domain and an explicit safe Rust capacity policy before
implementation; `Vec::try_reserve` can reject impossible capacity safely,
but its diagnostic is a Rust boundary, not a native message-equivalence claim.
The Context architecture guard must precede that policy.

The algorithms need only std and already verified Context, Instruction and
CPU code. Rust's existing Capstone path remains a partial dependency fit:
the port uses 5.0.6 and the pinned oracle 5.0.7, as recorded in
[ADR-099's checkpoint](../context-disassembly-unit/CHECKPOINT.md). Exact
finite decoder regressions are required; the version gap is not an assertion
of universal opcode equality. Existing Python/PyO3/JSON/native observers are
verification dependencies only. There is no new external production crate
or missing dependency to replace by hand.

BasicBlock ownership/copy, filter callbacks, stop-at-control-flow overloads,
full opcode families, arbitrary suspended CPU replacement/reset/donor
routing, complete graph/destructor lifetimes, ARM execution/IR and solver/
LLVM remain separate units. This research introduces no source activation,
production edits, Rust bridge, new gate or performance result.
