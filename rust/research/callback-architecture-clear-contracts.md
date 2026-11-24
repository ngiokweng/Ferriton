# Callback-scoped architecture clearing: primary-source contracts

Research for one bounded candidate after ADR-089. This document describes
source-derived contracts and proposed probes; it does not claim newly
recorded native cases, a new Rust implementation or full API equivalence.
The original source is pinned at
`0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned/`.

## Entry point and ownership

`Context::clearArchitecture()` first calls `checkArchitecture()`, then
`Architecture::clearArchitecture()`, which calls the existing CPU's
`clear()`. It does not change the architecture enum or replace/delete the
CPU, AST context, engines, callback container or shared modes. The Context
entry therefore reports
`Context::checkArchitecture(): You must define an architecture.` for an
unconfigured Context, before any clearing. The lower Architecture error is
not the observable error from that public Context entry.

Sources: [context.cpp:246-265](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L246),
[architecture.cpp:75-79](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/architecture.cpp#L75).

Both ARM clear implementations empty concrete byte memory and zero physical
register byte arrays. They do **not** clear `exclusiveMemoryTags`. ARM32
also leaves `thumb`, IT instruction count/index/pattern/conditions and
Capstone handles untouched. Those fields are initialized separately by
construction. AArch64 zeroes its scalar/vector/status/system register
storage. This is physical clearing, not symbolic concretization: the clear
entry contains no registry, variable, path, taint, mode or ID mutation.
Retained symbolic AST/variable values can consequently diverge from the
new zero concrete values until another API explicitly synchronizes them.

Sources: [arm32Cpu.cpp:27-38](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/arm32/arm32Cpu.cpp#L27),
[arm32Cpu.cpp:109-131](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/arm32/arm32Cpu.cpp#L109),
[aarch64Cpu.cpp:142-220](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp#L142),
[ARM32 exclusive access:790-814](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/arm32/arm32Cpu.cpp#L790),
[AArch64 exclusive access:1297-1321](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp#L1297).

## Clearing during dispatch

All five native callback overloads pass their existing Context by reference.
The clear entry changes neither the callback lists nor that Context/CPU's
identity. In the bounded scenario where the callback only clears physical
architecture state, its active callback iterator remains valid. There is
no erased-anchor policy to invent for this operation. This differs from
clearing callback registrations. Arbitrary additional callback-list,
engine-lifecycle or self-destructive mutations need their own analysis.

Concrete dispatch sets its kind's suppression flag before invocation and
resets it only after successful callback work. Clearing architecture state
does not touch those flags. A callback error after a successful clear keeps
the physical clear committed and retains the usual sticky suppression.
Same-kind nested concrete access remains suppressed; other kinds can still
dispatch. Symbolic dispatch has no concrete suppression flag: it reinjects
each returned node, rejects null before invoking the next callback, and
propagates exceptions. Clearing architecture state alone does not erase
later registrations or terminate any of these loops.

Sources: [callbacks.cpp:193-303](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[Context callback wrappers:665-688](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L665).

CPU reads dispatch before consulting physical memory/register storage.
Therefore, after successful callbacks that only clear, a concrete read sees
the cleared storage. CPU writes validate before dispatch and commit the
requested write after successful callbacks. Thus a callback's clear is
committed even when that callback subsequently throws, while the pending
write is not committed on that failure. On success the pending write follows
the clear and may make its target nonzero again. Area operations dispatch
per byte; a later clear can erase bytes written in earlier iterations.

Context writes subsequently concretize their written register or memory
range; `clearArchitecture` itself does not do so. ARRAY concretization can
introduce its already established callback/error behavior after the physical
write. A bounded first fixture may keep ARRAY disabled, but must state that
coverage limit explicitly.

Sources: [ARM32 reads:592-667 and writes:671-776](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/arm32/arm32Cpu.cpp#L592),
[AArch64 reads:603-646](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp#L603),
[AArch64 writes:933-984](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp#L933),
[Context writes:390-445](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L390),
[array concretization:138-150](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L138).

## Memory LEA refresh and failures

After each successful memory-read callback, an operand with a LEA receives
the existing `initLeaAst(mem)` refresh before memory-read suppression resets.
Clearing physical registers changes concrete-backed terms in that refresh;
retained symbolic register owners still supply their existing ASTs.
`getRegisterAst` follows its usual concrete-read callback path, so register
callbacks can run during refresh and can themselves clear state. The header
declares `initLeaAst(mem, bool force=true)`, so this callback refresh replaces
both the LEA AST and numeric address, including an address that was already
nonzero. Only an explicit `force=false` call preserves an existing nonzero
numeric address; that branch is not the callback refresh default.

A memory callback exception prevents refresh. A refresh error propagates
before suppression resets and before the next memory callback. A successful
physical clear is not rolled back by either error. Symbolic null and the
unconfigured architecture error retain their original stage and wording.

Sources: [callbacks.cpp:219-225](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L219),
[getRegisterAst:928-958](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L928),
[initLeaAst:1262-1307](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L1262),
[default force flag: symbolicEngine.hpp:305](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/symbolicEngine.hpp#L305).

## Existing Rust boundary and proposed implementation

`ArmContext::clear_architecture` already validates configured state and
delegates to `Cpu::clear`. The latter selects the existing ARM core's clear
method. Both cores retain exclusive tags; ARM32 retains Thumb and IT state.
Their synthetic verification callback counters are private CPU-adapter
transport; ArmContext dispatch uses its separate callback container.
`CallbackContext` currently exposes no architecture-clear delegate.

Sources: `arm-context-core/src/lib.rs:152-155,1320-1340`,
`arm-context-core/src/cpu.rs:46-48`, `arm32-unit/src/port.rs:210-214,544-546`,
`aarch64-unit/src/port.rs:250-254,580-582`.

Propose exactly `CallbackContext::clear_architecture(&mut self) ->
Result<(), String>` delegating to the existing owner, with concise owning
and scoped docstrings. Keep CPU clear, storage, cursor rules, engines,
suppression and dependencies unchanged unless frozen native evidence
demonstrates a concrete bug requiring a separately explained correction.
Native active clear is recordable for this physical-clear-only contract;
it need not use ADR-089's Rust-only active callback-registration-clear policy.

The planning observer can query exclusive tags through native getCpuInstance,
while ArmContext exposes no corresponding setup/query. Preserve that native
probe as its own evidence domain. Before future unit recording, explicitly
project only that snapshot field out in a new reference and check the same
projection of frozen observations. The Context bridge must not synthesize a
tag constant. Separate tests may seed/query real Rust CPU cores without
claiming to query ArmContext's private tagged state. See ADR-090's concrete
plan for the exact projection and preservation boundary.

## Suggested native fixture matrix and boundaries

Record before implementation, using actual native callbacks and queried
state rather than a Rust implementation as the expected-output model:

- Both ARM targets; all five callback kinds; one/two registrations;
  first/second callback clears once/twice; success, throw and symbolic null.
  Include unconfigured direct symbolic dispatch with clear error caught
  inside the callback and with the error propagated.
- Trace concrete reads, pending register/scalar-memory writes and finite
  per-byte area operations before/after clear and retry. Distinguish the
  retained symbolic seed owners from ordinary target-write concretization.
  Record same-kind suppression and bounded cross-kind nested operations.
- Observe exact AST-context and retained node identity/evaluation, selected
  expression/variable owners and allocation counters, mode mask, taint,
  physical bytes/registers, callback execution order and live captures.
  Temporary observation copies must die before later callback boundaries.
- Include actual LEA-bearing read operands: concrete and symbolic bases,
  fixed nonzero/zero addresses, register callbacks during refresh,
  callback failure before refresh and register-read failure during refresh.
- Include native exclusive-tag survival on both targets and ARM32 Thumb
  and pending IT-disassembly survival. The current ArmContext facade does
  not expose exclusive tags or disassembly, so plan a separate retained
  CPU-core/native probe rather than silently expanding production APIs.
- Strict malformed transport and JSON variants remain verification-only;
  the candidate adds no regex or dependency replacement.

No source-level blocker was found for the narrow delegate. Native cases and
the independent model still need to establish the selected scenarios. Keep
reset, architecture reselection and `setConcreteState` separate:
`setArchitecture` replaces the CPU and removes/recreates engines; `reset`
removes/recreates engines and clears registrations/modes. Their active-stack
lifetimes differ materially. CPU-state assignment additionally copies donor
callback pointers as documented in `concrete-state-contracts.md`.

Sources: [setArchitecture:253-259](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L253),
[CPU replacement:53-71](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/arch/architecture.cpp#L53),
[engine lifecycle/reset:539-599](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L539).

Arbitrary graph/registry/path-owner destruction, destructor reentry,
unbounded recursion, allocation/ID overflow and invalid metadata are not
established by this source review or a finite callback matrix. Segment
arithmetic, BasicBlock simplification, instruction execution/IR, solver and
LLVM also remain outside this candidate.
