# Context engine lifecycle and retained graph contracts

Primary source: Triton revision `0ff0315021c416995e169334b25eb84f818caaeb`,
retained in `rust/oracle-native/triton-pinned`. This is source research, not a
claim that native recordings or Rust equivalence have passed.

## Defined lifecycle transitions

- [Context construction](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:172)
  allocates shared Modes and AstContext even before architecture selection.
  Engine pointers remain null. Modes and AST representation queries therefore
  work before an architecture is selected.
- [initEngines](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:539)
  first checks architecture, then allocates a fresh symbolic engine, solver,
  taint engine, lifter and IR builder, and initializes register shortcuts.
  It retains the selected CPU, physical bytes/registers/exclusive tags,
  decoder/Thumb state, Modes, callbacks, callback suppression flags and the
  **same current AstContext**. It neither clears the CPU nor removes existing
  engines. Allocation-failure simulation is not established by these sources.
- [removeEngines](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:567)
  deletes engines only when architecture is valid, nulls the engine pointers,
  then always replaces AstContext with a fresh default-representation context
  sharing the original Modes, and clears register shortcuts. It leaves the
  architecture and CPU valid and leaves all physical state, decoder state,
  callbacks, Modes and suppression flags intact. Repeated removals replace AST
  again. Removal before architecture selection also replaces AST.
- [reset](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:591)
  is a complete no-op without a valid architecture. Otherwise its exact order
  is remove engines, initialize engines, clear architecture physical state,
  clear callbacks, clear Modes. Thus reset on an engine-less configured CPU
  restores engines and retains that CPU's decoder/Thumb state. Engine removal
  must not make `isArchitectureValid` false or prevent this reset.
- [setArchitecture](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:253)
  replaces the CPU first, then removes and initializes engines. A fresh CPU
  resets decoder/Thumb state and concrete callback provenance; engine init or
  removal alone must not do so.
  [Architecture selection/clear](../oracle-native/triton-pinned/src/libtriton/arch/architecture.cpp:53)
  makes the distinction explicit: clear invokes `cpu->clear()` on the same
  CPU and does not unset the architecture.

## Guard and partial-mutation order

- [Architecture reads and writes](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:358)
  require only architecture initially. Metadata lookup, concrete register and
  memory reads, memory-definition checks, concrete-memory snapshots and
  disassembly therefore remain available after engine removal. Clearing
  architecture or concrete memory also remains available.
- Physical setters write the CPU (including callbacks) **before** guarded
  symbolic concretization. After engine removal, a valid register/memory write
  succeeds physically and then returns
  `Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.`
  Preserve changed physical bytes/registers. Invalid value/operand errors or
  callback errors still occur before the symbolic guard. Empty memory-area
  writes do not enter the per-byte concretization loop and can succeed.
- [setConcreteState](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:449)
  checks architecture equality, assigns the CPU state and captured callback
  pointer, then calls guarded concretize-all-memory and concretize-all-register.
  With removed destination engines, assignment and callback provenance survive
  the NO_SYMBOLIC error. Its donor is an Architecture object and need not have
  live engines. Decoder/Thumb handling retains ADR-132's existing boundaries.
- [Symbolic guards](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:1027),
  [IR guards](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:620)
  and [all engine guards](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:198)
  depend on their respective engine pointer, independently of CPU validity.
  `buildSemantics`, including an empty block, reports the IR guard after removal;
  symbolic, taint and lifting APIs retain their distinct exact guard strings.
- [processing](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:602)
  checks architecture and disassembles, then directly dereferences `irBuilder`
  without `checkIrBuilder`. Processing an engine-less configured CPU is a
  native null dereference, not a defined error contract. Keep this crash out of
  the native in-process corpus. A safe Rust IR error is not native crash parity.
- [Memory-read callback dispatch](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:235)
  refreshes non-null LEA through `ctx.getSymbolicEngine()` after a hook returns.
  If the engines are absent at that point, NO_SYMBOLIC occurs after callback
  effects and leaves memory-read suppression set. Ordinary reads with no LEA
  can complete. Engine init/removal never resets suppression. Even
  [clearCallbacks](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:91)
  clears lists/defined only, not suppression flags.

