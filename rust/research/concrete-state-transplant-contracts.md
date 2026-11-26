# Context concrete state transplant and inspection

Primary source: pinned Triton revision
`0ff0315021c416995e169334b25eb84f818caaeb` in
`rust/oracle-native/triton-pinned`. Native paths below are relative to that
directory; Rust paths are relative to `rust/`. This is source research, not a
new recording or a claim of implemented parity.

## Remaining capability

The owner and scoped Context already expose expression symbolization
(`arm-context-core/src/concolic.rs:179`), expression removal
(`arm-context-core/src/lib.rs:1440`), symbolic assignment, taint propagation,
path inspection and deterministic Python/SMT export. The useful remaining
solver-free Context gap is importing a concrete machine state and inspecting
the architecture/register/memory inventory needed to drive it.

Implementation boundary for ADR-132: deliver transplant, sparse physical memory
and exclusive-tag inspection with ARM consumers. Broader architecture metadata
forwarding remains inventory work, including the GPR/count distinctions below.

Keep DOT open: its output contains actual node addresses and pointer-sorted
collections, plus retained lifter history. The existing exact-output decision
does not authorize inventing stable DOT IDs or a normalization. See
`research/symbolic-trace-export-contracts.md:130` and native
`src/libtriton/engines/lifters/liftingToDot.cpp:42,421,433`.

## Transplant order and errors

`src/libtriton/context/context.cpp:448-484` implements
`Context::setConcreteState(Architecture& other)`:

1. Compare the two architecture discriminants, without first calling an
   architecture/symbolic guard. Any mismatch, including configured versus
   unconfigured in either direction, throws exactly
   `Context::setConcreteState(): Not the same architecture.`
2. Both unconfigured reach the switch default and throw exactly
   `Context::setConcreteState(): Invalid architecture.`
3. For matching ARM32/AArch64, assign the source CPU into the existing
   destination CPU.
4. Call `concretizeAllMemory()`, then `concretizeAllRegister()` on the
   destination symbolic engine.

The comparison errors are `exceptions::Engines`, not the Context architecture
error. Ordinary configured contexts necessarily have the corresponding engines.
Neither pre-copy error changes physical values, callbacks or symbolic state.

No Python `setConcreteState` binding exists in the pinned
`src/libtriton/bindings/python/objects/pyTritonContext.cpp`; a small C++ observer
is required to characterize the actual API. Preserve any Python missing-method
observation separately rather than substituting an invented binding.

## What CPU assignment copies

