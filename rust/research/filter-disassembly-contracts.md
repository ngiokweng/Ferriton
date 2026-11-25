# Context mutable-filter memory disassembly contracts

Primary-source research for the next bounded planning unit after ADR-107.
Native paths below are relative to `rust/oracle-native/triton-pinned/`,
pinned commit `0ff0315021c416995e169334b25eb84f818caaeb`. Rust paths are
relative to the repository root. This file proposes a contract; it does
not approve an implementation or claim a new Rust diff, gate or benchmark.

## Public entry and nullable filter

The native public entry is `Context::disassembly(uint64 addr,
bool(*filterCallback)(std::vector<Instruction>&))`
(`src/libtriton/includes/triton/context.hpp:263-264`). Context checks
architecture before delegating (`src/libtriton/context/context.cpp:524-526`).
Its exact unconfigured error is
`Context::checkArchitecture(): You must define an architecture.`
(`context.cpp:192-195`). Only afterward does Architecture reject a null
function pointer, before checking whether the first byte is defined:
`Architecture::disassembly(): Incorrect filterCallback.`
(`src/libtriton/arch/architecture.cpp:274-277`). Thus null plus unconfigured
reports the Context error; null plus a configured but undefined start
reports the filter error, without reading memory or calling any filter.

The header says the filter stops when false, but the executable source is
`while (!filterCallback(ret))` (`architecture.cpp:287`). **True stops;
false continues.** The existing one-address overload is the same mechanism
with `ret.back().isControlFlow()` (`architecture.cpp:293-294`); a general
filter has no implicit branch/control-flow stop.

Propose owner and scoped methods with this generic form:

```rust
pub fn disassemble_with_filter<F>(
    &mut self,
    address: u64,
    filter: Option<&mut F>,
) -> Result<BasicBlock, String>
where
    F: FnMut(&mut CallbackContext<'_>, &mut Vec<Instruction>)
        -> Result<bool, String> + ?Sized;
```

An equivalent nullable trait-object parameter is suitable if preferred to
avoid generic type annotation for bare `None`. `Option` models the native
null error instead of inventing a mandatory-filter API that cannot exercise
its precedence. The Rust callback receives explicit scoped Context access
because the native function pointer can obtain its Context through external
state. Its mutable vector argument is the actual working vector, not a
snapshot. `FnMut` supports per-call counters without imposing `RefCell`.

Validate owner state first, then unwrap the optional filter with the exact
native diagnostic. Invoke the filter with a short-lived
`CallbackContext { owner: self }`, without retaining a CPU/state borrow.
Existing registered callbacks already use this scoped reborrow pattern
(`rust/arm-context-core/src/lib.rs:691-709`). CallbackContext's existing
decode delegates reborrow the same owner (`:1520-1546`), so a filter can
perform nested decoding on separate vectors with the actual CPU/IT state.
No `unsafe` or cloned Context is needed. Same suspended vector aliases,
same active mutable closure aliases, and active lifecycle/donor replacement
remain outside this safe bounded seam.

## Exact loop and mutable vector ordering

The authoritative sequence is `architecture.cpp:274-289`:

1. Create an empty local vector and reject a null filter.
2. Test the current cursor's first concrete byte without callbacks.
3. Fetch all sixteen bytes and construct a fresh instruction at the cursor.
4. Decode through the actual CPU, then copy the successful instruction into
   the working vector.
5. Advance the independent local uint64 cursor by the freshly decoded local
   instruction's size.
6. Pass the live working vector to the filter. True stops; false returns to
   the next defined-start test.
7. Copy the final vector into a new BasicBlock without rebasing labels.

Undefined first or later starts return an empty block or completed working
vector respectively, without invoking the filter for that iteration. Fetch
or decode failure prevents the append and that iteration's filter call.
Each successful decode invokes the filter once, even when the decoded
instruction is a branch or return. Physical PC is never advanced merely by
this loop, and no target is followed or instruction executed.