## Retained ownership and direct repeated initialization

- [SymbolicEngine constructor/destructor](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:23)
  starts expression/variable IDs at zero, empty register/memory/array owners and
  a fresh PathManager. Removal releases its register/memory owners, but external
  shared expression/node/context handles can keep graphs alive. Retained old
  graphs continue to belong to their old AstContext; they must not be rebound
  to the newly installed one. Modes remain shared with all retained contexts.
- [Engine ownership fields](../oracle-native/triton-pinned/src/libtriton/includes/triton/symbolicEngine.hpp:75)
  use weak expression/variable maps but strong register and memory owners.
  `initEngines` on already-live engines overwrites raw pointers without deleting
  the previous objects: old strong owners survive as a native leak. Dropping
  the old Rust registry immediately can change visible variable-pool behavior.
  Faithful support for direct repeated initialization needs safe retention of
  displaced engine-owned graph state; it must not silently call remove first.
- [AstContext variable pool](../oracle-native/triton-pinned/src/libtriton/ast/astContext.cpp:1018)
  is keyed by canonical variable name and stores weak nodes. With a live old
  `SymVar_0` node in the unchanged context, creating the new ID-zero variable's
  node returns that **old node and its old variable/alias** if widths match.
  A different width throws `AstContext::variable(): Missmatching variable size.`
  A dead weak pool entry throws `AstContext::variable(): This symbolic variable is dead.`
  Removing engines first gives a new pool and avoids these collisions.
- [IR construction](../oracle-native/triton-pinned/src/libtriton/arch/irBuilder.cpp:25)
  recreates architecture semantics. AArch64's internal exception starts at
  NO_FAULT in its [constructor](../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp:248).
  Removing/reinitializing engines does not recreate the CPU, so it must not
  consume or clear Thumb IT decoder state.
- [AST representation facade](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:637)
  forwards directly to current AstContext, even with absent engines or CPU.
  [Representation implementation](../oracle-native/triton-pinned/src/libtriton/ast/representations/astRepresentation.cpp:23)
  defaults to SMT mode 0; mode IDs 0/1/2 are accepted and values >=3 fail without
  changing mode. Init retains mode; remove/reset/reselection install mode 0.
  Old contexts retain their own selected mode. Existing lifter error paths may
  change the current representation, under their already recorded contract.

## Suggested coherent implementation and evidence boundary

Keep CPU selection independently representable from live engine availability.
The existing `Option<Configured>` can remain the live-engine owner while a
detached CPU slot holds physical state after removal; common CPU accessors
must handle both locations. Audit all facade methods which currently infer
engine readiness from `state.is_some()` or require `state()` merely to access
CPU. Do not replace symbolic/taint/IR/lifter guards with architecture checks.
Safe displaced-engine retention is required if direct live init is covered.

One capability can deliver init/remove/reinit, representation access, retained
graphs and the ARM execution callers that use the restored engines. Acceptance:
seed physical 37 and symbolic/taint/path state; remove engines; inspect and
modify physical state while observing native errors; reinitialize; execute an
ARM/AArch64/Thumb arithmetic workload against preserved input and fresh analysis
state, preserving retained old graphs. Also cover repeated removal, empty owner,
reset/reselection, direct live init variable collisions, callbacks and decoder IT
state. Use a native C++ observer because Python does not expose init/remove.

Under ADR-112, these defined sequences need no new compatibility decision.
Do not claim allocation-failure behavior, arbitrary native destruction/reentry
or processing-through-null-pointer equivalence. Engine destruction during an
active symbolic/IR call may delete the suspended receiver; existing lifecycle
boundaries still apply. Safe scoped lifecycle operations from ordinary concrete
callbacks can be characterized without asserting general self-destruction
semantics. Solver/LLVM functionality and new targets remain separately scoped.