ARM32 `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:91-117,135-138` copies the
callback pointer, sparse memory, exclusive-memory tags and raw r0-r12, SP,
LR, PC and APSR bytes. AArch64
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:63-145` copies the callback
pointer, sparse memory, tags, all X/Q storage, SP/PC/SPSR and all system-register
storage. AArch64 `operator=` forwards to this copy routine.

Neither CPU copy calls concrete read/write callbacks. It performs no PC-mode
selection, physical write validation, instruction execution or AST allocation.
Source and destination physical maps remain independent after the copy.

**ARM32 decoder state remains the destination's state.** `copy` does not assign
`thumb`, IT count/index/conditions or Capstone handles. Their initialization is
in the constructor at `arm32Cpu.cpp:28-40`; they are absent from `copy`.
Importing a Thumb source into an ARM target therefore leaves ARM mode, while
importing an ARM source into a Thumb target leaves Thumb mode and the target's
in-progress IT state. Copying the raw PC does not infer Thumb from its low bit.

The existing `Arm32Cpu::concrete_snapshot`
(`arm32-unit/src/port.rs:282`) intentionally creates **fresh** decoder state
for block simplification. Do not replace the destination with that snapshot:
add a copy-into-existing-state operation which updates only physical storage,
memory and exclusive tags. Preserve the existing snapshot contract and tests.

## Symbolic, path, taint and ownership effects

`src/libtriton/engines/symbolic/symbolicEngine.cpp:111-115,154-158` implements
the final two concretization calls. Memory concretization clears the current
array root, byte-owner table and aligned-owner cache. Register concretization
clears every register owner. It does not emit per-byte array STOREs or invoke
callbacks. Reuse the production registry's existing bulk concretization methods
after physical copy, rather than invoking Context setters per register/byte.

The destination's AST context, variable registry/values, expression ID sequence,
path constraints, taint membership, modes, symbolic simplification callbacks and
instruction fault state are not copied from the source. They remain destination
state. Removing the old memory/register owners can expire weakly registered
expressions; independently retained handles and path/reference ownership remain
effective. Source symbolic owners are not imported. Test subsequent expression
allocation and surviving/expired handles rather than assuming registry size is
unchanged.

## Callback origin and safe Rust ownership

The copied CPU callback pointer points at the **source CPU's existing callback
object**, which need not be the source Context's own callback object after an
earlier transplant. Thus A-to-B followed by B-to-C routes C's concrete accesses
to A's callbacks; copying B's callback registrations would be wrong. Changes to
A's registrations after either copy remain visible. Suppression and callbacks'
Context argument belong to A, while the actual CPU read/write belongs to C.
Symbolic simplification still uses C's own callback object.

The current `ArmContext::concrete_callback_owner` and donor routing
(`arm-context-core/src/lib.rs:781,887`) already model the essential split for
block simplification. A typed public transplant can retain a shared donor
`Rc<RefCell<ArmContext>>`, flattening an existing donor owner to the true callback
origin. Use fallible borrowing before mutation, preserve the current donor LEA
refresh semantics, and avoid copying callback Vecs. Keeping the source alive is
a safe ownership boundary: native use after donor destruction is a dangling
pointer, not an observable success contract. Explicitly describe rejected
reentrant borrow conflicts; never introduce unsafe pointer borrowing to mimic
native lifetime undefined behavior. Native self-assignment still concretizes
all destination owners, so account for a self-source path if the Rust API can
represent it, without constructing an Rc cycle.

The callbacks pointer is overwritten even if the donor currently has no
registered callbacks. Do not condition donor routing on current callback count;
later source registrations must become active on the destination. A later
ordinary architecture replacement creates a CPU with its owning Context's
callback pointer (`src/libtriton/arch/architecture.cpp:54-75`), and must reset
any transplanted callback origin. Clearing architecture values does not replace
that pointer (`architecture.cpp:78-82`).

## Inspection contracts

Native Context forwarding is at `context.cpp:231-379`; Architecture behavior is
at `src/libtriton/arch/architecture.cpp:34-233,389-415`.

| Query on an unconfigured Context | Native result |
| --- | --- |
| Valid architecture | false |
| Architecture enum | ARCH_INVALID |
| Flag/register/register-valid predicate (ID or Register overload) | false |
| GPR bytes, GPR bits, number of registers | 0 |
| Endianness | `Architecture::getEndianness(): You must define an architecture.` |
| Parent register lookup (ID or Register) | `Architecture::getParentRegister(): You must define an architecture.` |
| NOP instruction | `Architecture::getNopInstruction(): You must define an architecture.` |
| All-register, parent-register or concrete-memory enumeration | `Context::checkArchitecture(): You must define an architecture.` |

The existing owner `gpr_bit_size()` currently returns its generic Context guard
when unconfigured (`arm-context-core/src/lib.rs:587`), whereas the native
`Context::getGprBitSize` forwards to the zero-returning architecture method.
Record this gap before correcting it as part of introspection.

Configured CPUs report little endian. `numberOfRegisters()` is
`ID_REG_LAST_ITEM`, the global enum bound, **not** the count of registers in the
architecture's map (`arm32Cpu.cpp:165-167`, `aarch64Cpu.cpp:269-271`). Register
predicates inspect IDs, not the supplied Register's other metadata.
`getParentRegister(Register)` looks up the supplied parent field directly;
the ID overload first resolves the actual register and then its parent
(`arm32Cpu.cpp:229-235`, `aarch64Cpu.cpp:349-355`). Do not replace one overload's
behavior with the other for caller-constructed metadata.

Register sets: `arm32Cpu.cpp:189-205` returns GPR-width rows and flag rows;
`aarch64Cpu.cpp:293-325` skips V aliases and includes X-width GPRs, SPSR,
128-bit Q storage, flags and system registers. Native pointer/unordered-map
iteration is not an identity contract; existing corpus observers sort metadata
by numeric ID, so preserve membership and document the Rust collection order.
Concrete-memory enumeration returns only defined sparse bytes, without read
callbacks or implicit zero-byte insertion.

`Architecture::getNopInstruction` returns a raw static Instruction copy:
AArch64 NOP, ARM32 ARM NOP, or Thumb NOP according to the **destination** mode.
It does not disassemble or execute that instruction. Reuse the raw-instruction
construction already used by block simplification.

## Characterization and affected checks

Record both architectures and unconfigured/mismatched combinations; different
source/destination values, missing bytes, wrapping addresses, flags, SIMD/system
storage and exclusive tags; each Thumb pair and active destination IT state;
symbolic scalar/aligned/array owners and retained expressions; modes, variable
values, paths and taint before/after; donor callback identity, later registration,
failure/suppression, memory LEA refresh and chained donor origins; architecture
replacement after transplant; owner and scoped callers. The usable acceptance
scenario imports a physical register/memory state into a separately symbolized
Context, executes a small ARM program, and verifies imported concrete values
and cleared symbolic membership while destination taint/path/input state stays
observable.

Production dependencies are the existing CPU, architecture-values, AST,
callback and mode cores. No solver, LLVM, new crate or native runtime is needed.
CPU copy additions affect both CPU gates and block simplification. Context
callback-origin changes affect concrete callbacks, lifecycle/replacement, LEA,
symbolization, concolic updates and instruction execution/assignment, so include
their retained corpora and public tests before the full ADR-112 milestone.

## Suspended register reads during architecture replacement

Native `aarch64Cpu.cpp:646-654` and `arm32Cpu.cpp:635-643` dispatch GET callbacks
before reading physical storage from the CPU. Architecture replacement
(`architecture.cpp:59-79`) replaces its owning unique_ptr while a call may be
suspended. Access through a destroyed native CPU has no general defined lifetime
contract. The finite observer retains the copied value in repeated runs when it
replaces that CPU inside a register-read hook.

Rust snapshots the physical CPU for that pending register read at replacement,
then completes the read against the snapshot. This matches the finite
observations and safely retains required data. It is a safe Rust lifetime
extension, not proof of native parity for arbitrary replacement/reentry aliases.
Other suspended-alias boundaries remain unchanged. A callback error releases its
pending read frame before returning. Native reset clears the same physical CPU;
setArchitecture allocates a replacement, so their paths must remain distinct.

The native fixture also observes donor-side LEA refresh: after transplanting a
third CPU into the donor, the target's captured memory callback still belongs to
the first donor, whose base register is now zero. Refresh selects target physical
address zero, which contains an explicitly defined zero byte. The target ARM
arithmetic therefore adds zero rather than the original memory word five. This
is a donor callback effect, not shared physical storage.