The filter runs **after cursor advancement** and sees the copied working
instruction. Changing its address, size, flags, disassembly, opcode or
container position cannot retroactively change that cursor. Clearing,
erasing, reordering or appending elements changes subsequent filter inputs
and the final block. Clearing then returning true yields an empty block;
clearing then returning false continues at the already advanced cursor.
Making a copied size zero or `u32::MAX` is valid metadata manipulation:
native `Instruction::setSize` only writes its field
(`src/libtriton/arch/instruction.cpp:302-304`). Such edits are never decoded
again automatically, so they must not trigger decode-only buffer-size
validation. `getNextAddress` uses the edited label plus edited size
(`instruction.cpp:119-120`), but the outer cursor must not use it.

Do not build results with BasicBlock::add: it changes appended labels to
the preceding element's next address (`arch/basicBlock.cpp:41-46`). Native
BasicBlock vector construction preserves the supplied vector and order
(`basicBlock.cpp:20-22`). Rust `BasicBlock::from_instructions` has the needed
copying behavior (`rust/ast-foundation-unit/src/port.rs:3917-3921`).

## Memory, PC fallback and callback timing

Defined-start checks inspect concrete map membership, not callbacks
(`arch/arm/arm32/arm32Cpu.cpp:822-827`,
`arch/arm/aarch64/aarch64Cpu.cpp:1329-1334`). A current fetch reads all
sixteen ascending bytes, even when the filter will stop after a two-byte
instruction (`arm32Cpu.cpp:625-631`, `aarch64Cpu.cpp:636-642`). Missing
non-start bytes produce zero without creating cells. Read callbacks run
before their byte lookup; later mutations cannot change bytes already
captured (`arm32Cpu.cpp:592-600`, `aarch64Cpu.cpp:603-611`). Byte descriptor
address edits do not redirect this captured-address lookup. Existing Rust
`read_concretization_byte` preserves that distinction
(`rust/arm-context-core/src/lib.rs:715-721`).

The fetch base plus offset and local cursor plus decoded size both wrap
uint64 (`architecture.cpp:282-286` and the CPU area loops above). At memory
cursor zero, the CPU reads PC and labels the instruction with it
(`arm32Cpu.cpp:264-267`, `aarch64Cpu.cpp:381-384`); the next fetch is still
zero plus decoded size. Filter changes to PC or vector labels do not replace
the independent cursor. Filter memory writes/clears affect the next start
test and next captured fetch; filter Thumb changes affect later decoder
selection. ARM32 selects its decoder handle before a zero-address PC
callback (`arm32Cpu.cpp:258-270`) but assigns instruction Thumb afterward
(`:292-293`), preserving the existing live-mode nuance.

The filter itself is called directly, outside registered memory/register
callback dispatch (`architecture.cpp:287`): it does not create a new
suppression scope. Nested reads/decodes can dispatch ordinary callbacks
unless the same callback kind was already suppressed by the caller. Native
memory and register dispatch set suppression before invocation and clear it
only after normal completion (`src/libtriton/callbacks/callbacks.cpp:211-225`,
`:237-248`). A filter error reached through an active registered callback
can therefore leave that caller kind suppressed if it escapes; catching
the error inside the registered callback allows its normal cleanup. A
filter error at an ordinary owner entry does not by itself suppress a kind.

## Errors, retained state and IT

There is no catch/rollback in the native loop (`architecture.cpp:274-289`).
An escaping filter exception, fetch exception or decoder exception returns
no block, while previous Context memory, PC, Thumb, callbacks and IT changes
remain. Externally captured filter counters/observations also remain. A
filter can catch its own nested decode error and choose whether to continue;
the nested CPU state and suppression behavior follow the existing APIs.
Rust should propagate `Result<bool, String>` errors with `?`, not convert
them to false, catch panics as equivalent errors, or reset the Context.

