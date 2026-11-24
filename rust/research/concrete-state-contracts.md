# Concrete CPU-state replacement: primary-source constraints

Research only after ADR-081. No implementation or full-API equivalence is
claimed. Source pin: `0ff0315021c416995e169334b25eb84f818caaeb` in
`rust/oracle-native/triton-pinned/`. These findings explain why the next
small unit should be callback-scoped mode mutation instead.

## Public entry and exact sequencing

There is one public `Context::setConcreteState(Architecture& other)` entry,
with an ARM32 assignment branch and an AArch64 assignment branch. It first
compares architecture enums, then assigns the existing target CPU, then
calls all-memory concretization followed by all-register concretization.
It does not call `checkArchitecture` first. Mismatched enums report
`Context::setConcreteState(): Not the same architecture.`; two invalid
architectures reach `Context::setConcreteState(): Invalid architecture.`.
An invalid target with a valid donor therefore reports the mismatch.
Source: [context.cpp:449-479](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L449).

`Architecture` publicly accepts an optional `Callbacks*` and creates its
CPU with that pointer. `Context::getArchitecture()` returns an enum, not an
Architecture reference; the Context's Architecture member is private.
Sources: [architecture.hpp:48-64](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/architecture.hpp#L48),
[architecture.cpp:29-76](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/architecture.cpp#L29),
[context.hpp:71,116,240](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/context.hpp#L71).

## CPU assignment includes callback routing

Both CPU copy helpers assign `this->callbacks = other.callbacks`, followed
by exclusive-memory tags, concrete byte memory and register byte arrays.
The assignment operator calls this helper. AArch64 includes vector and
system registers. ARM32's helper does not copy `thumb`, Capstone handles
or IT-disassembly counters/conditions; assignment preserves the target's
values of those fields. A whole-struct Rust clone would change that
behavior. Native copy construction is a separate entry and should not be
used as an observation substitute for assignment.
Sources: [arm32Cpu.cpp:27-45,84-106,134-137](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/arm32/arm32Cpu.cpp#L84),
[aarch64Cpu.cpp:27-38,61-142,223-226](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp#L61).

The copied callback pointer remains associated with its original Context.
`Callbacks` stores a Context reference, and concrete dispatch invokes each
callback with that reference. Memory-read dispatch also refreshes LEA using
that same Context's symbolic engine. The destination CPU may therefore use
donor concrete callbacks and their suppression flags, even though the
destination Context's own callback container and symbolic engine remain.
Sources: [callbacks.cpp:17-23,211-297](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L211),
[aarch64Cpu.cpp:600-605,977-984](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp#L600),
[arm32Cpu.cpp:589-594,715-722](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/arm32/arm32Cpu.cpp#L589).

A null-callback donor disables concrete callback routing on the assigned
CPU. That does not erase the destination Context's callback container:
direct `Context::processCallbacks` still uses that container, as does the
symbolic engine initialized with the destination handler. A nonnull donor
can be constructed through public `Callbacks(Context&)` and
`Architecture(Callbacks*)`; the callback owner must outlive subsequent CPU
dispatch. Destroying a native callback owner first is a dangling-pointer
case, outside a safe behavioral contract.
Sources: [context.cpp:173-178,539-559,665-686](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L665),
and the constructor/copy/dispatch sources above.

## Symbolic and other state

The two final concretization calls directly drop array/byte/aligned owners
and register slots. They do not reconstruct the symbolic engine or reset
expression/variable counters. The surrounding setter contains no taint,
mode, path or AST-context replacement. Existing external expression and
reference owners continue to govern weak registry lifetime.
Sources: [symbolicEngine.cpp:101-115,155-158](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L101),
[symbolicEngine.hpp:65-90](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/symbolicEngine.hpp#L65).

## Rust boundary and blocker

Current `ArmContext` dispatches concrete callbacks through its own
container and suppression flags (`arm-context-core/src/lib.rs:90-96,
369-395`); `cpu.rs` contains callback-free CPU variants. No donor callback
owner identity/routing is represented. Adding only value copying plus the
new all-controls would silently lose valid native callback-pointer alias
behavior. A callback-free snapshot API would be a deliberately narrower
public domain, not the complete native setter.

Before proposing the full setter, design safe callback-owner routing,
owner lifetime and scoped reentry. Record null and nonnull donors, owner
identity, delayed registrations/removals, sticky suppression, donor LEA
refresh, target symbolic callbacks, destination-vs-donor physical state,
ARM32 preserved Thumb/IT state, exclusive tags, exact invalid/mismatch
errors, weak expiry and both clear domains. This is a separate concrete
plan requiring approval; no bridge should be generated on this research.
