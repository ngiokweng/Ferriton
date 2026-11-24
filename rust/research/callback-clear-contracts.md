# Callback clearing: primary-source contracts and explicit Rust extension

Research date: 2026-11-24. Native reference:
`rust/oracle-native/triton-pinned/`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. This prepares a bounded plan
after ADR-087; it does not approve or implement the next production unit.

## Owning clear with no active traversal

`Context::clearCallbacks` directly calls its callback object's clear method,
without checking architecture or symbolic-engine state. Native clear empties
the lists in memory-read, register-read, memory-write, register-write,
symbolic-simplification order and then sets `defined` false. Clearing an
already empty list is harmless. The body does not replace engines, modes,
AST context, physical state, symbolic selections or allocation counters.
This is a statement about the method's direct effects; arbitrary client
capture destructors can have their own effects.

Sources:
[context.cpp:665](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L665),
[callbacks.cpp:91](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L91),
[C++ list.modifiers](https://eel.is/c++draft/list.modifiers).

The four concrete suppression flags are initialized by the callback
constructor, not by clear. Dispatch sets its kind's flag before invocation
and resets it only on the success path; memory reads reset only after LEA
refresh succeeds. An escaping callback/refresh error therefore leaves that
kind suppressed. Clearing after the dispatch has fully unwound and adding
a replacement does not reset this flag: a retry of that concrete kind is
still suppressed. Other concrete kinds keep their independent flags;
symbolic simplification has no corresponding suppression flag. Adding a
correctly typed callback marks `defined` true again. The Context AST wrapper
returns its supplied optional node unchanged when no callbacks of any kind
are defined, before dispatch checks callback polymorphism.

Sources:
[callbacks.cpp:17](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L17),
[callbacks.cpp:26](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L26),
[callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[callbacks.cpp:211](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L211),
[callbacks.cpp:237](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L237),
[callbacks.cpp:260](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L260),
[callbacks.cpp:283](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L283),
[context.cpp:670](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L670).

The current Rust owning method already empties the five stores through
`self.callbacks = Callbacks::default()` and leaves the separate suppression
array and engine state alone. Its fields are declared in the same kind
order. This supports matching kind-level clear calls and finite capture
release observations; it does not promise identical destructor sequencing
inside every list or vector, or effects of destructor reentry.

Rust baseline: `rust/arm-context-core/src/lib.rs:56`, `:105`, `:395`.
Language reference:
[Rust destructors](https://doc.rust-lang.org/reference/destructors.html).

## Why active native clear cannot be an ordinary-return witness

All five native callback stores are `std::list`; each dispatch loop uses a
range-for reference to the current functor. Clearing all stores invalidates
every active iterator pointing into those stores, including suspended
ancestor traversals. A callback that clears and returns normally eventually
reaches the range-for's increment of its erased current iterator. Re-adding
a callback, even with the same public identity, does not restore validity to
that iterator. Clear from a register callback during a memory-read LEA
refresh also erases the still-pending memory traversal anchor.

Sources:
[callbacks.hpp:100](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/callbacks.hpp#L100),
[callbacks.cpp:91](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L91),
[callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[C++ list.modifiers](https://eel.is/c++draft/list.modifiers),
[C++ stmt.ranged](https://eel.is/c++draft/stmt.ranged).

An exception escaping before the loop increment does not follow that same
invalid-increment argument. The erased wrapper owns its `std::function`
target, so capture lifetime, subsequent member access and the exact return
or unwind path need separate analysis. Likewise, a symbolic null result
throws before the increment. Do not run these variants as defined-behavior
native witnesses, and do not label every clear-then-throw/null combination
proved undefined. They remain uncharacterized native lifetime paths.

Sources:
[comparableFunctor.hpp:29](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/comparableFunctor.hpp#L29),
[callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[C++ stmt.ranged](https://eel.is/c++draft/stmt.ranged),
[C++ func.wrap.func.con](https://eel.is/c++draft/func.wrap.func.con),
[C++ func.wrap.func.inv](https://eel.is/c++draft/func.wrap.func.inv).

`CallbackContext` is constructed for an active callback invocation. A new
scoped clear facade therefore has no normally returning native in-callback
parity domain. Approval must explicitly accept a safe Rust extension;
passing idle native clear cases cannot establish parity for the new facade.

Rust baseline: `rust/arm-context-core/src/lib.rs:352`, `:399`, `:501`,
`:1318`.

## Smallest proposed Rust extension

Recommend a documented `CallbackContext::clear_callbacks(&mut self)` that
delegates to the existing owning method. Keep all Vec/Rc storage, current
suppression rules and ADR-087's missing-anchor policy. No new production
dependency, unsafe code, active-traversal registry, traversal cap or storage
replacement is needed. The existing loops already retain one current Rc
and use `next_callback` to find its identity after successful work.

The proposed observable policy is:

- Clear commits immediately and removes all registrations. Removed
  noncurrent closures lose their store owners immediately. Each currently
  executing or suspended traversal retains only its own existing Rc until
  that invocation's success/error path releases it. Do not retain the whole
  pre-clear list merely to simplify iteration.
- Finish the current callback normally. Concrete callback errors still
  propagate. For symbolic dispatch, a null result still produces the
  existing null-node error before testing whether the current anchor exists.
- For a memory read, perform the existing LEA refresh first when the operand
  has a LEA. Successful clear does not bypass refresh, change its error
  precedence, or reset suppression. Newly registered register callbacks can
  therefore run during that refresh. A refresh error propagates normally
  and leaves the memory kind suppressed.
- After successful callback/LEA completion, each traversal whose current
  anchor was erased ends at its existing `next_callback` check. This applies
  independently to inner and suspended outer traversals. No new error is
  introduced solely because clear erased an active anchor.
- Registrations added after clear remain installed. They cannot resurrect
  an erased current registration by reusing its public ID: matching is
  `Rc::ptr_eq`, and the current cloned Rc keeps its allocation alive. They
  can appear in a fresh nested dispatch, subject to concrete same-kind
  suppression, and in later top-level dispatch. They do not join an erased
  traversal when its current callback returns.
- Clear itself never resets suppression. Successful traversal completion
  retains the existing reset behavior; callback/refresh failure retains the
  existing sticky behavior. A symbolic callback is subject only to the
  caller's recursion guard, not a newly invented concrete suppression flag.

These are explicit proposed Rust rules, not assertions that active native
clear behaves this way. They follow the current implementation's control
flow plus one owning-method delegate, but need direct tests after approval.

Rust baseline: `rust/arm-context-core/src/lib.rs:83`, `:222`, `:352`,
`:395`, `:399`, `:501`, `:1322`.
Primary Rust API reference:
[Rc::ptr_eq](https://doc.rust-lang.org/std/rc/struct.Rc.html#method.ptr_eq),
[Rc ownership](https://doc.rust-lang.org/std/rc/index.html).
Native LEA sequence:
[callbacks.cpp:219](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L219),
[symbolicEngine.cpp:1262](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L1262).

## Evidence required, with the two domains kept explicit

New native/model witnesses should call owning clear only after all
traversals have finished or unwound. Cover unconfigured Contexts, both ARM
targets, all five kinds, duplicate IDs, empty/idempotent clear, post-clear
missing removal, re-registration, concrete callback/LEA failures followed
by owning clear and retries, symbolic null/throw retries, and finite weak
capture release observations. Verify the full selected state snapshots,
not merely callback event counts. Existing retained native recordings must
also remain unchanged and replay exactly.

After approval, Rust-only policy tests should separately cover active clear
for all five kinds; immutable and mutable memory-read registration;
clear-then-return/throw/null; idempotent repeated clear; same-ID fresh
registration and later dispatch; nested cross-kind and guarded symbolic
ancestor clearing; immediate noncurrent capture release with current and
suspended anchors retained until their paths release them; and clear from
memory callbacks or register callbacks during actual LEA refresh. Verify
LEA success/failure and sticky retries, including new register callbacks
registered after memory clear. Those tests must never be counted as native
diff matches or native performance samples for scoped clear.

No claim follows for destructor reentry/order, arbitrary destructor effects,
full AST/registry/path/variable owner lifetimes, cyclic graphs, unbounded
callback recursion, caller-held conflicting Rust borrows, array/aligned
read branches, Context architecture/reset mutation, CPU replacement, ARM
instruction execution, solver or LLVM. These remain separate work.
