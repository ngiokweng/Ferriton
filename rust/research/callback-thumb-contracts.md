# Callback-scoped Thumb state: primary-source contracts

Research checkpoint: 2026-11-24. Native source is Triton
`0ff0315021c416995e169334b25eb84f818caaeb`; all native paths below are
relative to `rust/oracle-native/triton-pinned/`. These are source-derived
contracts and a recommended boundary, not new measured equivalence claims.

## Selected unit

Add only `CallbackContext::is_thumb(&self) -> bool` and
`CallbackContext::set_thumb(&mut self, thumb: bool)` delegates to their
existing owning `ArmContext` methods. The getter reports the actual current
CPU flag during a callback; the setter has unit return and changes that flag
immediately for ARM32. Neither operation requires a configured architecture,
dispatches callbacks, recreates a CPU/engine, clears registrations, changes
suppression or changes the program counter.

The native call chain is explicit:

- `src/libtriton/context/context.cpp:319,324`: `Context::isThumb` and
  `Context::setThumb` delegate directly to `Architecture` without a
  `checkArchitecture` call.
- `src/libtriton/arch/architecture.cpp:125,132`: an unconfigured getter
  returns false; its setter does nothing. Configured calls delegate to the
  existing CPU.
- `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:780,785`: the ARM32 getter reads
  `thumb`; the setter assigns the supplied Boolean. No PC normalization or
  decoder initialization happens in either method.
- `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:1286,1292`: AArch64 always
  returns false and its setter is a no-op.
- Current Rust equivalents already exist in
  `rust/arm-context-core/src/lib.rs:204,210` and dispatch through
  `rust/arm-context-core/src/cpu.rs:50,54`. ARM32's actual field access is in
  `rust/arm32-unit/src/port.rs:459,463`; AArch64's query is at
  `rust/aarch64-unit/src/port.rs:499`.

These operations retain the active CPU, engine and callback anchor. Their
implementation therefore introduces none of the owner-replacement hazards
described below. All five callback signatures can use them. Explicit native
symbolic callback dispatch permits observing the unconfigured false/no-op
contract without invoking an undefined symbolic engine
(`src/libtriton/context/context.cpp:670`); distinguish that API from
solver-free simplification, which needs a symbolic engine.

## Ordering that needs characterization

The highest-value interaction is an ARM32 PC write whose callback changes
Thumb. `Arm32Cpu::setConcreteRegisterValue` validates the numeric range,
dispatches the register-write callback, then chooses and executes the PC
branch (`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:716,720,738`). The branch
reads the current Thumb flag after callback completion. An odd requested PC
sets Thumb true when it is currently false; an even requested PC never
implicitly clears Thumb. In either case the stored PC is `pc & ~1`.
Consequently:

- A callback that sets false followed by a successful odd PC write ends in
  Thumb true; the callback-local query must first have observed false.
- A callback that sets false followed by a successful even PC write remains
  false. A callback that sets true remains true for odd and even writes.
- A callback exception commits its explicit flag change but skips the
  pending native PC write. The concrete callback kind remains suppressed;
  a later retry can commit a PC write without calling that callback.
- If a later callback changes the flag again, the PC branch uses that later
  value. A symbolic null result commits earlier flag changes before the
  null-node error, without concrete suppression.

The Rust owning write path already validates, dispatches, then writes and
concretizes (`rust/arm-context-core/src/lib.rs:462`); its CPU PC assignment
uses the same odd-PC rule (`rust/arm32-unit/src/port.rs:127`). Do not change
those algorithms as part of exposing the scoped delegates.

Concrete dispatch order and sticky error flags come from
`src/libtriton/callbacks/callbacks.cpp:210,236,259,282`. Symbolic replacement
and the exact null error come from that file at line 193. Memory-read LEA
refresh occurs after successful callbacks and before resetting suppression
at lines 223-226. A Thumb setter introduces no extra LEA refresh or callback;
retain all existing ordering. Same-kind concrete recursion stays suppressed,
cross-kind recursion remains available, and symbolic recursion is bounded by
the caller. Toggling the flag does not change these rules.

Recommended native matrix: both configured ARM targets plus unconfigured
explicit symbolic dispatch; all five kinds; initial true/false; either of
two callback positions; repeated set/get; true/false and toggled values;
successful return, callback exception and symbolic null; same/cross-kind
nesting; actual odd/even PC write success, failure and retry. Query actual
owning state after dispatch and actual callback-local state at every setter.
Retain representative physical, symbolic, taint, mode, AST, ID and capture
observations to ensure the delegates do not clear unrelated state. Do not
reuse ADR-091's cached Thumb trace fields as new in-callback measurements.

ARM32 clear does not assign Thumb or IT decoder state
(`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:109`); construction initializes
both (`:27`). Direct setters likewise do not assign IT fields. This is
source evidence only unless the new matrix includes an actual multi-step IT
decode witness. The scoped view has no decoder entry point: instruction
execution and a new decoder facade remain separate work.

## Why lifecycle replacement was not selected

