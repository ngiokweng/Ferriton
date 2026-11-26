# Explicit concrete callback dispatch and lazy inputs

Primary-source contract research for ADR-136, 2026-11-26. Native source pin:
`0ff0315021c416995e169334b25eb84f818caaeb`, retained in
`rust/oracle-native/triton-pinned/`. These findings specify behavior to record;
source inspection alone does not establish differential parity.

## Public entry and guards

Context exposes memory and register read callback overloads at
[context.hpp:332](../oracle-native/triton-pinned/src/libtriton/includes/triton/context.hpp:332)
and [context.hpp:335](../oracle-native/triton-pinned/src/libtriton/includes/triton/context.hpp:335).
Their implementations only consult the Context's own `callbacks.isDefined()`
and then forward to that container
([context.cpp:678](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:678),
[context.cpp:685](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:685)).
They perform no architecture, CPU, symbolic-engine or operand-validity check,
and do not perform a physical read or symbolic concretization. Unconfigured
Contexts and invalid/default register metadata can therefore dispatch an
otherwise valid callback. Callback code remains free to request operations
that have their own guards.

The guard means **any registered callback**, rather than a callback of the
requested kind. With no callbacks, every kind is a no-op. Once a callback of
any kind exists, the memory overload accepts only GET_CONCRETE_MEMORY_VALUE
and the register overload only GET_CONCRETE_REGISTER_VALUE; all other kinds
raise exactly `Callbacks::processCallbacks(): Invalid kind of callback for
this C++ polymorphism.` even if their own target list is empty. The global
flag is initialized false and updated by registration/removal/clear;
`isDefined()` returns it
([callbacks.cpp:17](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:17),
[callbacks.cpp:333](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:333)).
Kind validation occurs before the per-kind suppression test
([callbacks.cpp:211](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:211),
[callbacks.cpp:237](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:237)).

## Local ownership versus copied-CPU routing

Direct Context dispatch always uses the receiver's callback container, even
after `setConcreteState` copied a donor CPU's callback pointer. CPU physical
reads then use the donor's callback container and owner instead. Copying
physical state must not redirect the new explicit facade to that donor.
Native CPU assignment and routing evidence is collected in
[concrete-state-contracts.md](concrete-state-contracts.md) and
[concrete-state-transplant-contracts.md](concrete-state-transplant-contracts.md).
The explicit implementation itself makes the local ownership unambiguous:
`this->callbacks.processCallbacks(...)` at the two Context entries above.

## Suppression, reentry and failures

The memory dispatcher checks `mload`, then iterates the current callback list.
For each callback it sets `mload=true`, calls it with the original Context and
the supplied memory object, optionally refreshes that object's LEA, and only
then clears `mload`
([callbacks.cpp:211-235](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:211)).
Same-kind recursive explicit dispatch is suppressed; register callbacks can
still run from memory callbacks and vice versa. Exceptions propagate without
clearing suppression, preserving completed user mutations and preventing
later same-kind callback calls, including after registration/removal/clear.
The register dispatcher has the same sequence without LEA refresh
([callbacks.cpp:237-258](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:237)).

Registration mutation uses the same live native lists as ordinary physical
reads; reuse the existing callback traversal and its characterized lifetime
boundaries rather than taking a snapshot. An erased active native iterator
is outside the ordinary-return parity domain already retained by the port.

## LEA refresh and partial state

After **each successful memory callback**, only when `mem.getLeaAst()` is
nonnull, native dispatch calls the receiver's checked `getSymbolicEngine()`
and its `initLeaAst` with the same memory object. A callback can install a LEA
and alter concrete base/index registers before refresh. The recalculated LEA
and address are visible to later callbacks and the caller. No callback means
no refresh, even when a LEA is already present. A callback failure skips its
refresh; a refresh failure retains prior callback effects and sticky `mload`
([callbacks.cpp:220-225](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:220)).
An unconfigured Context can run a callback with no LEA, but a successful
callback followed by nonnull LEA refresh fails at `Context::checkSymbolic()`
([context.cpp:204](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:204),
[context.cpp:713](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:713)).
Do not introduce an eager architecture check into explicit dispatch.

## Capability and verification impact

Deliver owner/scoped `process_memory_callbacks(kind, &mut memory)` and
`process_register_callbacks(kind, &register)` together, sharing the existing
local memory dispatcher and local register traversal. The acceptance caller
injects lazy external register input 37 and memory operand 5, then executes
a load/add/store program producing 42 on AArch64, ARM and Thumb. Explicit
dispatch itself must leave physical/symbolic state untouched when callbacks
only inspect arguments; mutations happen only through callback actions.

Record unconfigured/default operands, every callback kind with empty and
unrelated callback lists, local/donor identity, nested same/cross kinds, LEA
refresh between callbacks, callback and refresh errors, sticky suppression,
registration edits and the three executable workloads. Existing concrete
callback, LEA, concrete-state and execution adapters are affected integration
consumers. No solver/LLVM, new production dependency or new compatibility
normalization is needed.

## Verification transport and source accounting

The Python observer imports callback bodies from
`reference/explicit_callback_callbacks.py`; the Rust characterization adapter
translates both files. Its `size_sources` therefore lists those two exact sealed
sources. The generated default only follows local imports for JavaScript, so
counting the Python entry file alone omits the callbacks being translated
(`context-lea-integration/tool-source/src/gate.rs:156`). No size allowance or
gate criterion is changed.

The separate C++ observer catches `PythonCallback` before the outer Python
binding restores the saved exception. Explicit dispatch errors raised inside
Python hooks consequently report `exception info is stored in python state`;
ordinary Python concrete reads restore the original message. The adapter tags
callback-origin errors and applies that transport conversion only at the
corresponding observer boundary. Production Rust returns its callback's error
unchanged. The sealed original recordings retain both channels byte for byte.