ARM32 installs pending IT at IT decode and consumes a pending entry for
each non-IT decode before later operand conversion
(`arm32Cpu.cpp:310-344`). Returning true does not clear pending IT; neither
does filtering that IT instruction out of the vector. Clearing or editing
returned metadata cannot undo CPU IT progression. A second call and separate
probe instructions should observe pending state after both stopping and
errors. Decoded fields and hidden IT probes remain native decoder regression
evidence, not an independent ARM decoder implementation.

## Two copy boundaries and Thumb

Native append copies the local decoded instruction, and `BasicBlock(ret)`
copies the complete filtered vector a second time
(`architecture.cpp:285,289`, `basicBlock.cpp:20-22`). Instruction copy
construction does not run the default constructor, and its copy routine
omits Thumb (`arch/instruction.cpp:52-54`, `:74-100`). The appended copy's
Thumb is uninitialized. **Never inspect it in filter snapshots, return
snapshots, vector relocation probes or control decisions.** Default/local
instructions are initialized and ARM32 decoding writes local Thumb
(`instruction.cpp:20-48`, `arm32Cpu.cpp:292-293`), but that does not initialize
their copies.

Existing Rust clone policy safely initializes copied Thumb false (ADR-029;
`rust/ast-foundation-unit/src/port.rs:3597-3625`). Apply it to both copy
boundaries. This matters when a filter explicitly sets a working slot's
Thumb true: the final return copy must reset it false. Returning/moving the
working block directly would skip the second copy. The native returned
Thumb remains undefined even when the filter initialized its source slot;
test returned false directly in Rust without claiming native parity.

Raw Rust Vec edits have Rust move/allocation semantics, as already stated
on BasicBlock::instructions_mut (`rust/ast-foundation-unit/src/port.rs:3966-3969`).
Native vector erase assignment and reallocation do not imply identical
slot-Thumb behavior or capacities. Finite defined-field observations remain
exact; full graph/destructor/alias lifetime equivalence remains separate.

## Capacity, dependencies and proof boundary

The native overload has no instruction-count cap, timeout or automatic
control-flow stop (`architecture.cpp:278-287`). A filter may extend memory
or repeatedly clear the result. Tests must intentionally terminate through
true, an undefined next start or an ordinary error. Do not silently cap a
production loop or probe nontermination/allocator exhaustion.

Propose the prior unit's fallible one-slot working-vector growth after
successful decode and before append, with a documented Rust capacity error.
The final BasicBlock copy must also be explicit: either use the existing
standard allocation behavior of `BasicBlock::from_instructions`, or specify
an additional fallible top-level return-vector reservation. Both still leave
nested String/operand/graph clone allocations at their established standard
boundary. Exact allocation counts, capacities and native allocation error
text are outside the finite value contract. User approval should name this
choice before implementation.

Production needs only std and existing binding-free Context/Instruction/
BasicBlock cores. No new external production crate is required. Existing
Capstone remains a partial fit (Rust 5.0.6 versus pinned native 5.0.7; see
[the prior single-instruction checkpoint](../context-disassembly-unit/CHECKPOINT.md));
exact finite replay is required instead of arbitrary-opcode equality.
PyO3 and the native function-pointer trampoline are verification transport.

Meaningful implementation proof should exercise nullable-filter precedence,
true/false polarity, branch continuation, clear/erase/append/edit mutations,
cursor independence from edited sizes/labels and PC fallback, final-copy
Thumb policy, filter errors/retries, live mode/memory effects, owner/scoped
entry, nested separate-vector decoding and retained pending IT. A composition
using the same decoder proves orchestration, not decoder independence.

Active CPU lifecycle/reset/donor replacement, aliases to a suspended working
vector/current instruction, same active filter alias recursion, arbitrary
graph/destructor lifetimes, arbitrary opcodes, allocator exhaustion, ARM
execution/IR, solver and LLVM remain outside this bounded next unit. This
research introduces no source activation or speed claim.