Owning reset and architecture reselection already exist and are replayed by
the ten native/Rust lifecycle cases in `rust/context-callback-unit/`.
The fixture's `lifecycle` method at
`rust/context-callback-unit/src/port.rs:370` covers clear, reset, same-target
selection, cross-target selection and invalid selection for both CPUs.
It retains an old AST constant and checks mode/state/Thumb effects. The
presence of these finite cases does not establish arbitrary owner lifetimes.

The native contracts are distinct:

| Operation | CPU | Engines and AST | Modes | Callbacks | Concrete suppression |
| --- | --- | --- | --- | --- | --- |
| Unconfigured reset | Absent | Preserved | Preserved | Preserved | Preserved |
| Configured reset | Same CPU, physical values cleared | Recreated, IDs restart | All cleared | All erased | Preserved |
| Successful reselection | New CPU, even for same target | Recreated, IDs restart | Preserved | Preserved | Preserved |
| Unsupported target | Preserved | Preserved | Preserved | Preserved | Preserved |

Sources: `src/libtriton/context/context.cpp:253,539,567,591`;
`src/libtriton/arch/architecture.cpp:53,75`;
`src/libtriton/callbacks/callbacks.cpp:91` and constructor `:17`;
`src/libtriton/modes/modes.cpp:16,53`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:23,39`.
Reset clears every mode including default-on PC tracking; it does not
construct a new `Modes` instance. Reset preserves ARM32 Thumb, IT fields and
both CPUs' exclusive tags because CPU clear only clears physical
registers/memory (`arm32Cpu.cpp:109`, `aarch64Cpu.cpp:142`). A new CPU starts
with its constructor defaults and empty tags. Invalid target selection
throws before replacing the CPU (`architecture.cpp:63`). Allocation and
Capstone initialization failures are separate, unmeasured failure domains.

The native callback object survives reset/reselection, and its four concrete
flags are only initialized by construction or changed by successful dispatch.
`clearCallbacks` clears the five lists and `defined`, not the four flags.
Thus an exception-induced suppression flag survives owning reset or
reselection, including after new callbacks are registered. Current Rust
`reset`, `replace_engines` and `clear_callbacks` likewise do not reset
`suppressed` (`rust/arm-context-core/src/lib.rs:159,168,399`).

Native `removeEngines` deletes raw engine owners and replaces the AST context.
AST nodes hold shared AST contexts
(`src/libtriton/includes/triton/ast.hpp:106`); variable nodes hold shared
variables (`:883`), and reference nodes hold shared expressions (`:794`).
The engine expression/variable registries themselves are weak maps
(`src/libtriton/includes/triton/symbolicEngine.hpp:74,77`), whereas register
and memory roots own expressions (`:80,84,87,90`). An externally retained
node/expression can therefore keep its old context alive after engine
replacement. The old AST's weak-node value mapping is separate from the new
AST mapping (`src/libtriton/includes/triton/astContext.hpp:61`;
`src/libtriton/ast/astContext.cpp:1064,1075,1105`). Reused numeric variable
IDs do not imply a shared value map. Cross-context old-variable operations
need separate, explicit cases; the current retained constant does not prove
their semantics.

Active scoped lifecycle exposure is blocked pending a separate design and
explicit policy decision. Reset erases the lists whose native range loops
hold references/iterators (`callbacks.cpp:91,196,218,246,269,292`), and both
reset/reselection delete engines while engine methods may be suspended on
the stack. Reselection replaces the CPU while its concrete access method may
still be active (`architecture.cpp:53`; ARM32 access methods at
`arm32Cpu.cpp:635,716`). These paths can invalidate active native objects or
anchors; an apparently successful sample is insufficient evidence of defined
behavior. ADR-089's safe Rust active-registration-clear rule does not grant a
native lifecycle equivalence claim or decide how suspended engines should
resume. Do not call those paths in the new observer or add lifecycle
delegates to `CallbackContext` in this unit.

Donor `setConcreteState` is another distinct contract. It assigns CPU state
and then concretizes memory/register owners
(`src/libtriton/context/context.cpp:449`), and CPU assignment copies the
donor callback pointer (`arm32Cpu.cpp:84`, `aarch64Cpu.cpp:61`). It needs a
separate donor-routing/ownership design, not a generic CPU clone added while
exposing Thumb access.

## Boundary and dependency recommendation

The proposed production change is two scoped delegates and concise
owning/scoped API docs. It needs no new crate, unsafe code, wrapper policy,
owner replacement or source-language activation. Build a new pinned native
observer and independent source-derived model before recording a new
verification adapter. Preserve every previous case/generated binding and
unprojected historical evidence. After approval, record before production
edits, require exact diff and gate, and add binding-free tests that observe
the actual flag in callbacks and after PC writes. Report scenario transport
benchmark timings only as such.

Keep existing owning lifecycle/CPU algorithms; block active lifecycle
replacement; defer donor CPU copying, decoder/IT expansion, BasicBlock
simplification, segment arithmetic, execution/IR, solver and LLVM. The new
unit must not imply full engine/destructor lifetime equivalence.
